use crate::vouchers::{column, deleted};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

pub fn import_accounts(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut writer = csv::Writer::from_writer(out);
    let mut codes = HashSet::new();
    writer.write_record(["code", "name"])?;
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
        writer.write_record([&row[code], &row[name]])?;
    }
    writer.flush()?;
    Ok(())
}
