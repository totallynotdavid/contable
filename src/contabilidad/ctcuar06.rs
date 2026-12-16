use crate::vouchers::{column, deleted};
use csv::StringRecord;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use yore::code_pages::CP1252;

const IMPORTED_TABLES: [&str; 2] = ["R2", "R6"];
const IMPORTED_FIELDS: [&str; 5] = ["TCOD", "TCLAVE", "TDESCRI", "TFECHA", "THORA"];

struct PlanillaRow {
    table: String,
    key: String,
    description: String,
    date: String,
    time: String,
}

type DbField = (char, usize, usize);

pub fn importar(
    planilla_path: &Path,
    general_tables_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_filename(planilla_path)?;
    let rows = read_planilla(&fs::read(planilla_path)?)?;
    if rows.is_empty() {
        return Err("PLANILLA.DBF contains no active R2 or R6 rows".into());
    }
    let general_tables = fs::read(general_tables_path)?;
    let output = replace_tables(&general_tables, &rows)?;
    out.write_all(&output)?;
    Ok(())
}

fn validate_filename(path: &Path) -> Result<(), Box<dyn Error>> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Planilla path must end in PLANILLA.DBF")?;
    if !name.eq_ignore_ascii_case("PLANILLA.DBF") {
        return Err("Planilla path must end in PLANILLA.DBF".into());
    }
    Ok(())
}

fn read_planilla(data: &[u8]) -> Result<Vec<PlanillaRow>, Box<dyn Error>> {
    if data.len() < 32 || data[0] != 0x03 {
        return Err("PLANILLA.DBF must use the dBASE III format".into());
    }
    if !matches!(data[29], 0x00 | 0x03 | 0x57) {
        return Err("PLANILLA.DBF must use the supported Windows-1252 code page".into());
    }

    let schema = crate::raw::fields(data)?;
    let header_len = u16::from_le_bytes([data[8], data[9]]) as usize;
    let record_len = u16::from_le_bytes([data[10], data[11]]) as usize;
    let count = u32::from_le_bytes(data[4..8].try_into()?) as usize;
    let end = count
        .checked_mul(record_len)
        .and_then(|length| header_len.checked_add(length))
        .ok_or("PLANILLA.DBF record count overflow")?;
    if end > data.len() {
        return Err("PLANILLA.DBF has truncated records".into());
    }

    let mut fields = HashMap::<String, DbField>::new();
    let mut offset = 1;
    for (name, kind, width, _) in schema {
        if fields
            .insert(name.clone(), (kind, offset, width as usize))
            .is_some()
        {
            return Err(format!("PLANILLA.DBF has duplicate field {name}").into());
        }
        offset += width as usize;
    }
    let selected_fields = IMPORTED_FIELDS
        .iter()
        .map(|name| {
            fields
                .get(*name)
                .copied()
                .map(|field| (*name, field))
                .ok_or_else(|| format!("PLANILLA.DBF is missing field {name}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (name, (kind, _, width)) in &selected_fields {
        let (expected_kind, expected_width) = match *name {
            "TCOD" => ('C', 2),
            "TCLAVE" => ('C', 8),
            "TDESCRI" => ('C', 60),
            "TFECHA" => ('D', 8),
            "THORA" => ('C', 10),
            _ => unreachable!(),
        };
        if *kind != expected_kind || *width != expected_width {
            return Err(format!(
                "PLANILLA.DBF field {name} must have type {expected_kind} and width {expected_width}"
            )
            .into());
        }
    }

    let mut rows = BTreeMap::<(String, String), PlanillaRow>::new();
    for (index, record) in data[header_len..end].chunks_exact(record_len).enumerate() {
        match record.first() {
            Some(b' ') => {}
            Some(b'*') => continue,
            _ => {
                return Err(format!(
                    "PLANILLA.DBF row {} has an invalid deletion flag",
                    index + 1
                )
                .into());
            }
        }
        let table = read_text(record, fields["TCOD"], index + 1)?;
        if !IMPORTED_TABLES.contains(&table.as_str()) {
            continue;
        }
        let key = read_text(record, fields["TCLAVE"], index + 1)?;
        let description = read_text(record, fields["TDESCRI"], index + 1)?;
        let date = read_date(record, fields["TFECHA"], index + 1)?;
        let time = read_text(record, fields["THORA"], index + 1)?;
        if key.is_empty() || description.is_empty() {
            return Err(format!(
                "PLANILLA.DBF row {} has an empty key or description",
                index + 1
            )
            .into());
        }
        let row = PlanillaRow {
            table: table.clone(),
            key: key.clone(),
            description,
            date,
            time,
        };
        if rows.insert((table.clone(), key.clone()), row).is_some() {
            return Err(format!("PLANILLA.DBF has duplicate {table}/{key}").into());
        }
    }
    Ok(rows.into_values().collect())
}

fn read_text(record: &[u8], field: DbField, row: usize) -> Result<String, Box<dyn Error>> {
    let (kind, offset, width) = field;
    if kind != 'C' {
        return Err("Planilla text fields must use character columns".into());
    }
    let bytes = record
        .get(offset..offset + width)
        .ok_or_else(|| format!("PLANILLA.DBF row {row} is truncated"))?;
    Ok(CP1252.decode(bytes.trim_ascii_end()).into_owned())
}

fn read_date(record: &[u8], field: DbField, row: usize) -> Result<String, Box<dyn Error>> {
    let (kind, offset, width) = field;
    if kind != 'D' || width != 8 {
        return Err("PLANILLA.DBF TFECHA must be an eight-byte date field".into());
    }
    let bytes = record
        .get(offset..offset + width)
        .ok_or_else(|| format!("PLANILLA.DBF row {row} is truncated"))?;
    if bytes.iter().all(|byte| *byte == b' ') {
        return Ok(String::new());
    }
    if !bytes.iter().all(u8::is_ascii_digit) {
        return Err(format!("PLANILLA.DBF row {row} has an invalid date").into());
    }
    Ok(std::str::from_utf8(bytes)?.to_owned())
}

fn replace_tables(data: &[u8], rows: &[PlanillaRow]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let table_column = column(&headers, "TCOD")?;
    let deleted_column = column(&headers, "_deleted")?;
    let mut target_columns = HashMap::new();
    for name in IMPORTED_FIELDS {
        target_columns.insert(name, column(&headers, name)?);
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(
                format!("general-table row {row_number} has the wrong number of fields").into(),
            );
        }
        let is_deleted = deleted(record.get(deleted_column).unwrap_or_default())
            .map_err(|error| format!("general-table row {row_number}: {error}"))?;
        if !is_deleted && IMPORTED_TABLES.contains(&record[table_column].trim()) {
            continue;
        }
        writer.write_record(&record)?;
    }

    for row in rows {
        let mut output = vec![String::new(); headers.len()];
        output[target_columns["TCOD"]] = row.table.clone();
        output[target_columns["TCLAVE"]] = row.key.clone();
        output[target_columns["TDESCRI"]] = row.description.clone();
        output[target_columns["TFECHA"]] = row.date.clone();
        output[target_columns["THORA"]] = row.time.clone();
        output[deleted_column] = "false".to_owned();
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn validate_headers(headers: &StringRecord) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    Ok(())
}
