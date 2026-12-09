use crate::vouchers::{column, deleted};
use csv::Writer;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) type CodeCatalog = HashMap<String, HashSet<String>>;

pub(crate) fn load_code_catalog(data: &[u8]) -> Result<CodeCatalog, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut tables = HashMap::<String, HashSet<String>>::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != 3 {
            return Err(format!("row {}: invalid general-table catalog row", index + 2).into());
        }
        let table = record[0].trim();
        if !matches!(table, "03" | "S1" | "28" | "29") {
            continue;
        }
        let code = record[1].trim_end();
        if code.is_empty() {
            continue;
        }
        if code.len() > 8 || code.chars().any(char::is_control) {
            return Err(format!("row {}: invalid Table {table} code", index + 2).into());
        }
        if !tables
            .entry(table.to_owned())
            .or_default()
            .insert(code.to_owned())
        {
            return Err(format!("row {}: duplicate Table {table} code {code}", index + 2).into());
        }
    }
    Ok(tables)
}

pub fn emitir(path: &Path, selected_table: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let selected_table = if selected_table == "-" {
        ""
    } else {
        selected_table.trim()
    };
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen_headers = std::collections::HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;

    let mut output = Writer::from_writer(out);
    output.write_record(["table", "code", "name"])?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: general-table row has the wrong number of columns"
            )
            .into());
        }
        if deleted(&row[is_deleted])? {
            continue;
        }
        let table_code = row[table].trim();
        if !selected_table.is_empty() && table_code != selected_table {
            continue;
        }
        output.write_record([table_code, row[code].trim_end(), row[name].trim_end()])?;
    }
    output.flush()?;
    Ok(())
}
