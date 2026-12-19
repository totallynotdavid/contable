use crate::{
    contabilidad::{
        comprobantes::{JournalAmounts, conversion, valid_date},
        ctpres12, ctpres30,
        importes::money,
        plan_de_cuentas, tipo_cambio,
    },
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 24] = [
    "record_type",
    "parity",
    "currency",
    "budget_currency",
    "month_limit",
    "rate_date",
    "budget_basis",
    "report_mode",
    "summary_digits",
    "detail_digits",
    "break_digits",
    "positive_balances",
    "account_start",
    "account_end",
    "title1",
    "title2",
    "account",
    "account_name",
    "budget_to_date",
    "execution_prior",
    "execution_month",
    "execution_to_date",
    "budget_balance",
    "execution_percent_budget",
];

pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_limit: &'a str,
    pub rate_date: &'a str,
    pub budget_basis: &'a str,
    pub report_mode: &'a str,
    pub summary_digits: &'a str,
    pub detail_digits: &'a str,
    pub break_digits: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub positive_balances: &'a str,
    pub title1: &'a str,
    pub title2: &'a str,
}

#[derive(Clone, Copy)]
enum ReportMode {
    Summary { digits: usize },
    SummaryDetail { summary: usize, detail: usize },
    Detail { break_digits: usize },
}

struct ValidSelection<'a> {
    currency: &'a str,
    month_limit: &'a str,
    rate_date: &'a str,
    budget_basis: &'a str,
    mode: ReportMode,
    summary_digits: &'a str,
    detail_digits: &'a str,
    break_digits: &'a str,
    account_start: &'a str,
    account_end: &'a str,
    positive_balances: bool,
    title1: &'a str,
    title2: &'a str,
}

#[derive(Clone, Default)]
struct Amounts {
    budget: i128,
    execution_prior: i128,
    execution_month: i128,
    execution: i128,
}

struct Account {
    name: String,
    title: bool,
    requires_cost_center: bool,
}

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selection = validate_selection(selection)?;
    let budget_rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = budget_rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let basis = select_budget_basis(&budget_rows, &selection)?;
    let rate = if budget_currency == selection.currency {
        None
    } else {
        if selection.rate_date == "-" {
            return Err("currency conversion requires an exchange-rate date".into());
        }
        let path = rates_path.ok_or("currency conversion requires an exchange-rate CSV")?;
        let rate = tipo_cambio::resolver_tasa(path, selection.rate_date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&rate)?)
    };
    let mut amounts = BTreeMap::<String, Amounts>::new();
    add_budgets(
        &budget_rows,
        &accounts,
        &selection,
        &basis,
        rate,
        &mut amounts,
    )?;
    add_execution(journal_path, &accounts, &selection, &mut amounts)?;

    write_report(
        &amounts,
        &accounts,
        &budget_currency,
        &basis,
        &selection,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<ValidSelection<'_>, Box<dyn Error>> {
    ctpres30::validate_period(selection.month_limit)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.budget_basis, "auto" | "income" | "cost-center") {
        return Err("budget basis must be auto, income, or cost-center".into());
    }
    if selection.rate_date != "-"
        && (!valid_date(selection.rate_date)
            || selection.rate_date.get(..7) != Some(selection.month_limit))
    {
        return Err("rate date must be - or a valid date in the limit month".into());
    }
    let summary_digits = parse_digits(selection.summary_digits, &[2, 3, 4], "summary")?;
    let detail_digits = parse_digits(selection.detail_digits, &[2, 3, 8], "detail")?;
    let break_digits = parse_digits(selection.break_digits, &[2, 3, 4], "break")?;
    match selection.report_mode {
        "summary" => {}
        "summary-detail" if detail_digits >= summary_digits => {}
        "summary-detail" => {
            return Err("detail digits must be at least the summary level".into());
        }
        "detail" => {}
        _ => return Err("report mode must be summary, summary-detail, or detail".into()),
    }
    for bound in [selection.account_start, selection.account_end] {
        if bound != "-"
            && (bound.is_empty()
                || bound.len() > 8
                || !bound.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err("account range bounds must be - or one to eight digits".into());
        }
    }
    if selection.account_start != "-"
        && selection.account_end != "-"
        && selection.account_start > selection.account_end
    {
        return Err("account range start must not be after its end".into());
    }
    let positive_balances = match selection.positive_balances {
        "S" => true,
        "N" => false,
        _ => return Err("positive balances must be S or N".into()),
    };
    let mode = match selection.report_mode {
        "summary" => ReportMode::Summary {
            digits: summary_digits,
        },
        "summary-detail" => ReportMode::SummaryDetail {
            summary: summary_digits,
            detail: detail_digits,
        },
        "detail" => ReportMode::Detail { break_digits },
        _ => unreachable!(),
    };
    Ok(ValidSelection {
        currency: selection.currency,
        month_limit: selection.month_limit,
        rate_date: selection.rate_date,
        budget_basis: selection.budget_basis,
        mode,
        summary_digits: selection.summary_digits,
        detail_digits: selection.detail_digits,
        break_digits: selection.break_digits,
        account_start: selection.account_start,
        account_end: selection.account_end,
        positive_balances,
        title1: selection.title1,
        title2: selection.title2,
    })
}

