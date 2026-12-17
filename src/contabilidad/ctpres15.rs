use crate::{
    contabilidad::importes::money,
    contabilidad::{
        comprobantes::{conversion, valid_date},
        ctpres12, ctpres30, ganancias_perdidas, tipo_cambio,
    },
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
    "month",
    "rate_date",
    "statement",
    "format_style",
    "format_table",
    "format_code",
    "format_name",
    "account",
    "account_name",
    "budget",
    "execution",
    "variance",
    "execution_percent_budget",
    "detail_accounts",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month: &'a str,
    pub rate_date: &'a str,
    pub statement: &'a str,
    pub format_style: &'a str,
    pub detail_accounts: &'a str,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    format_code: String,
    account: String,
}

#[derive(Clone, Default)]
struct Amounts {
    budget: i128,
    execution: i128,
    has_budget: bool,
    has_execution: bool,
}

pub fn emitir(
    periods_path: &Path,
    states_path: &Path,
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    formats_path: &Path,
    rates_path: &Path,
    centers_path: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let format_table = format_table(selection)?;
    let budget_rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = budget_rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let workpaper = ganancias_perdidas::load_workpaper(
        periods_path,
        states_path,
        journal_path,
        accounts_path,
        rates_path,
        formats_path,
        selection.month,
        selection.currency,
        format_table,
        centers_path,
        annexes_path,
        document_types_path,
    )?;
    let rate = if budget_currency == selection.currency {
        None
    } else {
        if selection.rate_date == "-" {
            return Err("budget conversion requires an exchange-rate date".into());
        }
        let rate = tipo_cambio::resolver_tasa(rates_path, selection.rate_date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&rate)?)
    };

    let mut grouped = BTreeMap::<GroupKey, Amounts>::new();
    for row in budget_rows {
        if row.period != selection.month || row.basis != "income" {
            continue;
        }
        if !row.statement.is_empty() && row.statement != format_table {
            continue;
        }
        let account = workpaper
            .accounts
            .get(&row.account)
            .ok_or_else(|| format!("budget account {} is missing from the chart", row.account))?;
        if !ganancias_perdidas::belongs_to_format(&row.account, account, format_table) {
            if row.statement.is_empty() {
                continue;
            }
            return Err(format!(
                "budget account {} is not eligible for Table {format_table}",
                row.account
            )
            .into());
        }
        if account.format_code.is_empty() {
            if row.statement.is_empty() {
                continue;
            }
            return Err(format!(
                "budget account {} has no Table {format_table} assignment",
                row.account
            )
            .into());
        }
        if !workpaper.format_names.contains_key(&account.format_code) {
            return Err(format!(
                "Table {format_table} format {} is missing",
                account.format_code
            )
            .into());
        }
        let amount = match rate {
            Some(rate) => conversion::convert_amount(row.amount, rate, &budget_currency)
                .map_err(|error| error.to_owned())?,
            None => row.amount,
        };
        let amounts = grouped
            .entry(GroupKey {
                format_code: account.format_code.clone(),
                account: row.account,
            })
            .or_default();
        amounts.budget = amounts
            .budget
            .checked_add(amount)
            .ok_or("monthly budget overflow")?;
        amounts.has_budget = true;
    }

    for (account_code, totals) in workpaper.totals {
        let account = workpaper
            .accounts
            .get(&account_code)
            .ok_or_else(|| format!("journal account {account_code} is missing from the chart"))?;
        if account.format_code.is_empty() {
            continue;
        }
        let normal = if account_code.starts_with('7') {
            totals.month_credit
        } else {
            totals.month_debit
        };
        let opposite = if account_code.starts_with('7') {
            totals.month_debit
        } else {
            totals.month_credit
        };
        let execution = normal
            .checked_sub(opposite)
            .ok_or("monthly execution overflow")?;
        let amounts = grouped
            .entry(GroupKey {
                format_code: account.format_code.clone(),
                account: account_code,
            })
            .or_default();
        amounts.execution = amounts
            .execution
            .checked_add(execution)
            .ok_or("monthly execution overflow")?;
        amounts.has_execution = true;
    }

    write_report(
        grouped,
        &workpaper.accounts,
        &workpaper.format_names,
        budget_currency,
        format_table,
        selection,
        out,
    )
}

