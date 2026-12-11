use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 4] = ["table", "code", "name", "side"];
pub(crate) const BANK_RECONCILIATION_DOCUMENTS: [&str; 6] = ["EN", "CH", "NA", "ND", "XA", "XC"];

type DocumentTypes = BTreeMap<(String, String), (String, String)>;

fn split_bank_type(raw: &str, row_number: usize) -> Result<(String, String), Box<dyn Error>> {
    let description: Vec<_> = raw.chars().collect();
    let side_index = description
        .iter()
        .rposition(|character| !character.is_whitespace())
        .ok_or_else(|| format!("row {row_number}: bank document type has no debit/credit side"))?;
    if !(58..60).contains(&side_index) {
        return Err(format!(
            "row {row_number}: bank document type debit/credit side must be D or H in character 59 or 60"
        )
        .into());
    }
    let side = description[side_index];
    if !matches!(side, 'D' | 'H') {
        return Err(format!("row {row_number}: bank document type side must be D or H").into());
    }
    let name = description[..side_index]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_owned();
    Ok((name, side.to_string()))
}

fn parse(data: &[u8]) -> Result<DocumentTypes, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("document type columns must be {}", HEADERS.join(",")).into());
    }

    let mut types = DocumentTypes::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != HEADERS.len() {
            return Err(format!("row {row_number}: expected four document type fields").into());
        }
        let table = row[0].to_owned();
        let code = row[1].to_owned();
        let name = row[2].to_owned();
        let side = row[3].to_owned();
        if !matches!(table.as_str(), "06" | "15") || code.is_empty() || name.trim().is_empty() {
            return Err(format!("row {row_number}: invalid document type").into());
        }
        if (table == "06" && !side.is_empty())
            || (table == "15" && !matches!(side.as_str(), "D" | "H"))
        {
            return Err(
                format!("row {row_number}: invalid document type side for table {table}").into(),
            );
        }
        if types
            .insert((table.clone(), code.clone()), (name, side))
            .is_some()
        {
            return Err(format!("duplicate document type {table}/{code}").into());
        }
    }
    Ok(types)
}

pub(crate) fn load_names(
    path: &Path,
    table_filter: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(parse(&fs::read(path)?)?
        .into_iter()
        .filter_map(|((table, code), (name, _))| (table == table_filter).then_some((code, name)))
        .collect())
}

pub(crate) fn load_keys(data: &[u8]) -> Result<HashSet<(String, String)>, Box<dyn Error>> {
    Ok(parse(data)?.into_keys().collect())
}

pub(crate) fn load_bank_sides(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(parse(&fs::read(path)?)?
        .into_iter()
        .filter_map(|((table, code), (_, side))| (table == "15").then_some((code, side)))
        .collect())
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut types = DocumentTypes::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || !matches!(row.get(table), Some("06" | "15")) {
            continue;
        }
        let row_number = index + 2;
        let table = row[table].to_owned();
        let code = row[code].to_owned();
        let raw_description = row[description].as_ref();
        let (name, side) = if table == "15" {
            split_bank_type(raw_description, row_number)?
        } else {
            (raw_description.trim_end().to_owned(), String::new())
        };
        if code.is_empty() || name.trim().is_empty() {
            return Err(format!("row {row_number}: invalid document type").into());
        }
        if types
            .insert((table.clone(), code.clone()), (name, side))
            .is_some()
        {
            return Err(format!("duplicate document type {table}/{code}").into());
        }
    }

    write_types(&types, out)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_types(&DocumentTypes::new(), out)
}

pub fn agregar(
    path: &Path,
    headers_path: &Path,
    table: &str,
    code: &str,
    name: &str,
    side: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = table.trim();
    let code = code.trim();
    let name = name.trim();
    let side = if side == "-" { "" } else { side };
    validate_entry(headers_path, table, code, name, side)?;

    let mut types = parse(&fs::read(path)?)?;
    let key = (table.to_owned(), code.to_owned());
    if types.contains_key(&key) {
        return Err(format!("document type {table}/{code} already exists").into());
    }
    types.insert(key, (name.to_owned(), side.to_owned()));
    write_types(&types, out)
}

pub fn modificar(
    path: &Path,
    headers_path: &Path,
    table: &str,
    old_code: &str,
    new_code: &str,
    name: &str,
    side: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = table.trim();
    let old_code = old_code.trim();
    let new_code = new_code.trim();
    let name = name.trim();
    let side = if side == "-" { "" } else { side };
    validate_entry(headers_path, table, new_code, name, side)?;

    let mut types = parse(&fs::read(path)?)?;
    let old_key = (table.to_owned(), old_code.to_owned());
    if !types.contains_key(&old_key) {
        return Err(format!("document type {table}/{old_code} not found").into());
    }
    let new_key = (table.to_owned(), new_code.to_owned());
    if old_key != new_key && types.contains_key(&new_key) {
        return Err(format!("document type {table}/{new_code} already exists").into());
    }
    types.remove(&old_key);
    types.insert(new_key, (name.to_owned(), side.to_owned()));
    write_types(&types, out)
}

pub fn eliminar(
    path: &Path,
    table: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = table.trim();
    let code = code.trim();
    let mut types = parse(&fs::read(path)?)?;
    if types.remove(&(table.to_owned(), code.to_owned())).is_none() {
        return Err(format!("document type {table}/{code} not found").into());
    }
    write_types(&types, out)
}

pub fn consultar(
    path: &Path,
    table: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = table.trim();
    let code = code.trim();
    let types = parse(&fs::read(path)?)?;
    if !types.contains_key(&(table.to_owned(), code.to_owned())) {
        return Err(format!("document type {table}/{code} not found").into());
    }
    let selected = types
        .into_iter()
        .filter(|((row_table, row_code), _)| row_table == table && row_code == code)
        .collect();
    write_types(&selected, out)
}

pub fn listar(
    path: &Path,
    table_filter: &str,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table_filter = if table_filter == "-" {
        ""
    } else {
        table_filter.trim()
    };
    if !table_filter.is_empty() && !matches!(table_filter, "06" | "15") {
        return Err("table must be 06, 15, or -".into());
    }
    let query = query.trim().to_lowercase();
    let selected = parse(&fs::read(path)?)?
        .into_iter()
        .filter(|((table, code), (name, side))| {
            (table_filter.is_empty() || table == table_filter)
                && (query.is_empty()
                    || table.to_lowercase().contains(&query)
                    || code.to_lowercase().contains(&query)
                    || name.to_lowercase().contains(&query)
                    || side.to_lowercase().contains(&query))
        })
        .collect();
    write_types(&selected, out)
}

fn validate_entry(
    headers_path: &Path,
    table: &str,
    code: &str,
    name: &str,
    side: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(table, "06" | "15") {
        return Err("table must be 06 or 15".into());
    }
    let key_length = super::cabeceras_tablas_generales::key_length(headers_path, table)?;
    if code.is_empty()
        || code.trim() != code
        || code.chars().count() > key_length
        || code.chars().any(char::is_control)
    {
        return Err(format!("Table {table} code must contain 1 to {key_length} characters without padding or control characters").into());
    }
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(
            "document type name must contain 1 to 60 characters without control characters".into(),
        );
    }
    if (table == "06" && !side.is_empty()) || (table == "15" && !matches!(side, "D" | "H")) {
        return Err(format!("invalid side for Table {table}").into());
    }
    Ok(())
}

fn write_types(types: &DocumentTypes, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for ((table, code), (name, side)) in types {
        writer.write_record([table, code, name, side])?;
    }
    writer.flush()?;
    Ok(())
}
