use crate::{
    contabilidad::{
        centros_costo,
        comprobantes::{
            EstadoComprobanteTipo, conversion, valid_date, validar_comprobante_finalizado,
        },
        ctpres30,
        importes::{cents, money},
        plan_de_cuentas, tipo_cambio,
    },
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "currency",
    "budget_currency",
    "month_limit",
    "rate_date",
    "cost_center_start",
    "cost_center_end",
    "period",
    "account",
    "account_name",
    "execution",
    "budget",
    "variance_percent",
    "ytd_execution",
    "ytd_budget",
    "ytd_variance",
    "ytd_percent_variance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_limit: &'a str,
    pub rate_date: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
}

#[derive(Clone)]
struct Account {
    name: String,
    income_expense: String,
    requires_cost_center: bool,
}

#[derive(Clone, Default)]
struct AccountMonths {
    execution: [i128; 12],
    budget: [i128; 12],
}

#[derive(Clone)]
struct VoucherState {
    date: String,
    status: EstadoComprobanteTipo,
    hash: String,
}

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    states_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let budget_rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = budget_rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    for endpoint in [selection.cost_center_start, selection.cost_center_end] {
        if !centers.contains_key(endpoint) {
            return Err(format!("unknown cost-center range endpoint {endpoint}").into());
        }
    }

    let rate = if budget_currency == selection.currency {
        None
    } else {
        if selection.rate_date == "-" {
            return Err("currency conversion requires a rate date".into());
        }
        let path = rates_path.ok_or("currency conversion requires an exchange-rate CSV")?;
        let value = tipo_cambio::resolver_tasa(path, selection.rate_date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&value)?)
    };

    let mut grouped = BTreeMap::<String, AccountMonths>::new();
    let selected_year = &selection.month_limit[..4];
    let limit_month = selection.month_limit[5..7].parse::<usize>()?;
    for row in budget_rows {
        if row.basis != "cost-center"
            || row.period.get(..4) != Some(selected_year)
            || row.cost_center.as_str() < selection.cost_center_start
            || row.cost_center.as_str() > selection.cost_center_end
        {
            continue;
        }
        let month = row.period[5..7].parse::<usize>()?;
        if month == 0 || month > limit_month {
            continue;
        }
        if !centers.contains_key(&row.cost_center) {
            return Err(format!("unknown budget cost center {}", row.cost_center).into());
        }
        let account = accounts
            .get(&row.account)
            .ok_or_else(|| format!("unknown budget account {}", row.account))?;
        if !account.requires_cost_center || !matches!(account.income_expense.as_str(), "I" | "G") {
            continue;
        }
        let amount = match rate {
            Some(rate) => conversion::convert_amount(row.amount, rate, &budget_currency)
                .map_err(|error| error.to_owned())?,
            None => row.amount,
        };
        let entry = grouped.entry(row.account).or_default();
        entry.budget[month - 1] = entry.budget[month - 1]
            .checked_add(amount)
            .ok_or("monthly budget overflow")?;
    }

    accumulate_execution(
        journal_path,
        states_path,
        &accounts,
        selection,
        limit_month,
        &mut grouped,
    )?;

    write_report(
        grouped,
        &accounts,
        &budget_currency,
        selection,
        limit_month,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    ctpres30::validate_period(selection.month_limit)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.cost_center_start.is_empty()
        || selection.cost_center_end.is_empty()
        || selection.cost_center_start == "-"
        || selection.cost_center_end == "-"
        || selection.cost_center_start > selection.cost_center_end
    {
        return Err("CTPRES40 requires an ordered cost-center range".into());
    }
    if selection.rate_date != "-"
        && (!valid_date(selection.rate_date)
            || selection.rate_date.get(..7) != Some(selection.month_limit))
    {
        return Err("rate date must be - or a valid date in the limit month".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let income_expense = headers
        .iter()
        .position(|header| header == "legacy_PINGEGR")
        .or_else(|| headers.iter().position(|header| header == "PINGEGR"))
        .ok_or("accounts CSV needs the imported legacy_PINGEGR field")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        if account_code.is_empty()
            || account_code.len() > 8
            || !account_code.bytes().all(|byte| byte.is_ascii_digit())
            || account_name.is_empty()
        {
            return Err(format!("account row {} has an invalid code or no name", index + 2).into());
        }
        let account = Account {
            name: account_name,
            income_expense: row[income_expense].trim().to_owned(),
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                &row[cost_center],
                &account_code,
            )?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_states(path: &Path) -> Result<HashMap<(String, String), VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let mut states = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "voucher state row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("invalid voucher state row {}", index + 2).into());
        }
        let status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let state = VoucherState {
            date: row[date].to_owned(),
            status,
            hash: row[hash].to_owned(),
        };
        if states.insert(key, state).is_some() {
            return Err("duplicate voucher status".into());
        }
    }
    Ok(states)
}

