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

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "currency",
    "month_start",
    "month_end",
    "account_start",
    "account_end",
    "period",
    "account",
    "account_name",
    "prior_balance",
    "debit",
    "credit",
    "net",
    "current_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub month_start: &'a str,
    pub month_end: &'a str,
}

#[derive(Clone, Copy, Default)]
struct MonthAmounts {
    opening: i128,
    debit: i128,
    credit: i128,
}

impl MonthAmounts {
    fn add_movement(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let target = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("side must be D or H".into()),
        };
        *target = target
            .checked_add(amount)
            .ok_or("monthly amount overflow")?;
        Ok(())
    }
}

#[derive(Default)]
struct AccountActivity {
    name: String,
    opening_before_start: i128,
    months: BTreeMap<String, MonthAmounts>,
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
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
    let subjournal = column(&headers, "subjournal")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut activity = BTreeMap::<String, AccountActivity>::new();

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
        let period = date_value
            .get(..7)
            .ok_or_else(|| format!("journal row {} has an invalid period", index + 2))?;
        if period > selection.month_end || row[currency].trim() != selection.currency {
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
        let amount_value = cents(row[amount].trim())
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let balance = activity.entry(account_code.to_owned()).or_default();
        if balance.name.is_empty() {
            balance.name = account_name.clone();
        }
        if period < selection.month_start {
            let signed = signed_amount(row[side].trim(), amount_value)?;
            balance.opening_before_start = balance
                .opening_before_start
                .checked_add(signed)
                .ok_or("opening balance overflow")?;
        } else {
            let month = balance.months.entry(period.to_owned()).or_default();
            if row[subjournal].trim() == "00" {
                let signed = signed_amount(row[side].trim(), amount_value)?;
                month.opening = month
                    .opening
                    .checked_add(signed)
                    .ok_or("opening balance overflow")?;
            } else {
                month.add_movement(row[side].trim(), amount_value)?;
            }
        }
    }

    write_report(activity, &months, selection, &mut out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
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
    let months = months_between(selection.month_start, selection.month_end)?;
    if months.len() > 12 {
        return Err("annual report range must not exceed twelve months".into());
    }
    Ok(())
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
    activity: BTreeMap<String, AccountActivity>,
    months: &[String],
    selection: Selection<'_>,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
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
    writer.write_record(criteria)?;

    for (account, balance) in activity {
        let has_activity = balance.opening_before_start != 0
            || balance
                .months
                .values()
                .any(|month| month.opening != 0 || month.debit != 0 || month.credit != 0);
        if !has_activity {
            continue;
        }
        let mut current = balance.opening_before_start;
        for period in months {
            let month = balance.months.get(period).copied().unwrap_or_default();
            let prior = current
                .checked_add(month.opening)
                .ok_or("prior balance overflow")?;
            let net = month
                .debit
                .checked_sub(month.credit)
                .ok_or("monthly net overflow")?;
            current = prior.checked_add(net).ok_or("current balance overflow")?;
            let mut record = vec![String::new(); HEADERS.len()];
            record[0] = "movement".to_owned();
            record[1] = "partial".to_owned();
            record[2] = selection.currency.to_owned();
            record[3] = selection.month_start.to_owned();
            record[4] = selection.month_end.to_owned();
            record[5] = selection.account_start.to_owned();
            record[6] = selection.account_end.to_owned();
            record[7] = period.clone();
            record[8] = account.clone();
            record[9] = balance.name.clone();
            record[10] = money(prior);
            record[11] = money(month.debit);
            record[12] = money(month.credit);
            record[13] = money(net);
            record[14] = money(current);
            writer.write_record(record)?;
        }
    }

    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