fn format_table(selection: Selection<'_>) -> Result<&'static str, Box<dyn Error>> {
    ctpres30::validate_period(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.statement, "funcion" | "naturaleza") {
        return Err("statement must be funcion or naturaleza".into());
    }
    if !matches!(selection.format_style, "standard" | "alternate") {
        return Err("format must be standard or alternate".into());
    }
    if !matches!(selection.detail_accounts, "S" | "N") {
        return Err("detail accounts must be S or N".into());
    }
    if selection.rate_date != "-"
        && (!valid_date(selection.rate_date)
            || selection.rate_date.get(..7) != Some(selection.month))
    {
        return Err("rate date must be - or a valid date in the selected month".into());
    }
    match (selection.statement, selection.format_style) {
        ("funcion", "standard") => Ok("11"),
        ("naturaleza", "standard") => Ok("13"),
        ("funcion", "alternate") => Ok("21"),
        ("naturaleza", "alternate") => Ok("23"),
        _ => unreachable!(),
    }
}

fn write_report<W: Write>(
    grouped: BTreeMap<GroupKey, Amounts>,
    accounts: &HashMap<String, ganancias_perdidas::Account>,
    format_names: &HashMap<String, String>,
    budget_currency: String,
    format_table: &str,
    selection: Selection<'_>,
    out: W,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = budget_currency.clone();
    criteria[4] = selection.month.to_owned();
    criteria[5] = selection.rate_date.to_owned();
    criteria[6] = selection.statement.to_owned();
    criteria[7] = selection.format_style.to_owned();
    criteria[8] = format_table.to_owned();
    criteria[17] = selection.detail_accounts.to_owned();
    writer.write_record(criteria)?;

    let mut format_totals = BTreeMap::<String, Amounts>::new();
    let mut grand_total = Amounts::default();
    for (key, amounts) in &grouped {
        if !amounts.has_budget && !amounts.has_execution {
            continue;
        }
        add_totals(&mut grand_total, amounts)?;
        add_totals(
            format_totals.entry(key.format_code.clone()).or_default(),
            amounts,
        )?;
    }

    for (format_code, amounts) in &format_totals {
        let format_name = format_names
            .get(format_code)
            .ok_or_else(|| format!("Table {format_table} format {format_code} is missing"))?;
        if selection.detail_accounts == "S" {
            for (key, account_amounts) in grouped.iter().filter(|(key, values)| {
                key.format_code == *format_code && (values.has_budget || values.has_execution)
            }) {
                let account = accounts
                    .get(&key.account)
                    .ok_or_else(|| format!("missing account {}", key.account))?;
                write_row(
                    &mut writer,
                    "account_detail",
                    format_table,
                    format_code,
                    format_name,
                    &key.account,
                    &account.name,
                    account_amounts,
                    &budget_currency,
                    selection,
                )?;
            }
        }
        write_row(
            &mut writer,
            "format_total",
            format_table,
            format_code,
            format_name,
            "",
            "",
            amounts,
            &budget_currency,
            selection,
        )?;
    }
    if grand_total.has_budget || grand_total.has_execution {
        write_row(
            &mut writer,
            "grand_total",
            format_table,
            "",
            "",
            "",
            "",
            &grand_total,
            &budget_currency,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn add_totals(target: &mut Amounts, source: &Amounts) -> Result<(), Box<dyn Error>> {
    target.budget = target
        .budget
        .checked_add(source.budget)
        .ok_or("budget total overflow")?;
    target.execution = target
        .execution
        .checked_add(source.execution)
        .ok_or("execution total overflow")?;
    target.has_budget |= source.has_budget;
    target.has_execution |= source.has_execution;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    format_table: &str,
    format_code: &str,
    format_name: &str,
    account_code: &str,
    account_name: &str,
    amounts: &Amounts,
    budget_currency: &str,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = budget_currency.to_owned();
    row[4] = selection.month.to_owned();
    row[5] = selection.rate_date.to_owned();
    row[6] = selection.statement.to_owned();
    row[7] = selection.format_style.to_owned();
    row[8] = format_table.to_owned();
    row[9] = format_code.to_owned();
    row[10] = format_name.to_owned();
    row[11] = account_code.to_owned();
    row[12] = account_name.to_owned();
    row[13] = money(amounts.budget);
    row[14] = money(amounts.execution);
    row[15] = money(ctpres12::variance(amounts.budget, amounts.execution)?);
    row[16] = ctpres12::percent_budget(amounts.execution, amounts.budget)?;
    row[17] = selection.detail_accounts.to_owned();
    writer.write_record(row)?;
    Ok(())
}