fn accumulate_execution(
    journal_path: &Path,
    states_path: &Path,
    accounts: &BTreeMap<String, Account>,
    selection: Selection<'_>,
    limit_month: usize,
    grouped: &mut BTreeMap<String, AccountMonths>,
) -> Result<(), Box<dyn Error>> {
    let states = load_states(states_path)?;
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let center = column(&headers, "cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut rows_by_voucher = HashMap::<(String, String), Vec<csv::StringRecord>>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("invalid journal row {}", index + 2).into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let is_deleted = journal_row_is_deleted(&row, deleted_column, index + 2)?;
        let Some(state) = states.get(&key) else {
            if !is_deleted && in_period(&row[date], selection.month_limit) {
                return Err(format!("missing status for voucher {}/{}", key.0, key.1).into());
            }
            continue;
        };
        if state.date != row[date] {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        rows_by_voucher.entry(key).or_default().push(row);
    }

    for (key, state) in states.iter().filter(|(_, state)| {
        state.status == EstadoComprobanteTipo::Finalizado
            && in_period(&state.date, selection.month_limit)
    }) {
        let rows = rows_by_voucher
            .get(key)
            .ok_or_else(|| format!("finalized voucher {}/{} has no details", key.0, key.1))?;
        validar_comprobante_finalizado(&headers, rows, &state.hash)?;
    }

    let mut reader = csv::Reader::from_path(journal_path)?;
    reader.headers()?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let Some(state) = states.get(&key) else {
            continue;
        };
        if state.status != EstadoComprobanteTipo::Finalizado
            || !in_period(&row[date], selection.month_limit)
            || row[date]
                .get(5..7)
                .and_then(|month| month.parse::<usize>().ok())
                .is_none_or(|month| month > limit_month)
            || row[currency].trim() != selection.currency
            || journal_row_is_deleted(&row, deleted_column, index + 2)?
        {
            continue;
        }
        let account_code = row[account].trim();
        let Some(account_info) = accounts.get(account_code) else {
            return Err(format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
            .into());
        };
        if !account_info.requires_cost_center
            || !matches!(account_info.income_expense.as_str(), "I" | "G")
        {
            continue;
        }
        let cost_center = row[center].trim();
        if cost_center < selection.cost_center_start || cost_center > selection.cost_center_end {
            continue;
        }
        let amount = cents(row[amount].trim())
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let execution = match (account_info.income_expense.as_str(), row[side].trim()) {
            ("I", "D" | "+") | ("G", "H" | "-") => {
                amount.checked_neg().ok_or("execution overflow")?
            }
            ("I", "H" | "-") | ("G", "D" | "+") => amount,
            _ => {
                return Err(
                    format!("journal row {} has an invalid debit/credit side", index + 2).into(),
                );
            }
        };
        let month = row[date][5..7].parse::<usize>()?;
        let entry = grouped.entry(account_code.to_owned()).or_default();
        entry.execution[month - 1] = entry.execution[month - 1]
            .checked_add(execution)
            .ok_or("monthly execution overflow")?;
    }
    Ok(())
}

fn in_period(date: &str, month_limit: &str) -> bool {
    date.get(..4) == month_limit.get(..4)
        && date
            .get(5..7)
            .is_some_and(|month| month <= &month_limit[5..7])
}

