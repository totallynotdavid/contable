use crate::{
    contabilidad::ganancias_perdidas::{self, Account, Totals as Activity},
    contabilidad::importes::{cents, money},
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct ScopeTotals {
    historical: Amounts,
    adjustment: Amounts,
}

#[derive(Clone, Copy, Default)]
struct RubricTotals {
    month: ScopeTotals,
    accumulated: ScopeTotals,
}

#[derive(Clone, Copy, Default)]
struct AdjustmentTotals {
    month: Amounts,
    accumulated: Amounts,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    adjustments: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    columns: &str,
    include_zero: &str,
    language: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(columns, "mes" | "acumulado" | "ambos") {
        return Err("columns must be mes, acumulado, or ambos".into());
    }
    if !matches!(include_zero, "S" | "N") {
        return Err("include-zero must be S or N".into());
    }
    if !matches!(language, "es" | "en") {
        return Err("language must be es or en".into());
    }
    let statement = match format_table {
        "11" | "21" => "funcion",
        "13" | "23" => "naturaleza",
        _ => return Err("format table must be 11, 13, 21, or 23".into()),
    };

    validate_month(month)?;
    let workpaper = ganancias_perdidas::load_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        format_table,
        cost_centers,
        annexes,
        document_types,
    )?;
    let adjustments = load_adjustments(
        adjustments,
        month,
        currency,
        format_table,
        &workpaper.accounts,
        &workpaper.format_names,
    )?;
    let mut grouped = BTreeMap::<String, RubricTotals>::new();

    for (code, account) in &workpaper.accounts {
        if !ganancias_perdidas::belongs_to_format(code, account, format_table) {
            continue;
        }
        if account.format_code.is_empty()
            || !workpaper.format_names.contains_key(&account.format_code)
        {
            continue;
        }
        let historical = workpaper.totals.get(code);
        let adjustment = adjustments.get(code).copied().unwrap_or_default();
        if historical.is_none()
            && adjustment.month.debit == 0
            && adjustment.month.credit == 0
            && adjustment.accumulated.debit == 0
            && adjustment.accumulated.credit == 0
        {
            continue;
        }

        let total = grouped.entry(account.format_code.clone()).or_default();
        add_account(total, historical, adjustment)?;
    }
    if include_zero == "S" {
        for code in workpaper.format_names.keys() {
            grouped.entry(code.clone()).or_default();
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "scope",
        "parity",
        "month",
        "currency",
        "statement",
        "format_table",
        "format_code",
        "format_name",
        "historical_debit",
        "historical_credit",
        "adjustment_debit",
        "adjustment_credit",
        "adjusted_debit",
        "adjusted_credit",
    ])?;
    if matches!(columns, "mes" | "ambos") {
        write_scope(
            &mut writer,
            "mes",
            month,
            currency,
            statement,
            format_table,
            &grouped,
            &workpaper.format_names,
            false,
            include_zero == "S",
        )?;
    }
    if matches!(columns, "acumulado" | "ambos") {
        write_scope(
            &mut writer,
            "acumulado",
            month,
            currency,
            statement,
            format_table,
            &grouped,
            &workpaper.format_names,
            true,
            include_zero == "S",
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn add_account(
    target: &mut RubricTotals,
    historical: Option<&Activity>,
    adjustment: AdjustmentTotals,
) -> Result<(), Box<dyn Error>> {
    add_scope(
        &mut target.month,
        historical.map_or(0, |totals| totals.month_debit),
        historical.map_or(0, |totals| totals.month_credit),
        adjustment.month,
    )?;
    add_scope(
        &mut target.accumulated,
        historical.map_or(0, |totals| totals.accumulated_debit),
        historical.map_or(0, |totals| totals.accumulated_credit),
        adjustment.accumulated,
    )?;
    Ok(())
}

fn add_scope(
    target: &mut ScopeTotals,
    historical_debit: i128,
    historical_credit: i128,
    adjustment: Amounts,
) -> Result<(), Box<dyn Error>> {
    target.historical.debit = target
        .historical
        .debit
        .checked_add(historical_debit)
        .ok_or("historical debit total overflow")?;
    target.historical.credit = target
        .historical
        .credit
        .checked_add(historical_credit)
        .ok_or("historical credit total overflow")?;
    target.adjustment.debit = target
        .adjustment
        .debit
        .checked_add(adjustment.debit)
        .ok_or("adjustment debit total overflow")?;
    target.adjustment.credit = target
        .adjustment
        .credit
        .checked_add(adjustment.credit)
        .ok_or("adjustment credit total overflow")?;
    Ok(())
}

fn load_adjustments(
    path: &Path,
    selected_month: &str,
    selected_currency: &str,
    format_table: &str,
    accounts: &HashMap<String, Account>,
    format_names: &HashMap<String, String>,
) -> Result<HashMap<String, AdjustmentTotals>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let month = column(&headers, "month")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let selected_year = &selected_month[..4];
    let mut totals = HashMap::<String, AdjustmentTotals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        let row_month = row[month].trim();
        validate_month(row_month).map_err(|_| format!("row {line}: month must be YYYY-MM"))?;
        let row_currency = row[currency].trim();
        if !matches!(row_currency, "MN" | "US") {
            return Err(format!("row {line}: currency must be MN or US").into());
        }
        let account_code = row[account].trim();
        let account_data = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {line}: unknown account {account_code}"))?;
        let account_acm = account_data.inflation_adjustment.trim();
        if !matches!(account_acm, "" | "S" | "N") {
            return Err(format!(
                "row {line}: account {account_code} has invalid inflation_adjustment"
            )
            .into());
        }
        let amount =
            cents(&row[amount]).map_err(|error| format!("row {line}: invalid amount: {error}"))?;
        if amount < 0 {
            return Err(format!("row {line}: amount cannot be negative").into());
        }
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err(format!("row {line}: side must be D, H, +, or -").into()),
        };
        if row_currency != selected_currency
            || &row_month[..4] != selected_year
            || row_month > selected_month
        {
            continue;
        }
        if amount != 0 {
            if account_acm != "S" {
                return Err(format!(
                    "row {line}: account {account_code} has an adjustment but inflation_adjustment is not S"
                )
                .into());
            }
            if !ganancias_perdidas::belongs_to_format(account_code, account_data, format_table)
                || account_data.format_code.is_empty()
                || !format_names.contains_key(&account_data.format_code)
            {
                return Err(format!(
                    "row {line}: account {account_code} has no valid assignment for Table {format_table}"
                )
                .into());
            }
        }

        let entry = totals.entry(account_code.to_owned()).or_default();
        entry.accumulated.debit = entry
            .accumulated
            .debit
            .checked_add(debit)
            .ok_or("adjustment debit total overflow")?;
        entry.accumulated.credit = entry
            .accumulated
            .credit
            .checked_add(credit)
            .ok_or("adjustment credit total overflow")?;
        if row_month == selected_month {
            entry.month.debit = entry
                .month
                .debit
                .checked_add(debit)
                .ok_or("adjustment debit total overflow")?;
            entry.month.credit = entry
                .month
                .credit
                .checked_add(credit)
                .ok_or("adjustment credit total overflow")?;
        }
    }
    Ok(totals)
}

