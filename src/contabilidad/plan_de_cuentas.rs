use crate::vouchers::{column, deleted};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

pub fn import_accounts(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let kind = column(&headers, "PVTIPCTA")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut writer = csv::Writer::from_writer(out);
    let mut codes = HashSet::new();
    writer.write_record(["code", "name", "type"])?;
    for row in reader.records() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        writer.write_record([&row[code], &row[name], &row[kind]])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut codes = HashSet::new();
    let mut accounts = Vec::new();
    let query = query.to_lowercase();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        if query.is_empty()
            || row[code].to_lowercase().contains(&query)
            || row[name].to_lowercase().contains(&query)
        {
            accounts.push((row[code].to_owned(), row[name].to_owned()));
        }
    }
    accounts.sort();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in accounts {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}
