use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const NATIVE_HEADERS: [&str; 4] = ["table_code", "description", "key_length", "table_type"];

struct TableHeader {
    table_code: String,
    description: String,
    key_length: u32,
    table_type: String,
    legacy: Vec<String>,
}

struct Catalog {
    legacy_headers: Vec<String>,
    rows: Vec<TableHeader>,
}

fn validate_headers(headers: &StringRecord) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CSV has empty or duplicate columns".into());
    }
    Ok(())
}

fn column(headers: &StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("expected column {name}").into())
}

fn parse_deleted(value: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid _deleted value".into()),
    }
}

fn parse_key_length(value: &str) -> Result<u32, Box<dyn Error>> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("key length must be a non-negative integer".into());
    }
    value
        .parse()
        .map_err(|_| "key length is out of range".into())
}

fn validate_table_type(value: &str) -> Result<(), Box<dyn Error>> {
    if matches!(value, "U" | "P") {
        Ok(())
    } else {
        Err(format!("table type must be U or P, found {value:?}").into())
    }
}

fn validate_table_code(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        return Err("table code must not be empty, padded, or contain control characters".into());
    }
    Ok(())
}

fn parse_legacy(data: &[u8]) -> Result<Catalog, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;

    let deleted_column = column(&headers, "_deleted")?;
    let table_code_column = column(&headers, "TCLAVE")?;
    let key_length_column = column(&headers, "TLONGUI")?;
    let table_type_column = column(&headers, "TTIPO")?;
    let description_column = column(&headers, "TDESDET")?;
    let mapped = [
        deleted_column,
        table_code_column,
        key_length_column,
        table_type_column,
        description_column,
    ];
    let legacy_columns: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .collect();
    let legacy_headers = legacy_columns
        .iter()
        .map(|(_, header)| format!("legacy_{header}"))
        .collect();

    let mut rows = Vec::new();
    let mut table_codes = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        if parse_deleted(&row[deleted_column])
            .map_err(|error| format!("row {row_number}: {error}"))?
        {
            continue;
        }

        let table_code = row[table_code_column].trim().to_owned();
        validate_table_code(&table_code).map_err(|error| format!("row {row_number}: {error}"))?;
        let key_length = parse_key_length(row[key_length_column].trim())
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let table_type = row[table_type_column].trim().to_owned();
        validate_table_type(&table_type).map_err(|error| format!("row {row_number}: {error}"))?;
        if !table_codes.insert(table_code.clone()) {
            return Err(format!("row {row_number}: duplicate table code {table_code}").into());
        }

        rows.push(TableHeader {
            table_code,
            description: row[description_column].trim_end().to_owned(),
            key_length,
            table_type,
            legacy: legacy_columns
                .iter()
                .map(|(column, _)| row[*column].to_owned())
                .collect(),
        });
    }

    Ok(Catalog {
        legacy_headers,
        rows,
    })
}

fn parse_native(data: &[u8]) -> Result<Catalog, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    if headers.len() < NATIVE_HEADERS.len()
        || headers.iter().take(NATIVE_HEADERS.len()).ne(NATIVE_HEADERS)
    {
        return Err(format!(
            "general-table columns must begin with {}",
            NATIVE_HEADERS.join(",")
        )
        .into());
    }
    let legacy_headers: Vec<_> = headers
        .iter()
        .skip(NATIVE_HEADERS.len())
        .map(str::to_owned)
        .collect();
    if legacy_headers
        .iter()
        .any(|header| !header.starts_with("legacy_"))
    {
        return Err("extra general-table columns must use the legacy_ prefix".into());
    }

    let mut rows = Vec::new();
    let mut table_codes = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }

        let table_code = row[0].to_owned();
        validate_table_code(&table_code).map_err(|error| format!("row {row_number}: {error}"))?;
        let key_length = parse_key_length(row[2].trim())
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let table_type = row[3].to_owned();
        validate_table_type(&table_type).map_err(|error| format!("row {row_number}: {error}"))?;
        if !table_codes.insert(table_code.clone()) {
            return Err(format!("row {row_number}: duplicate table code {table_code}").into());
        }

        rows.push(TableHeader {
            table_code,
            description: row[1].to_owned(),
            key_length,
            table_type,
            legacy: row
                .iter()
                .skip(NATIVE_HEADERS.len())
                .map(str::to_owned)
                .collect(),
        });
    }

    Ok(Catalog {
        legacy_headers,
        rows,
    })
}