fn write_report(
    grouped: BTreeMap<String, AccountMonths>,
    accounts: &BTreeMap<String, Account>,
    budget_currency: &str,
    selection: Selection<'_>,
    limit_month: usize,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = budget_currency.to_owned();
    criteria[4] = selection.month_limit.to_owned();
    criteria[5] = selection.rate_date.to_owned();
    criteria[6] = selection.cost_center_start.to_owned();
    criteria[7] = selection.cost_center_end.to_owned();
    writer.write_record(criteria)?;

    let mut income = Vec::new();
    let mut expenses = Vec::new();
    let mut income_total = AccountMonths::default();
    let mut expense_total = AccountMonths::default();
    let mut rows = grouped.into_iter().collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        let left_kind = accounts
            .get(&left.0)
            .map(|account| account.income_expense.as_str())
            .unwrap_or("");
        let right_kind = accounts
            .get(&right.0)
            .map(|account| account.income_expense.as_str())
            .unwrap_or("");
        (left_kind, numeric_account(&left.0), &left.0).cmp(&(
            right_kind,
            numeric_account(&right.0),
            &right.0,
        ))
    });
    for (code, values) in rows {
        let account = accounts
            .get(&code)
            .ok_or("report account missing from chart")?;
        match account.income_expense.as_str() {
            "I" => {
                add_months(&mut income_total, &values)?;
                income.push((code, values, account.name.clone()));
            }
            "G" => {
                add_months(&mut expense_total, &values)?;
                expenses.push((code, values, account.name.clone()));
            }
            _ => {}
        }
    }

    let margin = subtract_months(&income_total, &expense_total)?;
    let report_accounts = income.into_iter().chain(expenses).collect::<Vec<_>>();
    for month in 0..limit_month {
        let period = format!("{}-{:02}", &selection.month_limit[..4], month + 1);
        write_section(
            &mut writer,
            "section",
            "INGRESOS",
            &period,
            selection,
            budget_currency,
        )?;
        for (code, values, name) in report_accounts
            .iter()
            .filter(|(code, _, _)| accounts[code].income_expense == "I")
        {
            write_month_row(
                &mut writer,
                "detail_month",
                code,
                name,
                &period,
                values.execution[month],
                values.budget[month],
                selection,
                budget_currency,
            )?;
        }
        write_month_row(
            &mut writer,
            "income_total_month",
            "",
            "TOTAL INGRESOS",
            &period,
            income_total.execution[month],
            income_total.budget[month],
            selection,
            budget_currency,
        )?;
        write_section(
            &mut writer,
            "section",
            "GASTOS",
            &period,
            selection,
            budget_currency,
        )?;
        for (code, values, name) in report_accounts
            .iter()
            .filter(|(code, _, _)| accounts[code].income_expense == "G")
        {
            write_month_row(
                &mut writer,
                "detail_month",
                code,
                name,
                &period,
                values.execution[month],
                values.budget[month],
                selection,
                budget_currency,
            )?;
        }
        write_month_row(
            &mut writer,
            "expense_total_month",
            "",
            "TOTAL GASTOS",
            &period,
            expense_total.execution[month],
            expense_total.budget[month],
            selection,
            budget_currency,
        )?;
        write_month_row(
            &mut writer,
            "contribution_margin_month",
            "",
            "MARGEN DE CONTRIBUCION",
            &period,
            margin.execution[month],
            margin.budget[month],
            selection,
            budget_currency,
        )?;
    }

    for (code, values, name) in report_accounts {
        let (execution, budget) = sums_to(&values, limit_month)?;
        write_ytd_row(
            &mut writer,
            "detail_ytd",
            &code,
            &name,
            execution,
            budget,
            selection,
            budget_currency,
        )?;
    }
    let (income_execution, income_budget) = sums_to(&income_total, limit_month)?;
    write_ytd_row(
        &mut writer,
        "income_total_ytd",
        "",
        "TOTAL INGRESOS",
        income_execution,
        income_budget,
        selection,
        budget_currency,
    )?;
    let (expense_execution, expense_budget) = sums_to(&expense_total, limit_month)?;
    write_ytd_row(
        &mut writer,
        "expense_total_ytd",
        "",
        "TOTAL GASTOS",
        expense_execution,
        expense_budget,
        selection,
        budget_currency,
    )?;
    let (margin_execution, margin_budget) = sums_to(&margin, limit_month)?;
    write_ytd_row(
        &mut writer,
        "contribution_margin_ytd",
        "",
        "MARGEN DE CONTRIBUCION",
        margin_execution,
        margin_budget,
        selection,
        budget_currency,
    )?;
    writer.flush()?;
    Ok(())
}

fn numeric_account(code: &str) -> u64 {
    code.parse().unwrap_or(u64::MAX)
}

