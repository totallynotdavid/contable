use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        centros_costo,
        comprobantes::{JournalAmounts, conversion, valid_date},
        ctpres30, plan_de_cuentas, tipo_cambio,
    },
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 24] = [
    "record_type",
    "parity",
    "currency",
    "budget_currency",
    "month_limit",
    "rate_date",
    "account_digits",
    "break_by_center",
    "budget_basis",
    "cost_center_start",
    "cost_center_end",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "month_budget",
    "month_executed",
    "month_variance",
    "month_percent_budget",
    "accumulated_budget",
    "accumulated_executed",
    "accumulated_variance",
    "accumulated_percent_budget",
    "spacing",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_limit: &'a str,
    pub rate_date: &'a str,
    pub account_digits: &'a str,
    pub break_by_center: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub spacing: &'a str,
}

#[derive(Clone, Copy)]
pub(crate) enum VarianceConvention {
    BudgetMinusExecution,
    ExecutionMinusBudget,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    center: String,
    account: String,
}

#[derive(Clone, Default)]
struct Amounts {
    month_budget: i128,
    month_execution: i128,
    accumulated_budget: i128,
    accumulated_execution: i128,
    has_budget: bool,
    has_execution: bool,
}

#[derive(Clone)]
struct Account {
    name: String,
    kind: String,
    requires_cost_center: bool,
    has_income_format: bool,
}

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    centers_path: Option<&Path>,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_con_variance(
        budget_path,
        journal_path,
        accounts_path,
        centers_path,
        rates_path,
        selection,
        VarianceConvention::BudgetMinusExecution,
        out,
    )
}

