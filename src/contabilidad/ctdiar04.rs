use crate::{
    contabilidad::{comprobantes, subdiarios},
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 14] = [
    "record_type",
    "currency",
    "subjournal_start",
    "subjournal_end",
    "digits",
    "print_date",
    "report_date",
    "subjournal",
    "subjournal_name",
    "account",
    "account_name",
    "debit",
    "credit",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub subjournal_start: &'a str,
    pub subjournal_end: &'a str,
    pub digits: u8,
    pub print_date: &'a str,
    pub report_date: &'a str,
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
    subjournals: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.digits, 2 | 3 | 8) {
        return Err("account digits must be 2, 3, or 8".into());
    }
    let print_date = match selection.print_date {
        "S" => true,
        "N" => false,
        _ => return Err("print-date must be S or N".into()),
    };
    let report_date = if print_date {
        if !comprobantes::valid_date(selection.report_date) {
            return Err("report date must be YYYY-MM-DD when print-date is S".into());
        }
        selection.report_date
    } else {
        if selection.report_date != "-" {
            return Err("report date must be - when print-date is N".into());
        }
        ""
    };
    validate_subjournal_code(selection.subjournal_start)?;
    validate_subjournal_code(selection.subjournal_end)?;
    if selection.subjournal_start > selection.subjournal_end {
        return Err("subjournal start must not be greater than end".into());
    }

    let subjournal_data = fs::read(subjournals)?;
    let valid_codes = subdiarios::codigos_validos(&subjournal_data)?;
    let names = load_names(&subjournal_data)?;
    for code in [selection.subjournal_start, selection.subjournal_end] {
        if !valid_codes.contains(code) {
            return Err(format!("unknown subjournal {code}").into());
        }
    }
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut grouped: BTreeMap<(String, String), Totals> = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row.get(currency) != Some(selection.currency)
            || row[subjournal] < *selection.subjournal_start
            || row[subjournal] > *selection.subjournal_end
        {
            continue;
        }
        let subjournal_code = row[subjournal].trim();
        if !valid_codes.contains(subjournal_code) && !subdiarios::is_system_code(subjournal_code) {
            return Err(format!("row {row_number}: unknown subjournal {subjournal_code}").into());
        }
        let account_code = row[account].trim();
        if account_code.is_empty() || !account_code.is_ascii() {
            return Err(format!("row {row_number}: invalid account code").into());
        }
        if !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let amount = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let group_code = account_code
            .chars()
            .take(selection.digits as usize)
            .collect();
        grouped
            .entry((subjournal_code.to_owned(), group_code))
            .or_default()
            .add(&row[side], amount)
            .map_err(|error| format!("row {row_number}: {error}"))?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let digits = selection.digits.to_string();
    writer.write_record([
        "criteria",
        selection.currency,
        selection.subjournal_start,
        selection.subjournal_end,
        &digits,
        selection.print_date,
        report_date,
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;

    let mut general = Totals::default();
    let mut current_subjournal = String::new();
    let mut subjournal_total = Totals::default();
    for ((subjournal, account), totals) in grouped {
        if !current_subjournal.is_empty() && current_subjournal != subjournal {
            write_total(
                &mut writer,
                "subjournal_total",
                selection,
                report_date,
                &current_subjournal,
                names
                    .get(&current_subjournal)
                    .map(String::as_str)
                    .unwrap_or(""),
                &subjournal_total,
            )?;
            general.combine(&subjournal_total)?;
            subjournal_total = Totals::default();
        }
        current_subjournal = subjournal.clone();
        let subjournal_name = names.get(&subjournal).map(String::as_str).unwrap_or("");
        writer.write_record([
            "account",
            selection.currency,
            selection.subjournal_start,
            selection.subjournal_end,
            &digits,
            selection.print_date,
            report_date,
            &subjournal,
            subjournal_name,
            &account,
            account_names
                .get(&account)
                .map(String::as_str)
                .unwrap_or(""),
            &money(totals.debit),
            &money(totals.credit),
            "partial",
        ])?;
        subjournal_total.combine(&totals)?;
    }
    if !current_subjournal.is_empty() {
        write_total(
            &mut writer,
            "subjournal_total",
            selection,
            report_date,
            &current_subjournal,
            names
                .get(&current_subjournal)
                .map(String::as_str)
                .unwrap_or(""),
            &subjournal_total,
        )?;
        general.combine(&subjournal_total)?;
    }
    write_total(
        &mut writer,
        "general_total",
        selection,
        report_date,
        "",
        "",
        &general,
    )?;
    writer.flush()?;
    Ok(())
}

fn validate_subjournal_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 2 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one or two letters or digits".into());
    }
    Ok(())
}

fn load_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let subjournal_code = row[code].trim();
        let subjournal_name = row[name].trim();
        if subjournal_code.is_empty() || subjournal_name.is_empty() {
            return Err(format!("subjournal row {row_number} has no code or name").into());
        }
        if names
            .insert(subjournal_code.to_owned(), subjournal_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate subjournal {subjournal_code}").into());
        }
    }
    Ok(names)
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

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    selection: Selection<'_>,
    report_date: &str,
    subjournal: &str,
    subjournal_name: &str,
    totals: &Totals,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type,
        selection.currency,
        selection.subjournal_start,
        selection.subjournal_end,
        &selection.digits.to_string(),
        selection.print_date,
        report_date,
        subjournal,
        subjournal_name,
        "",
        "",
        &money(totals.debit),
        &money(totals.credit),
        "partial",
    ])?;
    Ok(())
}
