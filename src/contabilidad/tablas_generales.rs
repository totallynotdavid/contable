use crate::vouchers::{column, deleted};
use csv::Writer;
use std::{error::Error, fs, io::Write, path::Path};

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
