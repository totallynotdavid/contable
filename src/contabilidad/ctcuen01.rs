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

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "year",
    "currency",
    "account_start",
    "account_end",
    "month_start",
    "month_end",
    "month",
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
    pub year: &'a str,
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
    fn add_opening(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let signed = match side {
            "D" | "+" => amount,
            "H" | "-" => amount.checked_neg().ok_or("opening balance overflow")?,
            _ => return Err("side must be D or H".into()),
        };
        self.opening = self
            .opening
            .checked_add(signed)
            .ok_or("opening balance overflow")?;
        Ok(())
    }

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

    fn has_values(self) -> bool {
        self.opening != 0 || self.debit != 0 || self.credit != 0
    }
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month_start = validate_selection(selection)?;
    let month_end = month_number(selection.month_end)?;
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
    let mut activity = BTreeMap::<String, [MonthAmounts; 12]>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date_value = row[date].trim();
        if !comprobantes::valid_date(date_value) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if date_value.get(..4) != Some(selection.year) || row[currency].trim() != selection.currency
        {
            continue;
        }
        let month = month_number(
            date_value
                .get(5..7)
                .ok_or("journal date must use YYYY-MM-DD")?,
        )?;
        if month > month_end {
            continue;
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        if !account_names.contains_key(account_code) {
            return Err(format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
            .into());
        }

        let amount_value = cents(row[amount].trim())
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let month_amounts = &mut activity.entry(account_code.to_owned()).or_default()[month - 1];
        if matches!(row[subjournal].trim(), "00" | "92") {
            month_amounts.add_opening(row[side].trim(), amount_value)?;
        } else {
            month_amounts.add_movement(row[side].trim(), amount_value)?;
        }
    }

    write_report(
        activity,
        &account_names,
        selection,
        month_start,
        month_end,
        &mut out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<usize, Box<dyn Error>> {
    if selection.year.len() != 4
        || !selection.year.bytes().all(|byte| byte.is_ascii_digit())
        || selection.year == "0000"
    {
        return Err("year must be YYYY".into());
    }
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
    let start = month_number(selection.month_start)?;
    let end = month_number(selection.month_end)?;
    if start > end {
        return Err("month range start must not be greater than end".into());
    }
    Ok(start)
}

fn month_number(value: &str) -> Result<usize, Box<dyn Error>> {
    let month = value
        .parse::<usize>()
        .map_err(|_| "month must be between 1 and 12")?;
    if !(1..=12).contains(&month) {
        return Err("month must be between 1 and 12".into());
    }
    Ok(month)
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

fn write_report(
    activity: BTreeMap<String, [MonthAmounts; 12]>,
    account_names: &HashMap<String, String>,
    selection: Selection<'_>,
    month_start: usize,
    month_end: usize,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.year.to_owned();
    criteria[3] = selection.currency.to_owned();
    criteria[4] = selection.account_start.to_owned();
    criteria[5] = selection.account_end.to_owned();
    criteria[6] = format!("{month_start:02}");
    criteria[7] = format!("{month_end:02}");
    writer.write_record(criteria)?;

    for (account, months) in activity {
        if !months
            .iter()
            .take(month_end)
            .any(|month| month.has_values())
        {
            continue;
        }
        let mut balance = 0_i128;
        for (index, month) in months.iter().take(month_end).enumerate() {
            let prior_balance = balance
                .checked_add(month.opening)
                .ok_or("prior balance overflow")?;
            let net = month
                .debit
                .checked_sub(month.credit)
                .ok_or("monthly net overflow")?;
            balance = prior_balance
                .checked_add(net)
                .ok_or("current balance overflow")?;
            let month_number = index + 1;
            if month_number < month_start {
                continue;
            }

            let mut row = vec![String::new(); HEADERS.len()];
            row[0] = "movement".to_owned();
            row[1] = "partial".to_owned();
            row[2] = selection.year.to_owned();
            row[3] = selection.currency.to_owned();
            row[4] = selection.account_start.to_owned();
            row[5] = selection.account_end.to_owned();
            row[6] = format!("{month_start:02}");
            row[7] = format!("{month_end:02}");
            row[8] = format!("{}-{month_number:02}", selection.year);
            row[9] = account.clone();
            row[10] = account_names
                .get(&account)
                .ok_or_else(|| format!("unknown account {account}"))?
                .clone();
            row[11] = money(prior_balance);
            row[12] = money(month.debit);
            row[13] = money(month.credit);
            row[14] = money(net);
            row[15] = money(balance);
            writer.write_record(row)?;
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