fn read_native(path: &Path) -> Result<Catalog, Box<dyn Error>> {
    parse_native(&fs::read(path)?)
}

fn write_catalog(catalog: &Catalog, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    let headers = NATIVE_HEADERS
        .iter()
        .copied()
        .chain(catalog.legacy_headers.iter().map(String::as_str));
    writer.write_record(headers)?;
    for row in &catalog.rows {
        let values = [
            row.table_code.clone(),
            row.description.clone(),
            row.key_length.to_string(),
            row.table_type.clone(),
        ];
        writer.write_record(
            values
                .iter()
                .map(String::as_str)
                .chain(row.legacy.iter().map(String::as_str)),
        )?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let catalog = parse_legacy(&fs::read(path)?)?;
    write_catalog(&catalog, out)
}

pub fn consultar(path: &Path, table_code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let catalog = read_native(path)?;
    let row = catalog
        .rows
        .into_iter()
        .find(|row| row.table_code == table_code)
        .ok_or_else(|| format!("unknown general-table code {table_code}"))?;
    write_catalog(
        &Catalog {
            legacy_headers: catalog.legacy_headers,
            rows: vec![row],
        },
        out,
    )
}

pub(crate) fn key_length(path: &Path, table_code: &str) -> Result<usize, Box<dyn Error>> {
    let catalog = read_native(path)?;
    let row = catalog
        .rows
        .iter()
        .find(|row| row.table_code == table_code)
        .ok_or_else(|| format!("unknown general-table code {table_code}"))?;
    usize::try_from(row.key_length).map_err(|_| "key length is out of range".into())
}

pub fn modificar_descripcion(
    path: &Path,
    table_code: &str,
    description: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut catalog = read_native(path)?;
    let row = catalog
        .rows
        .iter_mut()
        .find(|row| row.table_code == table_code)
        .ok_or_else(|| format!("unknown general-table code {table_code}"))?;
    row.description = description.to_owned();
    write_catalog(&catalog, out)
}

pub(crate) fn agregar_tabla(
    data: &[u8],
    table_code: &str,
    key_length: &str,
    table_type: &str,
    detailed_description: &str,
    audit_date: &str,
    audit_time: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut catalog = parse_native(data)?;
    validate_table_code(table_code)?;
    if table_code.chars().count() > 8 {
        return Err("table code must be at most 8 characters".into());
    }
    if catalog.rows.iter().any(|row| row.table_code == table_code) {
        return Err(format!("general-table code {table_code} already exists").into());
    }
    let key_length = parse_key_length(key_length)?;
    if key_length > 8 {
        return Err("key length must be between 0 and 8".into());
    }
    validate_table_type(table_type)?;

    let mut legacy = vec![String::new(); catalog.legacy_headers.len()];
    for (column, value) in [
        ("legacy_TCOD", "00"),
        ("legacy_TDATE", audit_date),
        ("legacy_THORA", audit_time),
    ] {
        let index = catalog
            .legacy_headers
            .iter()
            .position(|header| header == column)
            .ok_or_else(|| format!("headers CSV must include {column}"))?;
        legacy[index] = value.to_owned();
    }
    catalog.rows.push(TableHeader {
        table_code: table_code.to_owned(),
        description: detailed_description.to_owned(),
        key_length,
        table_type: table_type.to_owned(),
        legacy,
    });

    let mut output = Vec::new();
    write_catalog(&catalog, &mut output)?;
    Ok(output)
}

pub(crate) fn eliminar_tabla(data: &[u8], table_code: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut catalog = parse_native(data)?;
    let Some(index) = catalog
        .rows
        .iter()
        .position(|row| row.table_code == table_code)
    else {
        return Err(format!("unknown general-table code {table_code}").into());
    };
    catalog.rows.remove(index);

    let mut output = Vec::new();
    write_catalog(&catalog, &mut output)?;
    Ok(output)
}
