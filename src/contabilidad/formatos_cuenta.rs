use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 3] = ["table", "code", "name"];
const OUTPUT_HEADERS: [&str; 4] = ["table", "code", "name", "alternate_code"];
const TABLES: [&str; 9] = ["10", "11", "12", "13", "20", "21", "23", "71", "72"];

#[derive(Clone)]
struct Format {
    name: String,
    alternate_code: String,
}

type Formats = BTreeMap<(String, String), Format>;

fn load(data: &[u8]) -> Result<Formats, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().take(HEADERS.len()).ne(HEADERS)
        || !matches!(headers.len(), 3 | 4)
        || (headers.len() == 4 && headers.get(3) != Some("alternate_code"))
    {
        return Err("account format columns must be table,code,name[,alternate_code]".into());
    }
    let mut formats = Formats::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len()
            || !TABLES.iter().any(|table| *table == &row[0])
            || row[1].is_empty()
        {
            return Err(format!("row {row_number}: invalid account format").into());
        }
        let key = (row[0].to_owned(), row[1].to_owned());
        let format = Format {
            name: row[2].to_owned(),
            alternate_code: row.get(3).unwrap_or_default().trim().to_owned(),
        };
        if formats.insert(key.clone(), format).is_some() {
            return Err(format!("duplicate account format {}/{}", key.0, key.1).into());
        }
    }
    Ok(formats)
}

pub(crate) fn keys(data: &[u8]) -> Result<HashSet<(String, String)>, Box<dyn Error>> {
    Ok(load(data)?.into_keys().collect())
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
    let mut formats = Formats::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let table_code = row.get(table).unwrap_or_default();
        if deleted(&row[is_deleted])? || !TABLES.contains(&table_code) {
            continue;
        }
        let row_number = index + 2;
        let key = (table_code.to_owned(), row[code].trim_end().to_owned());
        let (name, alternate_code) = if table_code == "10" {
            let chars = row[description].chars().collect::<Vec<_>>();
            let name = chars
                .iter()
                .take(35)
                .copied()
                .collect::<String>()
                .trim_end()
                .to_owned();
            let separated = chars.iter().skip(35).take(21).all(|c| c.is_whitespace());
            let alternate_code = if separated {
                chars
                    .iter()
                    .skip(56)
                    .take(4)
                    .copied()
                    .collect::<String>()
                    .trim()
                    .to_owned()
            } else {
                String::new()
            };
            (name, alternate_code)
        } else {
            (row[description].trim_end().to_owned(), String::new())
        };
        if key.1.is_empty() {
            return Err(format!("row {row_number}: invalid account format").into());
        }
        if formats
            .insert(
                key.clone(),
                Format {
                    name,
                    alternate_code,
                },
            )
            .is_some()
        {
            return Err(format!(
                "row {row_number}: duplicate account format {}/{}",
                key.0, key.1
            )
            .into());
        }
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_HEADERS)?;
    for ((table, code), format) in formats {
        writer.write_record([table, code, format.name, format.alternate_code])?;
    }
    writer.flush()?;
    Ok(())
}
