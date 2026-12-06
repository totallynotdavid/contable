use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 2] = ["code", "name"];
const MAX_CODE_LENGTH: usize = 3;
const MAX_NAME_CHARS: usize = 60;

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let mut areas = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || row[table].trim() != "26" {
            continue;
        }
        let row_number = index + 2;
        let key = row[code].trim().to_owned();
        let description = row[name].trim_end().to_owned();
        validate(&key, &description).map_err(|error| format!("row {row_number}: {error}"))?;
        if areas.insert(key.clone(), description).is_some() {
            return Err(format!("row {row_number}: duplicate area {key}").into());
        }
    }
    write_areas(areas, out)
}

pub(crate) fn load(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err("area columns must be code,name".into());
    }
    let mut areas = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        validate(&row[0], &row[1]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if areas.insert(row[0].to_owned(), row[1].to_owned()).is_some() {
            return Err(format!("row {}: duplicate area {}", index + 2, &row[0]).into());
        }
    }
    Ok(areas)
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let areas = load(&fs::read(path)?)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, name) in areas {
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
    let mut areas = load(&fs::read(path)?)?;
    if areas.contains_key(code) {
        return Err(format!("duplicate area {code}").into());
    }
    areas.insert(code.to_owned(), name.to_owned());
    write_areas(areas, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, name)?;
    let mut areas = load(&fs::read(path)?)?;
    let current = areas.get_mut(code).ok_or("unknown area")?;
    *current = name.to_owned();
    write_areas(areas, out)
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut areas = load(&fs::read(path)?)?;
    if !areas.contains_key(code) {
        return Err("unknown area".into());
    }
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    if let Some(index) = headers.iter().position(|name| name == "area") {
        for row in reader.records() {
            let row = row?;
            if row.get(index) == Some(code) {
                return Err(format!("area {code} is used by the journal").into());
            }
        }
    }
    areas.remove(code);
    write_areas(areas, out)
}

fn validate(code: &str, name: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty()
        || code.len() > MAX_CODE_LENGTH
        || !code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("area code must contain one to three ASCII letters or digits".into());
    }
    if name.trim().is_empty() {
        return Err("area name is required".into());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err("area name must contain at most 60 characters".into());
    }
    Ok(())
}

fn write_areas(areas: BTreeMap<String, String>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, name) in areas {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}
