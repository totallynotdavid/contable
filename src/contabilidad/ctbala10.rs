use crate::{
    contabilidad::comprobantes,
    vouchers::{cents, column, journal_row_is_deleted, money},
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
    "month_start",
    "month_end",
    "account_start",
    "account_end",
    "break_digits",
    "decimals",
    "percentage_mode",
    "spacing",
    "title",
    "period",
    "account",
    "account_name",
    "net_balance",
    "display_balance",
    "percentage",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub month_start: &'a str,
    pub month_end: &'a str,
    pub break_digits: &'a str,
    pub decimals: bool,
    pub percentage_mode: &'a str,
    pub spacing: &'a str,
    pub title: &'a str,
}

#[derive(Default)]
struct AccountBalance {
    name: String,
    opening: i128,
    monthly: BTreeMap<String, i128>,
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let digits = validate_selection(selection)?;
    let months = months_between(selection.month_start, selection.month_end)?;
    let account_names = load_account_names(&fs::read(accounts_path)?)?;
    for account in [selection.account_start, selection.account_end] {
        if !account_names.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
    }

    let journal_data = fs::read(journal_path)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut balances = BTreeMap::<String, AccountBalance>::new();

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
        if !comprobantes::valid_date(date_value) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if date_value
            .get(..7)
            .is_none_or(|period| period > selection.month_end)
            || row[currency].trim() != selection.currency
        {
            continue;
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_name = account_names.get(account_code).ok_or_else(|| {
            format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
        })?;
        let group_code = if digits == 0 {
            account_code.to_owned()
        } else {
            account_code.chars().take(digits).collect()
        };
        let group_name = account_names
            .get(&group_code)
            .cloned()
            .unwrap_or_else(|| format!("Grupo contable {group_code}"));
        let signed_amount = signed_amount(
            row[side].trim(),
            cents(row[amount].trim())
                .map_err(|error| format!("journal row {}: {error}", index + 2))?,
        )?;
        let balance = balances.entry(group_code).or_default();
        if balance.name.is_empty() {
            balance.name = if digits == 0 {
                account_name.clone()
            } else {
                group_name
            };
        }
        let period = &date_value[..7];
        if period < selection.month_start {
            balance.opening = balance
                .opening
                .checked_add(signed_amount)
                .ok_or("opening balance overflow")?;
        } else {
            let month_amount = balance.monthly.entry(period.to_owned()).or_default();
            *month_amount = month_amount
                .checked_add(signed_amount)
                .ok_or("monthly balance overflow")?;
        }
    }

    write_report(balances, &months, selection, &mut out)
}

fn validate_selection(selection: Selection<'_>) -> Result<usize, Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    for month in [selection.month_start, selection.month_end] {
        validate_month(month)?;
    }
    if selection.month_start > selection.month_end {
        return Err("month range start must not be greater than end".into());
    }
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start.len() > 8
        || selection.account_end.len() > 8
        || selection.account_start > selection.account_end
    {
        return Err(
            "account range must be ordered and use codes of at most eight characters".into(),
        );
    }
    let digits = match selection.break_digits {
        "0" => 0,
        "2" => 2,
        "3" => 3,
        "4" => 4,
        _ => return Err("break digits must be 0, 2, 3, or 4".into()),
    };
    if !matches!(selection.percentage_mode, "vertical" | "horizontal") {
        return Err("percentage mode must be vertical or horizontal".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2".into());
    }
    if selection.title.chars().count() > 50 {
        return Err("report title must be at most 50 characters".into());
    }
    let months = months_between(selection.month_start, selection.month_end)?;
    if months.len() > 12 {
        return Err("annual report range must not exceed twelve months".into());
    }
    Ok(digits)
}

fn validate_month(value: &str) -> Result<(), Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 7
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || &bytes[..4] == b"0000"
        || !(1..=12).contains(&value[5..].parse::<u8>()?)
    {
        return Err(format!("invalid accounting month {value}; expected YYYY-MM").into());
    }
    Ok(())
}

