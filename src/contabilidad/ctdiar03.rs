use crate::vouchers::{self, cents, column, money};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 8] = [
    "record_type",
    "currency",
    "digits",
    "account",
    "account_name",
    "debit",
    "credit",
    "scope",
];

pub struct Selection<'a> {
    pub currency: &'a str,
    pub digits: u8,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("journal line has an invalid debit/credit side".into()),
        };
        *total = total.checked_add(amount).ok_or("account total overflow")?;
        Ok(())
    }

    fn combine(&mut self, other: &Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.digits, 2 | 3 | 8) {
        return Err("account digits must be 2, 3, or 8".into());
    }

    let account_names = load_account_names(&fs::read(accounts)?)?;
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut grouped: BTreeMap<String, Totals> = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row.get(currency) != Some(selection.currency) {
            continue;
        }
        let account_code = row[account].trim();
        if account_code.is_empty() || !account_code.is_ascii() {
            return Err(format!("row {row_number}: invalid account code").into());
        }
        if !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let amount = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        grouped
            .entry(
                account_code
                    .chars()
                    .take(selection.digits as usize)
                    .collect(),
            )
            .or_default()
            .add(&row[side], amount)
            .map_err(|error| format!("row {row_number}: {error}"))?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.currency,
        &selection.digits.to_string(),
        "",
        "",
        "",
        "",
        "partial",
    ])?;
    let mut general = Totals::default();
    for (account, totals) in grouped {
        general.combine(&totals)?;
        writer.write_record([
            "account",
            selection.currency,
            &selection.digits.to_string(),
            &account,
            account_names
                .get(&account)
                .map(String::as_str)
                .unwrap_or(""),
            &money(totals.debit),
            &money(totals.credit),
            "partial",
        ])?;
    }
    writer.write_record([
        "general_total",
        selection.currency,
        &selection.digits.to_string(),
        "",
        "",
        &money(general.debit),
        &money(general.credit),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let account_code = row[code].trim();
        let account_name = row[name].trim();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(format!("account row {row_number} has no code or name").into());
        }
        if names
            .insert(account_code.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(names)
}