fn parse_digits(value: &str, allowed: &[usize], label: &str) -> Result<usize, Box<dyn Error>> {
    let digits = value
        .parse::<usize>()
        .map_err(|_| format!("{label} digits must be {}", join_digits(allowed)))?;
    if !allowed.contains(&digits) {
        return Err(format!("{label} digits must be {}", join_digits(allowed)).into());
    }
    Ok(digits)
}

fn join_digits(values: &[usize]) -> String {
    values
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let cost_center = headers
        .iter()
        .position(|field| field == "requires_cost_center");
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
        let requires_cost_center = cost_center
            .map(|column| plan_de_cuentas::cost_center_enabled(&row[column], &account_code))
            .transpose()?
            .unwrap_or(false);
        let account = Account {
            name: account_name,
            title: row[kind].trim() == "X",
            requires_cost_center,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn select_budget_basis(
    rows: &[ctpres30::ReportRow],
    selection: &ValidSelection<'_>,
) -> Result<String, Box<dyn Error>> {
    if selection.budget_basis != "auto" {
        return Ok(selection.budget_basis.to_owned());
    }
    let bases: BTreeSet<_> = rows.iter().map(|row| row.basis.as_str()).collect();
    match bases.len() {
        1 => Ok((*bases.first().unwrap()).to_owned()),
        0 => Err("budget file contains no entries".into()),
        _ => Err("budget file has both bases; select income or cost-center".into()),
    }
}

fn add_budgets(
    rows: &[ctpres30::ReportRow],
    accounts: &BTreeMap<String, Account>,
    selection: &ValidSelection<'_>,
    basis: &str,
    rate: Option<i128>,
    amounts: &mut BTreeMap<String, Amounts>,
) -> Result<(), Box<dyn Error>> {
    let year = &selection.month_limit[..4];
    for row in rows {
        if row.basis != basis
            || row.period.get(..4) != Some(year)
            || row.period.as_str() > selection.month_limit
            || !account_in_range(&row.account, selection)
        {
            continue;
        }
        let account = accounts
            .get(&row.account)
            .ok_or_else(|| format!("unknown budget account {}", row.account))?;
        if account.title {
            return Err(format!("title account {} cannot be budgeted", row.account).into());
        }
        if basis == "cost-center" && !account.requires_cost_center {
            return Err(format!(
                "budget account {} is not configured for cost centers",
                row.account
            )
            .into());
        }
        let amount = match rate {
            Some(rate) => conversion::convert_amount(row.amount, rate, &row.currency)
                .map_err(|error| error.to_owned())?,
            None => row.amount,
        };
        let total = amounts.entry(row.account.clone()).or_default();
        total.budget = total
            .budget
            .checked_add(amount)
            .ok_or("accumulated budget overflow")?;
    }
    Ok(())
}

fn add_execution(
    journal_path: &Path,
    accounts: &BTreeMap<String, Account>,
    selection: &ValidSelection<'_>,
    amounts: &mut BTreeMap<String, Amounts>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let year = &selection.month_limit[..4];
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
        let period = date_value
            .get(..7)
            .ok_or_else(|| format!("journal row {} has an invalid date", index + 2))?;
        if date_value.get(..4) != Some(year)
            || period > selection.month_limit
            || !journal_amounts.has_amount_for_currency_trimmed(&row, selection.currency)
        {
            continue;
        }
        let account_code = row[account_column].trim();
        if !account_in_range(account_code, selection) {
            continue;
        }
        let account = accounts.get(account_code).ok_or_else(|| {
            format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
        })?;
        if account.title {
            return Err(format!(
                "journal row {} posts to title account {account_code}",
                index + 2
            )
            .into());
        }
        let Some(amount_value) = journal_amounts.amount_for_currency_if_present_trimmed(
            &row,
            selection.currency,
            index + 2,
        )?
        else {
            continue;
        };
        let normal_amount = match (account_code.starts_with('7'), row[side].trim()) {
            (true, "D" | "+") | (false, "H" | "-") => amount_value
                .checked_neg()
                .ok_or("execution amount overflow")?,
            (true, "H" | "-") | (false, "D" | "+") => amount_value,
            _ => return Err(format!("journal row {} has an invalid side", index + 2).into()),
        };
        let total = amounts.entry(account_code.to_owned()).or_default();
        total.execution = total
            .execution
            .checked_add(normal_amount)
            .ok_or("accumulated execution overflow")?;
        let period_total = if period == selection.month_limit {
            &mut total.execution_month
        } else {
            &mut total.execution_prior
        };
        *period_total = period_total
            .checked_add(normal_amount)
            .ok_or("period execution overflow")?;
    }
    Ok(())
}

fn account_in_range(code: &str, selection: &ValidSelection<'_>) -> bool {
    (selection.account_start == "-" || code >= selection.account_start)
        && (selection.account_end == "-" || code <= selection.account_end)
}

fn prefix(code: &str, digits: usize) -> String {
    code.chars().take(digits).collect()
}

fn aggregate_by_prefix(
    amounts: &BTreeMap<String, Amounts>,
    digits: usize,
) -> Result<BTreeMap<String, Amounts>, Box<dyn Error>> {
    let mut grouped = BTreeMap::<String, Amounts>::new();
    for (account, amount) in amounts {
        let group = grouped.entry(prefix(account, digits)).or_default();
        add_amounts(group, amount)?;
    }
    Ok(grouped)
}

fn add_amounts(target: &mut Amounts, source: &Amounts) -> Result<(), Box<dyn Error>> {
    target.budget = target
        .budget
        .checked_add(source.budget)
        .ok_or("budget total overflow")?;
    target.execution_prior = target
        .execution_prior
        .checked_add(source.execution_prior)
        .ok_or("prior execution total overflow")?;
    target.execution_month = target
        .execution_month
        .checked_add(source.execution_month)
        .ok_or("month execution total overflow")?;
    target.execution = target
        .execution
        .checked_add(source.execution)
        .ok_or("execution total overflow")?;
    Ok(())
}

fn write_report<W: Write>(
    amounts: &BTreeMap<String, Amounts>,
    accounts: &BTreeMap<String, Account>,
    budget_currency: &str,
    basis: &str,
    selection: &ValidSelection<'_>,
    out: W,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    write_criteria(&mut writer, budget_currency, basis, selection)?;
    let mut grand_total = Amounts::default();
    for amount in amounts.values() {
        add_amounts(&mut grand_total, amount)?;
    }

    match selection.mode {
        ReportMode::Summary { digits } => {
            let groups = aggregate_by_prefix(amounts, digits)?;
            for (code, total) in groups {
                write_row(
                    &mut writer,
                    "summary",
                    &code,
                    accounts,
                    &total,
                    budget_currency,
                    basis,
                    selection,
                )?;
            }
        }
        ReportMode::SummaryDetail { summary, detail } => {
            let summaries = aggregate_by_prefix(amounts, summary)?;
            let details = aggregate_by_prefix(amounts, detail)?;
            for (summary_code, total) in summaries {
                write_row(
                    &mut writer,
                    "summary",
                    &summary_code,
                    accounts,
                    &total,
                    budget_currency,
                    basis,
                    selection,
                )?;
                for (detail_code, detail_total) in details
                    .iter()
                    .filter(|(code, _)| code.starts_with(&summary_code))
                {
                    write_row(
                        &mut writer,
                        "detail",
                        detail_code,
                        accounts,
                        detail_total,
                        budget_currency,
                        basis,
                        selection,
                    )?;
                }
            }
        }
        ReportMode::Detail { break_digits } => {
            let groups = aggregate_by_prefix(amounts, break_digits)?;
            for (group_code, total) in groups {
                for (account_code, amount) in amounts
                    .iter()
                    .filter(|(code, _)| code.starts_with(&group_code))
                {
                    write_row(
                        &mut writer,
                        "account_detail",
                        account_code,
                        accounts,
                        amount,
                        budget_currency,
                        basis,
                        selection,
                    )?;
                }
                write_row(
                    &mut writer,
                    "break_total",
                    &group_code,
                    accounts,
                    &total,
                    budget_currency,
                    basis,
                    selection,
                )?;
            }
        }
    }
    if !amounts.is_empty() {
        write_row(
            &mut writer,
            "grand_total",
            "",
            accounts,
            &grand_total,
            budget_currency,
            basis,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn write_criteria<W: Write>(
    writer: &mut csv::Writer<W>,
    budget_currency: &str,
    basis: &str,
    selection: &ValidSelection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = basis.to_owned();
    row[7] = selection.report_mode().to_owned();
    row[8] = selection.summary_digits.to_owned();
    row[9] = selection.detail_digits.to_owned();
    row[10] = selection.break_digits.to_owned();
    row[11] = if selection.positive_balances {
        "S"
    } else {
        "N"
    }
    .to_owned();
    row[12] = selection.account_start.to_owned();
    row[13] = selection.account_end.to_owned();
    row[14] = selection.title1.to_owned();
    row[15] = selection.title2.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    accounts: &BTreeMap<String, Account>,
    amounts: &Amounts,
    budget_currency: &str,
    basis: &str,
    selection: &ValidSelection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = basis.to_owned();
    row[7] = selection.report_mode().to_owned();
    row[8] = selection.summary_digits.to_owned();
    row[9] = selection.detail_digits.to_owned();
    row[10] = selection.break_digits.to_owned();
    row[11] = if selection.positive_balances {
        "S"
    } else {
        "N"
    }
    .to_owned();
    row[12] = selection.account_start.to_owned();
    row[13] = selection.account_end.to_owned();
    row[14] = selection.title1.to_owned();
    row[15] = selection.title2.to_owned();
    row[16] = code.to_owned();
    row[17] = accounts
        .get(code)
        .map_or_else(String::new, |account| account.name.clone());
    row[18] = money(amounts.budget);
    row[19] = money(amounts.execution_prior);
    row[20] = money(amounts.execution_month);
    row[21] = money(amounts.execution);
    let mut balance = ctpres12::variance(amounts.budget, amounts.execution)?;
    if selection.positive_balances && balance < 0 {
        balance = balance.checked_neg().ok_or("budget balance overflow")?;
    }
    row[22] = money(balance);
    row[23] = ctpres12::percent_budget(amounts.execution, amounts.budget)?;
    writer.write_record(row)?;
    Ok(())
}

impl ValidSelection<'_> {
    fn report_mode(&self) -> &'static str {
        match self.mode {
            ReportMode::Summary { .. } => "summary",
            ReportMode::SummaryDetail { .. } => "summary-detail",
            ReportMode::Detail { .. } => "detail",
        }
    }
}