pub(crate) fn emitir_con_variance(
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    centers_path: Option<&Path>,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    variance_convention: VarianceConvention,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_digits = validate_selection(selection)?;
    let budget_rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = budget_rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = if selection.break_by_center == "S" {
        let centers = centros_costo::load_centers(&fs::read(
            centers_path.ok_or("cost center break requires a cost-center CSV")?,
        )?)?;
        for endpoint in [selection.cost_center_start, selection.cost_center_end] {
            if !centers.contains_key(endpoint) {
                return Err(format!("unknown cost-center range endpoint {endpoint}").into());
            }
        }
        Some(centers)
    } else {
        None
    };
    let basis = if selection.break_by_center == "S" {
        "cost-center"
    } else {
        "income"
    };
    let rate = if budget_currency == selection.currency {
        None
    } else {
        if selection.rate_date == "-" {
            return Err("currency conversion requires a rate date".into());
        }
        let path = rates_path.ok_or("currency conversion requires an exchange-rate CSV")?;
        let rate = tipo_cambio::resolver_tasa(path, selection.rate_date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&rate)?)
    };
    let selected_year = &selection.month_limit[..4];
    let mut grouped = BTreeMap::<GroupKey, Amounts>::new();

    for row in budget_rows {
        if row.basis != basis || row.period.get(..4) != Some(selected_year) {
            continue;
        }
        let month = row.period.get(5..7).ok_or("invalid budget period")?;
        if month > &selection.month_limit[5..7] {
            continue;
        }
        let account = accounts
            .get(&row.account)
            .ok_or_else(|| format!("unknown budget account {}", row.account))?;
        let center = if basis == "cost-center" {
            if !account.requires_cost_center {
                return Err(format!(
                    "budget account {} is not configured for cost centers",
                    row.account
                )
                .into());
            }
            if row.cost_center.as_str() < selection.cost_center_start
                || row.cost_center.as_str() > selection.cost_center_end
            {
                continue;
            }
            let center_catalog = centers
                .as_ref()
                .expect("cost-center mode loaded its catalog");
            if !center_catalog.contains_key(&row.cost_center) {
                return Err(format!("unknown budget cost center {}", row.cost_center).into());
            }
            row.cost_center
        } else {
            if !account.has_income_format {
                return Err(format!(
                    "income budget account {} has no income-statement format",
                    row.account
                )
                .into());
            }
            String::new()
        };
        let account_code = output_account(&row.account, account_digits, &accounts)?;
        let amount = match rate {
            Some(rate) => conversion::convert_amount(row.amount, rate, &budget_currency)
                .map_err(|error| error.to_owned())?,
            None => row.amount,
        };
        let amounts = grouped
            .entry(GroupKey {
                center,
                account: account_code,
            })
            .or_default();
        amounts.has_budget = true;
        add_budget(amounts, &row.period, selection.month_limit, amount)?;
    }

    accumulate_execution(
        journal_path,
        &accounts,
        centers.as_ref(),
        selection,
        account_digits,
        &mut grouped,
    )?;

    write_report(
        grouped,
        &accounts,
        centers.as_ref(),
        &budget_currency,
        selection,
        basis,
        variance_convention,
        &mut out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<usize, Box<dyn Error>> {
    ctpres30::validate_period(selection.month_limit)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let digits = selection
        .account_digits
        .parse::<usize>()
        .map_err(|_| "account digits must be 2, 3, or 8")?;
    if !matches!(digits, 2 | 3 | 8) {
        return Err("account digits must be 2, 3, or 8".into());
    }
    if !matches!(selection.break_by_center, "S" | "N") {
        return Err("cost-center break must be S or N".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2".into());
    }
    if selection.rate_date != "-" {
        if !valid_date(selection.rate_date) {
            return Err("rate date must be YYYY-MM-DD or -".into());
        }
        if selection.rate_date.get(..7) != Some(selection.month_limit) {
            return Err("rate date must fall within the selected limit month".into());
        }
    }
    if selection.break_by_center == "S" {
        if selection.cost_center_start.is_empty()
            || selection.cost_center_end.is_empty()
            || selection.cost_center_start == "-"
            || selection.cost_center_end == "-"
            || selection.cost_center_start > selection.cost_center_end
        {
            return Err("cost-center break requires an ordered center range".into());
        }
    } else if selection.cost_center_start != "-" || selection.cost_center_end != "-" {
        return Err("center range must be - when cost-center break is N".into());
    }
    Ok(digits)
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let cost_center_column = headers
        .iter()
        .position(|field| field == "requires_cost_center");
    let income_columns = [
        "income_function_format",
        "income_nature_format",
        "alternate_income_function_format",
        "alternate_income_nature_format",
    ]
    .iter()
    .filter_map(|field| headers.iter().position(|header| header == *field))
    .collect::<Vec<_>>();
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        let requires_cost_center = cost_center_column
            .map(|column| plan_de_cuentas::cost_center_enabled(&row[column], &account_code))
            .transpose()?
            .unwrap_or(false);
        let account = Account {
            name: account_name,
            kind: row[kind].trim().to_owned(),
            requires_cost_center,
            has_income_format: income_columns
                .iter()
                .any(|column| !row[*column].trim().is_empty()),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn output_account(
    account: &str,
    digits: usize,
    accounts: &BTreeMap<String, Account>,
) -> Result<String, Box<dyn Error>> {
    let output = if digits == 8 {
        account.to_owned()
    } else {
        account.chars().take(digits).collect()
    };
    if digits != 8 {
        let title = accounts
            .get(&output)
            .ok_or_else(|| format!("missing {digits}-digit title account {output}"))?;
        if title.kind != "X" {
            return Err(format!("account {output} is not a title account").into());
        }
    }
    Ok(output)
}

fn add_budget(
    amounts: &mut Amounts,
    period: &str,
    month_limit: &str,
    amount: i128,
) -> Result<(), Box<dyn Error>> {
    amounts.accumulated_budget = amounts
        .accumulated_budget
        .checked_add(amount)
        .ok_or("accumulated budget overflow")?;
    if period == month_limit {
        amounts.month_budget = amounts
            .month_budget
            .checked_add(amount)
            .ok_or("monthly budget overflow")?;
    }
    Ok(())
}

fn accumulate_execution(
    journal_path: &Path,
    accounts: &BTreeMap<String, Account>,
    centers: Option<&BTreeMap<String, String>>,
    selection: Selection<'_>,
    digits: usize,
    grouped: &mut BTreeMap<GroupKey, Amounts>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if journal_amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let side = column(&headers, "side")?;
    let center_column = headers.iter().position(|header| header == "cost_center");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if selection.break_by_center == "S" && center_column.is_none() {
        return Err("cost-center break requires a journal cost_center column".into());
    }

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date_value = row[date].trim();
        if !valid_date(date_value) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if date_value.get(..7).is_none_or(|period| {
            period.get(..4) != Some(&selection.month_limit[..4]) || period > selection.month_limit
        }) {
            continue;
        }
        let bimonetary = journal_amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !journal_amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            if row[currency].trim() != selection.currency {
                continue;
            }
        } else {
            return Err(format!("journal row {} has no currency amount", index + 2).into());
        }

        let account_code = row[account].trim();
        let Some(account_info) = accounts.get(account_code) else {
            return Err(format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
            .into());
        };
        let center = if selection.break_by_center == "S" {
            if !account_info.requires_cost_center {
                continue;
            }
            let center = row[center_column.expect("validated center column")].trim();
            if center < selection.cost_center_start || center > selection.cost_center_end {
                continue;
            }
            let center_catalog = centers.expect("cost-center mode loaded its catalog");
            if !center_catalog.contains_key(center) {
                return Err(format!(
                    "journal row {} uses unknown cost center {center}",
                    index + 2
                )
                .into());
            }
            center.to_owned()
        } else {
            if !account_info.has_income_format {
                continue;
            }
            String::new()
        };
        let group_account = output_account(account_code, digits, accounts)?;
        let amount_value = if bimonetary {
            journal_amounts
                .amount_for_currency_if_present(&row, selection.currency, index + 2)?
                .ok_or_else(|| {
                    format!(
                        "journal row {}: selected currency amount is missing",
                        index + 2
                    )
                })?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(row[amount].trim())
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
        };
        let normal_amount = match (account_code.starts_with('7'), row[side].trim()) {
            (true, "D" | "+") | (false, "H" | "-") => {
                amount_value.checked_neg().ok_or("execution overflow")?
            }
            (true, "H" | "-") | (false, "D" | "+") => amount_value,
            (_, _) => return Err(format!("journal row {} side must be D or H", index + 2).into()),
        };
        let period = &date_value[..7];
        let amounts = grouped
            .entry(GroupKey {
                center,
                account: group_account,
            })
            .or_default();
        amounts.has_execution = true;
        amounts.accumulated_execution = amounts
            .accumulated_execution
            .checked_add(normal_amount)
            .ok_or("accumulated execution overflow")?;
        if period == selection.month_limit {
            amounts.month_execution = amounts
                .month_execution
                .checked_add(normal_amount)
                .ok_or("monthly execution overflow")?;
        }
    }
    Ok(())
}

fn write_report<W: Write>(
    grouped: BTreeMap<GroupKey, Amounts>,
    accounts: &BTreeMap<String, Account>,
    centers: Option<&BTreeMap<String, String>>,
    budget_currency: &str,
    selection: Selection<'_>,
    basis: &str,
    variance_convention: VarianceConvention,
    out: W,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut headers = HEADERS;
    if matches!(
        variance_convention,
        VarianceConvention::ExecutionMinusBudget
    ) {
        headers[18] = "month_percent_variance";
        headers[22] = "accumulated_percent_variance";
    }
    writer.write_record(headers)?;
    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = budget_currency.to_owned();
    criteria[4] = selection.month_limit.to_owned();
    criteria[5] = selection.rate_date.to_owned();
    criteria[6] = selection.account_digits.to_owned();
    criteria[7] = selection.break_by_center.to_owned();
    criteria[8] = basis.to_owned();
    criteria[9] = selection.cost_center_start.to_owned();
    criteria[10] = selection.cost_center_end.to_owned();
    criteria[23] = selection.spacing.to_owned();
    writer.write_record(criteria)?;

    let mut center_totals = BTreeMap::<String, Amounts>::new();
    let mut grand_total = Amounts::default();
    for (key, amounts) in grouped {
        if !amounts.has_budget && !amounts.has_execution {
            continue;
        }
        let account_name = accounts
            .get(&key.account)
            .ok_or_else(|| format!("missing report account {}", key.account))?;
        add_totals(&mut grand_total, &amounts)?;
        if !key.center.is_empty() {
            add_totals(
                center_totals.entry(key.center.clone()).or_default(),
                &amounts,
            )?;
        }
        write_row(
            &mut writer,
            "detail",
            &key.center,
            centers
                .and_then(|catalog| catalog.get(&key.center))
                .map(String::as_str)
                .unwrap_or(""),
            &key.account,
            &account_name.name,
            &amounts,
            budget_currency,
            selection,
            basis,
            variance_convention,
        )?;
    }

    if selection.break_by_center == "S" {
        for (center, amounts) in center_totals {
            write_row(
                &mut writer,
                "center_total",
                &center,
                centers
                    .and_then(|catalog| catalog.get(&center))
                    .map(String::as_str)
                    .unwrap_or(""),
                "",
                "",
                &amounts,
                budget_currency,
                selection,
                basis,
                variance_convention,
            )?;
        }
    }
    if grand_total.has_budget || grand_total.has_execution {
        write_row(
            &mut writer,
            "grand_total",
            "",
            "",
            "",
            "",
            &grand_total,
            budget_currency,
            selection,
            basis,
            variance_convention,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn add_totals(target: &mut Amounts, source: &Amounts) -> Result<(), Box<dyn Error>> {
    target.month_budget = target
        .month_budget
        .checked_add(source.month_budget)
        .ok_or("monthly budget total overflow")?;
    target.month_execution = target
        .month_execution
        .checked_add(source.month_execution)
        .ok_or("monthly execution total overflow")?;
    target.accumulated_budget = target
        .accumulated_budget
        .checked_add(source.accumulated_budget)
        .ok_or("accumulated budget total overflow")?;
    target.accumulated_execution = target
        .accumulated_execution
        .checked_add(source.accumulated_execution)
        .ok_or("accumulated execution total overflow")?;
    target.has_budget |= source.has_budget;
    target.has_execution |= source.has_execution;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    center: &str,
    center_name: &str,
    account: &str,
    account_name: &str,
    amounts: &Amounts,
    budget_currency: &str,
    selection: Selection<'_>,
    basis: &str,
    variance_convention: VarianceConvention,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.account_digits.to_owned();
    row[7] = selection.break_by_center.to_owned();
    row[8] = basis.to_owned();
    row[9] = selection.cost_center_start.to_owned();
    row[10] = selection.cost_center_end.to_owned();
    row[11] = center.to_owned();
    row[12] = center_name.to_owned();
    row[13] = account.to_owned();
    row[14] = account_name.to_owned();
    row[15] = money(amounts.month_budget);
    row[16] = money(amounts.month_execution);
    let (month_variance, month_percentage) = reported_variance(
        amounts.month_budget,
        amounts.month_execution,
        variance_convention,
    )?;
    row[17] = money(month_variance);
    row[18] = month_percentage;
    row[19] = money(amounts.accumulated_budget);
    row[20] = money(amounts.accumulated_execution);
    let (accumulated_variance, accumulated_percentage) = reported_variance(
        amounts.accumulated_budget,
        amounts.accumulated_execution,
        variance_convention,
    )?;
    row[21] = money(accumulated_variance);
    row[22] = accumulated_percentage;
    row[23] = selection.spacing.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn reported_variance(
    budget: i128,
    execution: i128,
    convention: VarianceConvention,
) -> Result<(i128, String), Box<dyn Error>> {
    match convention {
        VarianceConvention::BudgetMinusExecution => Ok((
            variance(budget, execution)?,
            percent_budget(execution, budget)?,
        )),
        VarianceConvention::ExecutionMinusBudget => {
            let variance = execution
                .checked_sub(budget)
                .ok_or("budget variance overflow")?;
            Ok((variance, percent_budget(variance, budget)?))
        }
    }
}

pub(crate) fn variance(budget: i128, execution: i128) -> Result<i128, Box<dyn Error>> {
    budget
        .checked_sub(execution)
        .ok_or_else(|| "budget variance overflow".into())
}

pub(crate) fn percent_budget(execution: i128, budget: i128) -> Result<String, Box<dyn Error>> {
    if budget == 0 {
        return Ok(String::new());
    }
    let numerator = execution
        .checked_mul(10_000)
        .ok_or("budget percentage overflow")?;
    let mut rounded = numerator / budget;
    let remainder = numerator % budget;
    let denominator = budget.unsigned_abs();
    if remainder.unsigned_abs() >= denominator / 2 + denominator % 2 {
        rounded = rounded
            .checked_add(if (numerator < 0) != (budget < 0) {
                -1
            } else {
                1
            })
            .ok_or("budget percentage overflow")?;
    }
    let magnitude = rounded.unsigned_abs();
    Ok(format!(
        "{}{}.{:02}",
        if rounded < 0 { "-" } else { "" },
        magnitude / 100,
        magnitude % 100
    ))
}