fn add_months(target: &mut AccountMonths, source: &AccountMonths) -> Result<(), Box<dyn Error>> {
    for month in 0..12 {
        target.execution[month] = target.execution[month]
            .checked_add(source.execution[month])
            .ok_or("total execution overflow")?;
        target.budget[month] = target.budget[month]
            .checked_add(source.budget[month])
            .ok_or("total budget overflow")?;
    }
    Ok(())
}

fn subtract_months(
    left: &AccountMonths,
    right: &AccountMonths,
) -> Result<AccountMonths, Box<dyn Error>> {
    let mut result = AccountMonths::default();
    for month in 0..12 {
        result.execution[month] = left.execution[month]
            .checked_sub(right.execution[month])
            .ok_or("contribution margin overflow")?;
        result.budget[month] = left.budget[month]
            .checked_sub(right.budget[month])
            .ok_or("contribution margin overflow")?;
    }
    Ok(result)
}

fn sums_to(values: &AccountMonths, limit_month: usize) -> Result<(i128, i128), Box<dyn Error>> {
    let mut execution = 0_i128;
    let mut budget = 0_i128;
    for month in 0..limit_month {
        execution = execution
            .checked_add(values.execution[month])
            .ok_or("YTD execution overflow")?;
        budget = budget
            .checked_add(values.budget[month])
            .ok_or("YTD budget overflow")?;
    }
    Ok((execution, budget))
}

fn write_section<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    label: &str,
    period: &str,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.cost_center_start.to_owned();
    row[7] = selection.cost_center_end.to_owned();
    row[8] = period.to_owned();
    row[10] = label.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_month_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    period: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[8] = period.to_owned();
    row[11] = money(execution);
    row[12] = money(budget);
    row[13] = percent_string(monthly_variance_percent(execution, budget)?)?;
    writer.write_record(row)?;
    Ok(())
}

fn write_ytd_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    name: &str,
    execution: i128,
    budget: i128,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Result<(), Box<dyn Error>> {
    let mut row = base_row(record_type, code, name, selection, budget_currency);
    row[11] = money(execution);
    row[12] = money(budget);
    row[14] = money(execution);
    row[15] = money(budget);
    row[16] = money(
        execution
            .checked_sub(budget)
            .ok_or("YTD variance overflow")?,
    );
    row[17] = percent_string(ytd_percent_variance(execution, budget)?)?;
    writer.write_record(row)?;
    Ok(())
}

fn base_row(
    record_type: &str,
    code: &str,
    name: &str,
    selection: Selection<'_>,
    budget_currency: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month_limit.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.cost_center_start.to_owned();
    row[7] = selection.cost_center_end.to_owned();
    row[9] = code.to_owned();
    row[10] = name.to_owned();
    row
}

fn monthly_variance_percent(execution: i128, budget: i128) -> Result<i128, Box<dyn Error>> {
    if budget == 0 {
        return Ok(0);
    }
    10_000_i128
        .checked_sub(ratio_100ths(execution, budget)?)
        .ok_or_else(|| "monthly percentage overflow".into())
}

fn ytd_percent_variance(execution: i128, budget: i128) -> Result<i128, Box<dyn Error>> {
    if budget == 0 {
        return Ok(0);
    }
    ratio_100ths(execution, budget)?
        .checked_sub(10_000)
        .ok_or_else(|| "YTD percentage overflow".into())
}

fn ratio_100ths(numerator: i128, denominator: i128) -> Result<i128, Box<dyn Error>> {
    let scaled = numerator.checked_mul(10_000).ok_or("percentage overflow")?;
    let quotient = scaled / denominator;
    let remainder = scaled % denominator;
    let round_up = remainder.unsigned_abs() * 2 >= denominator.unsigned_abs();
    if round_up {
        quotient
            .checked_add(if (scaled < 0) == (denominator < 0) {
                1
            } else {
                -1
            })
            .ok_or_else(|| "percentage overflow".into())
    } else {
        Ok(quotient)
    }
}

fn percent_string(value: i128) -> Result<String, Box<dyn Error>> {
    let magnitude = value.unsigned_abs();
    let whole = magnitude / 100;
    if whole > u128::from(u64::MAX) {
        return Err("percentage overflow".into());
    }
    Ok(format!(
        "{}{}.{:02}",
        if value < 0 { "-" } else { "" },
        whole,
        magnitude % 100
    ))
}
