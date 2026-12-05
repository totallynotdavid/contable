use crate::vouchers::column;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

use super::valid_date;

#[derive(Clone, Copy)]
enum Seleccion {
    Todos,
    Faltantes,
}

impl Seleccion {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "todos" => Ok(Self::Todos),
            "faltantes" => Ok(Self::Faltantes),
            _ => Err("selection must be todos or faltantes".into()),
        }
    }
}

pub fn emitir(
    states: &Path,
    month: &str,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    selection: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selection = Seleccion::parse(selection)?;
    if month.len() != 7
        || month.as_bytes()[4] != b'-'
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !valid_date(&format!("{month}-01"))
    {
        return Err("month must be YYYY-MM".into());
    }
    if subjournal.len() != 2 || !subjournal.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("subjournal must contain two digits".into());
    }

    let start = parse_voucher(voucher_start, month)?;
    let end = parse_voucher(voucher_end, month)?;
    if start > end {
        return Err("invalid voucher range".into());
    }

    let data = fs::read(states)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let state_subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let finalized_hash = column(&headers, "finalized_hash")?;
    let first_voucher = format!("{}0001", &month[5..7]);
    let mut seen = HashSet::new();
    let mut selected = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let key = (row[state_subjournal].to_owned(), row[voucher].to_owned());
        let row_status = row[status].to_owned();
        let hash = &row[finalized_hash];
        if key.0.len() != 2
            || !key.0.bytes().all(|byte| byte.is_ascii_digit())
            || key.1.is_empty()
            || !valid_date(&row[date])
            || !matches!(row_status.as_str(), "P" | "F")
            || (row_status == "P" && !hash.is_empty())
            || (row_status == "F" && hash.is_empty())
        {
            return Err(format!("row {}: invalid voucher status row", index + 2).into());
        }
        if !seen.insert(key.clone()) {
            return Err(format!("duplicate voucher status for {}/{}", key.0, key.1).into());
        }
        if row_subjournal_matches(&row[date], &key.0, month, subjournal) {
            selected.insert(key.1, row_status);
        }
    }

    if !selected.contains_key(&first_voucher) {
        return Err(format!(
            "first voucher {first_voucher} is missing for {month} subjournal {subjournal}"
        )
        .into());
    }
    if !selected.contains_key(voucher_start) || !selected.contains_key(voucher_end) {
        return Err(
            "voucher range endpoints must exist in the selected month and subjournal".into(),
        );
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["month", "subjournal", "voucher", "status"])?;
    for number in start..=end {
        let voucher = format!("{}{:04}", &month[5..7], number);
        let row_status = selected
            .get(&voucher)
            .map(String::as_str)
            .unwrap_or("missing");
        if matches!(selection, Seleccion::Faltantes) && row_status != "missing" {
            continue;
        }
        writer.write_record([month, subjournal, voucher.as_str(), row_status])?;
    }
    writer.flush()?;
    Ok(())
}

fn parse_voucher(value: &str, month: &str) -> Result<u16, Box<dyn Error>> {
    if value.len() != 6
        || !value.starts_with(&month[5..7])
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("voucher {value} must use the selected month and four digits").into());
    }
    let number = value[2..]
        .parse::<u16>()
        .map_err(|_| format!("invalid voucher number {value}"))?;
    if !(1..=9999).contains(&number) {
        return Err(format!("invalid voucher number {value}").into());
    }
    Ok(number)
}

fn row_subjournal_matches(date: &str, row_subjournal: &str, month: &str, subjournal: &str) -> bool {
    date.starts_with(month) && row_subjournal == subjournal
}
