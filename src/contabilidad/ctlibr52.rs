use crate::{
    contabilidad::{comprobantes, periodos, subdiarios},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 15] = [
    "record_type",
    "month",
    "currency",
    "subjournal_start",
    "subjournal_end",
    "date",
    "subjournal",
    "subjournal_name",
    "voucher",
    "account",
    "account_name",
    "glosa",
    "debit",
    "credit",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub subjournal_start: &'a str,
    pub subjournal_end: &'a str,
}

struct Movement {
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    glosa: String,
    debit: i128,
    credit: i128,
}

pub fn emitir(
    periods: &Path,
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    periodos::validar_consolidado(periods, selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    validate_subjournal_code(selection.subjournal_start)?;
    validate_subjournal_code(selection.subjournal_end)?;
    if selection.subjournal_start > selection.subjournal_end {
        return Err("subjournal start must not be greater than end".into());
    }

    let subjournal_data = fs::read(subjournals)?;
    let valid_codes = subdiarios::codigos_validos(&subjournal_data)?;
    let subjournal_names = load_subjournal_names(&subjournal_data)?;
    for code in [selection.subjournal_start, selection.subjournal_end] {
        if !valid_codes.contains(code) {
            return Err(format!("unknown subjournal {code}").into());
        }
    }
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let movements = select_movements(
        &fs::read(journal)?,
        &selection,
        &valid_codes,
        &account_names,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.month,
        selection.currency,
        selection.subjournal_start,
        selection.subjournal_end,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;
    for movement in movements {
        let subjournal_name = subjournal_names
            .get(&movement.subjournal)
            .map(String::as_str)
            .unwrap_or("");
        let account_name = account_names
            .get(&movement.account)
            .ok_or_else(|| format!("unknown account {}", movement.account))?;
        writer.write_record([
            "movement",
            selection.month,
            selection.currency,
            selection.subjournal_start,
            selection.subjournal_end,
            &movement.date,
            &movement.subjournal,
            subjournal_name,
            &movement.voucher,
            &movement.account,
            account_name,
            &movement.glosa,
            &money(movement.debit),
            &money(movement.credit),
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_subjournal_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 2 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one or two letters or digits".into());
    }
    Ok(())
}

fn load_subjournal_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut names = HashMap::new();
    for row in csv::Reader::from_reader(data).records() {
        let row = row?;
        names.insert(row[0].to_owned(), row[1].to_owned());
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
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn select_movements(
    journal: &[u8],
    selection: &Selection<'_>,
    valid_codes: &HashSet<String>,
    account_names: &HashMap<String, String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let month_prefix = format!("{}-", selection.month);
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let book = row[subjournal].trim();
        if row.get(currency) != Some(selection.currency)
            || !row[date].starts_with(&month_prefix)
            || book < selection.subjournal_start
            || book > selection.subjournal_end
        {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if book.is_empty() || (!valid_codes.contains(book) && !subdiarios::is_system_code(book)) {
            return Err(format!("row {row_number}: unknown subjournal {book}").into());
        }
        if row[voucher].is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let account_code = row[account].trim();
        if account_code.is_empty() || !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let amount = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        movements.push(Movement {
            date: row[date].to_owned(),
            subjournal: book.to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            glosa: memo.map(|index| row[index].to_owned()).unwrap_or_default(),
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let column = matches.next();
    if matches.next().is_some() {
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(column)
}
