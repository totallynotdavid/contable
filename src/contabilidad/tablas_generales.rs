use crate::vouchers::{column, deleted};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{OffsetDateTime, format_description::parse_borrowed};

pub(crate) fn audit_insertions(rows: &[(&str, &str)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(["table", "code", "TDATE", "THORA"])?;
    if !rows.is_empty() {
        let date_format = parse_borrowed::<3>("[day]/[month]/[year]")?;
        let time_format = parse_borrowed::<2>("[hour repr:12]:[minute]:")?;
        let date = OffsetDateTime::now_local()?.date().format(&date_format)?;
        for (table, code) in rows {
            let time = OffsetDateTime::now_local()?.time().format(&time_format)?;
            writer.write_record([*table, *code, &date, &time])?;
        }
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

#[derive(Default)]
pub(crate) struct CodeCatalog {
    tables: HashMap<String, HashMap<String, String>>,
}

impl CodeCatalog {
    pub(crate) fn contains(&self, table: &str, code: &str) -> bool {
        self.tables
            .get(table)
            .is_some_and(|entries| entries.contains_key(code))
    }

    pub(crate) fn has_table(&self, table: &str) -> bool {
        self.tables.contains_key(table)
    }

    pub(crate) fn description(&self, table: &str, code: &str) -> Option<&str> {
        self.tables
            .get(table)
            .and_then(|entries| entries.get(code))
            .map(String::as_str)
    }

    pub(crate) fn table_29_rate(&self, code: &str) -> Result<String, Box<dyn Error>> {
        let description = self
            .description("29", code)
            .ok_or_else(|| format!("unknown Table 29 tax rate {code}"))?;
        let rate: String = description.chars().skip(55).take(5).collect();
        let rate = rate.trim();
        if rate.is_empty() {
            return Err(format!(
                "Table 29 code {code} has no rate in TDESCRI characters 56–60; supply account_tax_rate"
            )
            .into());
        }
        crate::contabilidad::tipo_cambio::rate_units(rate).map_err(|_| {
            Box::<dyn Error>::from(format!(
                "Table 29 code {code} has an invalid rate in TDESCRI characters 56–60"
            ))
        })?;
        Ok(rate.to_owned())
    }
}

pub(crate) fn load_code_catalog(data: &[u8]) -> Result<CodeCatalog, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut tables = HashMap::<String, HashMap<String, String>>::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != 3 {
            return Err(format!("row {}: invalid general-table catalog row", index + 2).into());
        }
        let table = record[0].trim();
        if !matches!(table, "03" | "S1" | "28" | "29" | "86") {
            continue;
        }
        let code = record[1].trim_end();
        if code.is_empty() {
            continue;
        }
        if code.len() > 8 || code.chars().any(char::is_control) {
            return Err(format!("row {}: invalid Table {table} code", index + 2).into());
        }
        if tables
            .entry(table.to_owned())
            .or_default()
            .insert(code.to_owned(), record[2].trim_end().to_owned())
            .is_some()
        {
            return Err(format!("row {}: duplicate Table {table} code {code}", index + 2).into());
        }
    }
    Ok(CodeCatalog { tables })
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

pub fn listar(path: &Path, selected_table: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    listar_interno(path, selected_table, None, out)
}

pub(crate) fn listar_ordenado(
    path: &Path,
    selected_table: &str,
    sort_column: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    listar_interno(path, selected_table, Some(sort_column), out)
}

fn listar_interno(
    path: &Path,
    selected_table: &str,
    sort_column: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selected_table = normalize_table_filter(selected_table);
    let selected_table = selected_table.as_deref();
    let (headers, rows, columns) = read_general_table(path)?;
    let sort_column = sort_column.map(|name| column(&headers, name)).transpose()?;
    let mut selected_rows = Vec::new();
    for row in &rows {
        if row_is_deleted(row, columns.deleted)?
            || selected_table.is_some_and(|table| row[columns.table].trim() != table)
        {
            continue;
        }
        selected_rows.push(row);
    }
    if let Some(sort_column) = sort_column {
        selected_rows.sort_by(|left, right| {
            left[sort_column]
                .trim_end()
                .cmp(right[sort_column].trim_end())
        });
    }
    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in selected_rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(
    path: &Path,
    table: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (headers, rows, columns) = read_general_table(path)?;
    let table = table.trim();
    let code = code.trim_end();
    let index = find_active_row(&rows, columns, table, code)?;
    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    writer.write_record(&rows[index])?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn lookup_description(
    path: &Path,
    table: &str,
    code: &str,
) -> Result<Option<String>, Box<dyn Error>> {
    let (_, rows, columns) = read_general_table(path)?;
    let table = table.trim();
    let code = code.trim_end();
    let Some(index) = find_optional_active_row(&rows, columns, table, code)? else {
        return Ok(None);
    };
    Ok(Some(rows[index][columns.description].trim_end().to_owned()))
}

#[derive(Clone, Copy)]
enum TableMutation {
    Add,
    Modify,
    Delete,
}

fn validate_user_mutation(
    table: &str,
    code: &str,
    operation: TableMutation,
) -> Result<(), Box<dyn Error>> {
    let message = match (table, operation) {
        ("00", TableMutation::Add) => {
            Some("new Table 00 definitions must use the CTTABE01 setup workflow".to_owned())
        }
        ("03", TableMutation::Add) => {
            Some("Table 03 currency codes are predefined and cannot be added".to_owned())
        }
        ("03", TableMutation::Delete)
            if ["MN", "ME", "UZ"]
                .iter()
                .any(|reserved| code.eq_ignore_ascii_case(reserved)) =>
        {
            Some(format!(
                "predefined Table 03 currency {code} cannot be deleted"
            ))
        }
        ("08" | "09" | "15" | "16" | "17" | "18" | "19" | "27" | "90" | "91", _) => Some(format!(
            "Table {table} is fixed and cannot be maintained by users"
        )),
        ("59", _) => Some(
            "Table 59 is maintained by purchase parameters and cannot be edited directly".into(),
        ),
        ("93", _) => {
            Some("Table 93 is consultant-managed; use its supported parameter workflows".into())
        }
        _ => None,
    };
    match message {
        Some(message) => Err(message.into()),
        None => Ok(()),
    }
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let (headers, mut rows, columns) = read_general_table(path)?;
    let entry = stamp_audit_fields(&read_entry(entry_path, &headers)?, columns)?;
    let (table, code) = row_key(&entry, columns)?;
    validate_user_mutation(&table, &code, TableMutation::Add)?;
    if row_is_deleted(&entry, columns.deleted)? {
        return Err("new general-table entry cannot be deleted".into());
    }
    if find_optional_active_row(&rows, columns, &table, &code)?.is_some() {
        return Err(format!("Table {table} code {code} already exists").into());
    }
    rows.push(entry);
    write_general_table(&headers, &rows, out)
}

pub fn modificar(
    path: &Path,
    table: &str,
    code: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (headers, mut rows, columns) = read_general_table(path)?;
    let table = table.trim();
    let code = code.trim_end();
    validate_user_mutation(table, code, TableMutation::Modify)?;
    let index = find_active_row(&rows, columns, table, code)?;
    let replacement = stamp_audit_fields(&read_entry(entry_path, &headers)?, columns)?;
    let (replacement_table, replacement_code) = row_key(&replacement, columns)?;
    if replacement_table != table || replacement_code != code {
        return Err("replacement Table General row must keep its table and code".into());
    }
    if row_is_deleted(&replacement, columns.deleted)? {
        return Err("replacement Table General row cannot be deleted".into());
    }
    rows[index] = replacement;
    write_general_table(&headers, &rows, out)
}

pub fn eliminar(
    path: &Path,
    table: &str,
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_user_mutation(table.trim(), code.trim_end(), TableMutation::Delete)?;
    let (headers, mut rows, columns) = read_general_table(path)?;
    let index = find_active_row(&rows, columns, table.trim(), code.trim_end())?;
    rows.remove(index);
    write_general_table(&headers, &rows, out)
}

pub(crate) fn agregar_definicion_table00(
    data: &[u8],
    code: &str,
    description: &str,
    audit_date: &str,
    audit_time: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    validate_definition_code(code)?;
    let (headers, mut rows, columns) = parse_general_table(data)?;
    if find_optional_active_row(&rows, columns, "00", code)?.is_some() {
        return Ok(data.to_vec());
    }
    if description == "-" {
        return Err("Table 00 name is required when the code is not already defined".into());
    }
    validate_definition_description(description)?;

    let mut entry = StringRecord::new();
    for (index, _) in headers.iter().enumerate() {
        let value = if index == columns.table {
            "00"
        } else if index == columns.code {
            code
        } else if index == columns.description {
            description
        } else if Some(index) == columns.deleted {
            "false"
        } else {
            ""
        };
        entry.push_field(value);
    }
    rows.push(stamp_audit_fields_at(
        &entry, columns, audit_date, audit_time,
    )?);

    let mut output = Vec::new();
    write_general_table(&headers, &rows, &mut output)?;
    Ok(output)
}

pub(crate) fn eliminar_definicion_table00(
    data: &[u8],
    code: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    validate_definition_code(code)?;
    let (headers, mut rows, columns) = parse_general_table(data)?;
    let Some(index) = find_optional_active_row(&rows, columns, "00", code)? else {
        return Ok(data.to_vec());
    };
    rows.remove(index);

    let mut output = Vec::new();
    write_general_table(&headers, &rows, &mut output)?;
    Ok(output)
}

fn validate_definition_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty()
        || code.trim() != code
        || code.chars().count() > 8
        || code.chars().any(char::is_control)
    {
        return Err("table code must be 1 to 8 unpadded characters".into());
    }
    Ok(())
}

fn validate_definition_description(description: &str) -> Result<(), Box<dyn Error>> {
    if description.trim().is_empty()
        || description.chars().count() > 60
        || description.chars().any(char::is_control)
    {
        return Err("table description must be 1 to 60 characters without controls".into());
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct GeneralTableColumns {
    table: usize,
    code: usize,
    description: usize,
    deleted: Option<usize>,
    audit_date: Option<usize>,
    audit_time: Option<usize>,
}

fn stamp_audit_fields(
    row: &csv::StringRecord,
    columns: GeneralTableColumns,
) -> Result<csv::StringRecord, Box<dyn Error>> {
    let now = OffsetDateTime::now_local()?;
    let date = now.date().to_string();
    let time = now.time();
    let time = format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    );
    stamp_audit_fields_at(row, columns, &date, &time)
}

fn stamp_audit_fields_at(
    row: &StringRecord,
    columns: GeneralTableColumns,
    date: &str,
    time: &str,
) -> Result<StringRecord, Box<dyn Error>> {
    let (Some(date_column), Some(time_column)) = (columns.audit_date, columns.audit_time) else {
        return Err("general-table CSV must include both TDATE and THORA columns".into());
    };
    let mut updated = csv::StringRecord::new();
    for (index, value) in row.iter().enumerate() {
        let value = if index == date_column {
            date
        } else if index == time_column {
            time
        } else {
            value
        };
        updated.push_field(value);
    }
    Ok(updated)
}

fn normalize_table_filter(table: &str) -> Option<String> {
    let table = table.trim();
    (!table.is_empty() && table != "-").then(|| table.to_owned())
}

fn read_general_table(
    path: &Path,
) -> Result<
    (
        csv::StringRecord,
        Vec<csv::StringRecord>,
        GeneralTableColumns,
    ),
    Box<dyn Error>,
> {
    parse_general_table(&fs::read(path)?)
}

fn parse_general_table(
    data: &[u8],
) -> Result<
    (
        csv::StringRecord,
        Vec<csv::StringRecord>,
        GeneralTableColumns,
    ),
    Box<dyn Error>,
> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let columns = GeneralTableColumns {
        table: column(&headers, "TCOD")?,
        code: column(&headers, "TCLAVE")?,
        description: column(&headers, "TDESCRI")?,
        deleted: headers.iter().position(|header| header == "_deleted"),
        audit_date: headers.iter().position(|header| header == "TDATE"),
        audit_time: headers.iter().position(|header| header == "THORA"),
    };
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!(
                "row {}: general-table row has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if !row_is_deleted(row, columns.deleted)? {
            row_key(row, columns).map_err(|error| format!("row {}: {error}", index + 2))?;
        }
    }
    Ok((headers, rows, columns))
}

fn row_key(
    row: &csv::StringRecord,
    columns: GeneralTableColumns,
) -> Result<(String, String), Box<dyn Error>> {
    let table = row[columns.table].trim();
    let code = row[columns.code].trim_end();
    if table.is_empty() || code.is_empty() {
        return Err("Table General row requires TCOD and TCLAVE".into());
    }
    Ok((table.to_owned(), code.to_owned()))
}

fn row_is_deleted(
    row: &csv::StringRecord,
    deleted_column: Option<usize>,
) -> Result<bool, Box<dyn Error>> {
    deleted_column.map_or(Ok(false), |index| deleted(&row[index]))
}

fn find_optional_active_row(
    rows: &[csv::StringRecord],
    columns: GeneralTableColumns,
    table: &str,
    code: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut found = None;
    for (index, row) in rows.iter().enumerate() {
        if row_is_deleted(row, columns.deleted)? {
            continue;
        }
        let (row_table, row_code) = row_key(row, columns)?;
        if row_table == table && row_code == code {
            if found.is_some() {
                return Err(format!("multiple active rows match Table {table} code {code}").into());
            }
            found = Some(index);
        }
    }
    Ok(found)
}

fn find_active_row(
    rows: &[csv::StringRecord],
    columns: GeneralTableColumns,
    table: &str,
    code: &str,
) -> Result<usize, Box<dyn Error>> {
    find_optional_active_row(rows, columns, table, code)?
        .ok_or_else(|| format!("Table {table} code {code} not found").into())
}

fn read_entry(
    path: &Path,
    expected_headers: &csv::StringRecord,
) -> Result<csv::StringRecord, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected_headers.iter()) {
        return Err("entry columns must match the CTG export header and order".into());
    }
    let mut records = reader.records();
    let entry = records
        .next()
        .ok_or("entry CSV must contain exactly one row")??;
    if let Some(extra) = records.next() {
        extra?;
        return Err("entry CSV must contain exactly one row".into());
    }
    if entry.len() != expected_headers.len() {
        return Err("entry row has the wrong number of columns".into());
    }
    Ok(entry)
}

fn write_general_table(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
