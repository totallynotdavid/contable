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

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for ((table, code), (name, side)) in types {
        writer.write_record([table, code, name, side])?;
    }
    writer.flush()?;
    Ok(())
}