fn write_scope<W: Write>(
    writer: &mut csv::Writer<W>,
    scope: &str,
    month: &str,
    currency: &str,
    statement: &str,
    format_table: &str,
    groups: &BTreeMap<String, RubricTotals>,
    format_names: &HashMap<String, String>,
    accumulated: bool,
    include_zero: bool,
) -> Result<(), Box<dyn Error>> {
    for (format_code, total) in groups {
        let total = if accumulated {
            total.accumulated
        } else {
            total.month
        };
        if !include_zero
            && total.historical.debit == 0
            && total.historical.credit == 0
            && total.adjustment.debit == 0
            && total.adjustment.credit == 0
        {
            continue;
        }
        let adjusted_debit = total
            .historical
            .debit
            .checked_add(total.adjustment.debit)
            .ok_or("adjusted debit total overflow")?;
        let adjusted_credit = total
            .historical
            .credit
            .checked_add(total.adjustment.credit)
            .ok_or("adjusted credit total overflow")?;
        let format_name = format_names
            .get(format_code)
            .ok_or_else(|| format!("format {format_code} is missing from the catalog"))?;
        writer.write_record([
            scope,
            "partial",
            month,
            currency,
            statement,
            format_table,
            format_code,
            format_name,
            &money(total.historical.debit),
            &money(total.historical.credit),
            &money(total.adjustment.debit),
            &money(total.adjustment.credit),
            &money(adjusted_debit),
            &money(adjusted_credit),
        ])?;
    }
    Ok(())
}

fn validate_month(month: &str) -> Result<(), &'static str> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("invalid month");
    }
    let value = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&value) {
        return Err("invalid month");
    }
    Ok(())
}
