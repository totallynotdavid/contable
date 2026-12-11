use crate::vouchers::{self, column};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const MAX_DESCRIPTION_CHARS: usize = 60;

pub(crate) fn load_centers(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(["code", "name"]) {
        return Err("cost center CSV columns must be code,name".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut centers = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        validate(&row[code], &row[name])?;
        if centers
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate cost center {}", &row[code]).into());
        }
    }
    Ok(centers)
}

fn validate(code: &str, name: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 6 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("cost center code must contain one to six letters or digits".into());
    }
    if name.trim().is_empty() {
        return Err("cost center name is required".into());
    }
    if name.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err("cost center name must contain at most 60 characters".into());
    }
    Ok(())
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let centers = load_centers(&std::fs::read(path)?)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in centers {
        if query.is_empty()
            || code.to_lowercase().contains(&query)
            || name.to_lowercase().contains(&query)
        {
            writer.write_record([code, name])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(path: &Path, code: &str, name: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    let mut centers = load_centers(&std::fs::read(path)?)?;
    if centers.contains_key(code) {
        return Err(format!("duplicate cost center {code}").into());
    }
    centers.insert(code.to_owned(), name.to_owned());
    write_centers(centers, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    let mut centers = load_centers(&std::fs::read(path)?)?;
    let current = centers.get_mut(code).ok_or("unknown cost center")?;
    *current = name.to_owned();
    write_centers(centers, out)
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    transfers: Option<&Path>,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut centers = load_centers(&std::fs::read(path)?)?;
    if !centers.contains_key(code) {
        return Err("unknown cost center".into());
    }
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    if let Some(index) = headers.iter().position(|name| name == "cost_center") {
        let deleted_column = headers.iter().position(|name| name == "_deleted");
        for (row_number, row) in reader.records().enumerate() {
            let row = row?;
            if vouchers::journal_row_is_deleted(&row, deleted_column, row_number + 2)? {
                continue;
            }
            if &row[index] == code {
                return Err(format!("cost center {code} is used by the journal").into());
            }
        }
    }
    if let Some(transfers) = transfers {
        if super::transferencias::uses_center(transfers, code)? {
            return Err(format!("cost center {code} is used by the transfer table").into());
        }
    }
    centers.remove(code);
    write_centers(centers, out)
}

fn write_centers(centers: BTreeMap<String, String>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in centers {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_centers(BTreeMap::new(), out)
}
