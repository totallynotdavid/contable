use crate::vouchers::{column, deleted};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const TABLE_CODE: &str = "93";

struct GeneralTable {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    deleted: usize,
    table_code: usize,
    key: usize,
    value: usize,
}

fn read(path: &Path) -> Result<GeneralTable, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = ReaderBuilder::new()
        .flexible(true)
        .from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let deleted_column = column(&headers, "_deleted")?;
    let table_code_column = column(&headers, "TCOD")?;
    let key_column = column(&headers, "TCLAVE")?;
    let value_column = column(&headers, "TDESCRI")?;
    let mut rows = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!(
                "row {}: general-table row has the wrong number of columns",
                index + 2
            )
            .into());
        }
        deleted(&row[deleted_column]).map_err(|error| format!("row {}: {error}", index + 2))?;
        rows.push(row);
    }
    Ok(GeneralTable {
        headers,
        rows,
        deleted: deleted_column,
        table_code: table_code_column,
        key: key_column,
        value: value_column,
    })
}

fn active_setting<'a>(
    table: &'a GeneralTable,
    key: &str,
) -> Result<Option<&'a StringRecord>, Box<dyn Error>> {
    let mut matches = table.rows.iter().filter(|row| {
        row[table.table_code].trim() == TABLE_CODE
            && row[table.key].trim_end() == key
            && row.get(table.deleted).is_some_and(|value| value == "false")
    });
    let setting = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate active Table 93 setting {key}").into());
    }
    Ok(setting)
}

pub fn habilitado(path: &Path, key: &str) -> Result<bool, Box<dyn Error>> {
    let table = read(path)?;
    Ok(active_setting(&table, key)?.is_some_and(|row| row[table.value].trim() == "S"))
}

pub fn exigir_valor(path: &Path, key: &str, expected: &str) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let setting = active_setting(&table, key)?
        .ok_or_else(|| format!("active Table 93 setting {key} is required"))?;
    let value = setting[table.value].trim();
    if value != expected {
        return Err(format!("Table 93 setting {key} must be {expected}, found {value}").into());
    }
    Ok(())
}

pub fn moneda_presupuesto(path: &Path) -> Result<String, Box<dyn Error>> {
    let table = read(path)?;
    let setting =
        active_setting(&table, "MONPRE")?.ok_or("active Table 93 setting MONPRE is required")?;
    let value = setting[table.value].trim();
    let currency = value
        .get(..2)
        .ok_or("Table 93 setting MONPRE must start with MN or US")?;
    if !matches!(currency, "MN" | "US") {
        return Err("Table 93 setting MONPRE must start with MN or US".into());
    }
    Ok(currency.to_owned())
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = Writer::from_writer(out);
    writer.write_record(["key", "value"])?;
    for row in &table.rows {
        if row[table.table_code].trim() != TABLE_CODE || deleted(&row[table.deleted])? {
            continue;
        }
        writer.write_record([row[table.key].trim_end(), row[table.value].trim_end()])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn configurar(
    path: &Path,
    key: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if key.is_empty() || key.trim() != key || key.chars().any(char::is_control) || key.len() > 8 {
        return Err("Table 93 key must fit its 8-byte field without padding".into());
    }
    if matches!(key, "MONPRE" | "PUMONPRE") {
        if !matches!(value, "MN" | "US") {
            return Err("MONPRE or PUMONPRE value must be MN or US".into());
        }
    } else if !matches!(value, "S" | "N") {
        return Err("setting value must be S or N".into());
    }

    let mut table = read(path)?;
    let matches: Vec<_> = table
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            row[table.table_code].trim() == TABLE_CODE
                && row[table.key].trim_end() == key
                && row.get(table.deleted).is_some_and(|value| value == "false")
        })
        .map(|(index, _)| index)
        .collect();
    if matches.len() > 1 {
        return Err(format!("duplicate active Table 93 setting {key}").into());
    }
    if let Some(index) = matches.first() {
        let mut row: Vec<_> = table.rows[*index].iter().map(str::to_owned).collect();
        row[table.value] = value.into();
        table.rows[*index] = StringRecord::from(row);
    } else {
        let mut row = vec![String::new(); table.headers.len()];
        row[table.deleted] = "false".into();
        row[table.table_code] = TABLE_CODE.into();
        row[table.key] = key.into();
        row[table.value] = value.into();
        table.rows.push(StringRecord::from(row));
    }

    write(&table, out)
}

fn write(table: &GeneralTable, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(&table.headers)?;
    for row in &table.rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
