use crate::vouchers::{column, deleted};
use csv::StringRecord;
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

pub struct Slice {
    pub name: &'static str,
    pub start: usize,
    pub length: usize,
}

pub struct Projection {
    pub table_code: &'static str,
    pub key_prefix: &'static str,
    pub exclude_key_prefix: Option<&'static str>,
    pub fields: &'static [Slice],
}

pub struct FixedValue {
    pub section: &'static str,
    pub name: &'static str,
    pub table_code: &'static str,
    pub key: &'static str,
    pub start: usize,
    pub length: usize,
    pub boolean: bool,
}

pub fn listar(path: &Path, projection: &Projection, out: impl Write) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(bytes.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CTTABL CSV has empty or duplicate columns".into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    let table_column = column(&headers, "TCOD")?;
    let key_column = column(&headers, "TCLAVE")?;
    let description_column = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut writer = csv::Writer::from_writer(out);
    let mut output_headers = StringRecord::new();
    output_headers.push_field("TCLAVE");
    for field in projection.fields {
        output_headers.push_field(field.name);
    }
    writer.write_record(&output_headers)?;
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("CTTABL row {} has the wrong number of columns", index + 2).into());
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        if row[table_column].trim() != projection.table_code
            || !row[key_column].starts_with(projection.key_prefix)
            || projection
                .exclude_key_prefix
                .is_some_and(|prefix| row[key_column].starts_with(prefix))
        {
            continue;
        }
        let mut output_row = StringRecord::new();
        output_row.push_field(&row[key_column]);
        for field in projection.fields {
            output_row.push_field(&slice(&row[description_column], field.start, field.length));
        }
        writer.write_record(&output_row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar_fijos(
    path: &Path,
    fields: &[FixedValue],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(bytes.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CTTABL CSV has empty or duplicate columns".into());
    }
    let table_column = column(&headers, "TCOD")?;
    let key_column = column(&headers, "TCLAVE")?;
    let description_column = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["SECCION", "CAMPO", "TCOD", "TCLAVE", "TIPO", "VALOR"])?;
    for field in fields {
        let mut value = String::new();
        for (index, row) in rows.iter().enumerate() {
            if row.len() != headers.len() {
                return Err(
                    format!("CTTABL row {} has the wrong number of columns", index + 2).into(),
                );
            }
            if let Some(column) = deleted_column
                && deleted(&row[column])?
            {
                continue;
            }
            if row[table_column].trim() == field.table_code
                && row[key_column].trim_end() == field.key
            {
                value = slice(&row[description_column], field.start, field.length)
                    .trim()
                    .to_owned();
                break;
            }
        }
        if field.boolean {
            value = (value == "S").to_string();
        }
        writer.write_record([
            field.section,
            field.name,
            field.table_code,
            field.key,
            if field.boolean { "boolean" } else { "text" },
            &value,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn slice(value: &str, start: usize, length: usize) -> String {
    value.chars().skip(start).take(length).collect()
}