fn months_between(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    validate_month(start)?;
    validate_month(end)?;
    if start > end {
        return Err("month range start must not be greater than end".into());
    }
    let mut year = start[..4].parse::<u16>()?;
    let mut month = start[5..].parse::<u8>()?;
    let end_year = end[..4].parse::<u16>()?;
    let end_month = end[5..].parse::<u8>()?;
    let mut months = Vec::new();
    loop {
        months.push(format!("{year:04}-{month:02}"));
        if year == end_year && month == end_month {
            break;
        }
        if month == 12 {
            year = year.checked_add(1).ok_or("accounting month overflow")?;
            month = 1;
        } else {
            month += 1;
        }
    }
    Ok(months)
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

fn signed_amount(side: &str, amount: i128) -> Result<i128, Box<dyn Error>> {
    match side {
        "D" | "+" => Ok(amount),
        "H" | "-" => amount.checked_neg().ok_or_else(|| "amount overflow".into()),
        _ => Err("side must be D or H".into()),
    }
}

fn write_report(
    balances: BTreeMap<String, AccountBalance>,
    months: &[String],
    selection: Selection<'_>,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut ending = BTreeMap::<(String, String), i128>::new();
    let mut period_totals = BTreeMap::<String, i128>::new();
    let mut account_totals = BTreeMap::<String, i128>::new();
    for (account, balance) in &balances {
        let mut current = balance.opening;
        for period in months {
            current = current
                .checked_add(balance.monthly.get(period).copied().unwrap_or_default())
                .ok_or("current balance overflow")?;
            ending.insert((period.clone(), account.clone()), current);
            let period_total = period_totals.entry(period.clone()).or_default();
            *period_total = period_total
                .checked_add(current)
                .ok_or("period total overflow")?;
            let account_total = account_totals.entry(account.clone()).or_default();
            *account_total = account_total
                .checked_add(current)
                .ok_or("account total overflow")?;
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = selection.month_start.to_owned();
    criteria[4] = selection.month_end.to_owned();
    criteria[5] = selection.account_start.to_owned();
    criteria[6] = selection.account_end.to_owned();
    criteria[7] = selection.break_digits.to_owned();
    criteria[8] = if selection.decimals { "S" } else { "N" }.to_owned();
    criteria[9] = selection.percentage_mode.to_owned();
    criteria[10] = selection.spacing.to_owned();
    criteria[11] = if selection.title.is_empty() {
        "MOVIMIENTO NETO DE CUENTAS".to_owned()
    } else {
        selection.title.to_owned()
    };
    writer.write_record(criteria)?;

    for (account, balance) in balances {
        let has_values =
            balance.opening != 0 || balance.monthly.values().any(|amount| *amount != 0);
        if !has_values {
            continue;
        }
        for period in months {
            let net = ending[&(period.clone(), account.clone())];
            let denominator = if selection.percentage_mode == "vertical" {
                period_totals[period]
            } else {
                account_totals[&account]
            };
            let percentage = percent(net, denominator)?;
            let mut record = vec![String::new(); HEADERS.len()];
            record[0] = "movement".to_owned();
            record[1] = "partial".to_owned();
            record[2] = selection.currency.to_owned();
            record[3] = selection.month_start.to_owned();
            record[4] = selection.month_end.to_owned();
            record[5] = selection.account_start.to_owned();
            record[6] = selection.account_end.to_owned();
            record[7] = selection.break_digits.to_owned();
            record[8] = if selection.decimals { "S" } else { "N" }.to_owned();
            record[9] = selection.percentage_mode.to_owned();
            record[10] = selection.spacing.to_owned();
            record[11] = if selection.title.is_empty() {
                "MOVIMIENTO NETO DE CUENTAS".to_owned()
            } else {
                selection.title.to_owned()
            };
            record[12] = period.clone();
            record[13] = account.clone();
            record[14] = balance.name.clone();
            record[15] = money(net);
            record[16] = display_money(net, selection.decimals)?;
            record[17] = percentage;
            writer.write_record(record)?;
        }
    }

    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn percent(value: i128, denominator: i128) -> Result<String, Box<dyn Error>> {
    if denominator == 0 {
        return Ok(String::new());
    }
    let numerator = value
        .checked_mul(10_000)
        .ok_or("percentage calculation overflow")?;
    let negative = (numerator < 0) ^ (denominator < 0);
    let numerator = numerator
        .checked_abs()
        .ok_or("percentage calculation overflow")?;
    let denominator = denominator
        .checked_abs()
        .ok_or("percentage calculation overflow")?;
    let rounded = numerator
        .checked_add(denominator / 2)
        .ok_or("percentage calculation overflow")?
        / denominator;
    let sign = if negative { "-" } else { "" };
    Ok(format!("{sign}{}.{:02}", rounded / 100, rounded % 100))
}

fn display_money(cents: i128, decimals: bool) -> Result<String, Box<dyn Error>> {
    if decimals {
        return Ok(money(cents));
    }
    let units = cents / 100;
    let remainder = cents % 100;
    let rounded = if remainder >= 50 {
        units.checked_add(1).ok_or("display amount overflow")?
    } else if remainder <= -50 {
        units.checked_sub(1).ok_or("display amount overflow")?
    } else {
        units
    };
    Ok(rounded.to_string())
}
