use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 9] = [
    "control",
    "row",
    "column",
    "value_type",
    "display_format",
    "width",
    "field_state",
    "field_kind",
    "label",
];

#[derive(Clone)]
struct FormatField {
    control: String,
    row: String,
    column: String,
    value_type: String,
    display_format: String,
    width: String,
    field_state: String,
    field_kind: String,
    label: String,
}

struct Format {
    fields: Vec<FormatField>,
}

fn validate_headers(headers: &StringRecord) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("format CSV has empty or duplicate columns".into());
    }
    Ok(())
}

fn column(headers: &StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("expected format column {name}").into())
}

fn validate_control(control: &str) -> Result<(), Box<dyn Error>> {
    if control.is_empty()
        || control.len() > 20
        || control.trim() != control
        || control.chars().any(char::is_control)
    {
        return Err("control must contain one to twenty unpadded characters".into());
    }
    Ok(())
}

fn validate_code(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if !value.is_empty()
        && (value.len() != 1 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err(format!("{label} must be empty or one ASCII letter or digit").into());
    }
    Ok(())
}

fn validate_position(
    value: &str,
    label: &str,
    optional: bool,
    fixed_width: bool,
) -> Result<(), Box<dyn Error>> {
    if optional && value.is_empty() {
        return Ok(());
    }
    if value.is_empty()
        || value.len() > 3
        || (fixed_width && value.len() != 3)
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        let rule = if fixed_width {
            "must contain three digits from 000 to 999"
        } else {
            "must be blank or contain one to three digits"
        };
        return Err(format!("{label} {rule}").into());
    }
    Ok(())
}

fn optional_value(value: &str) -> &str {
    if value == "-" { "" } else { value }
}

fn validate_field(field: &FormatField) -> Result<(), Box<dyn Error>> {
    validate_control(&field.control)?;
    validate_position(&field.row, "row", false, true)?;
    validate_position(&field.column, "column", false, true)?;
    validate_position(&field.width, "width", true, false)?;
    validate_code(&field.value_type, "value_type")?;
    validate_code(&field.field_state, "field_state")?;
    validate_code(&field.field_kind, "field_kind")?;
    if field.display_format.chars().count() > 20 {
        return Err("display_format must contain at most twenty characters".into());
    }
    if field.label.chars().count() > 140 {
        return Err("label must contain at most one hundred forty characters".into());
    }
    Ok(())
}

fn parse_legacy(data: &[u8]) -> Result<Format, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let deleted_column = column(&headers, "_deleted")?;
    let source_columns = [
        column(&headers, "FCAMPO")?,
        column(&headers, "FFILA")?,
        column(&headers, "FCOLUMNA")?,
        column(&headers, "FTIPFORM")?,
        column(&headers, "FFORMATO")?,
        column(&headers, "FLONCAM")?,
        column(&headers, "FESTCAM")?,
        column(&headers, "FTIPCAM")?,
        column(&headers, "FTEXTO")?,
    ];
    let mut fields = Vec::new();
    let mut controls = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let record = result?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                headers.len(),
                record.len()
            )
            .into());
        }
        if deleted(&record[deleted_column]).map_err(|error| format!("row {row_number}: {error}"))? {
            continue;
        }
        let field = FormatField {
            control: record[source_columns[0]].trim_end().to_owned(),
            row: record[source_columns[1]].trim().to_owned(),
            column: record[source_columns[2]].trim().to_owned(),
            value_type: record[source_columns[3]].trim().to_owned(),
            display_format: record[source_columns[4]].trim_end().to_owned(),
            width: record[source_columns[5]].trim().to_owned(),
            field_state: record[source_columns[6]].trim().to_owned(),
            field_kind: record[source_columns[7]].trim().to_owned(),
            label: record[source_columns[8]].trim_end().to_owned(),
        };
        validate_field(&field).map_err(|error| format!("row {row_number}: {error}"))?;
        if !controls.insert(field.control.clone()) {
            return Err(format!("row {row_number}: duplicate control {}", field.control).into());
        }
        fields.push(field);
    }
    Ok(Format { fields })
}

fn parse_native(data: &[u8]) -> Result<Format, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(true).from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    if headers.iter().ne(HEADERS) {
        return Err(format!("format columns must be {}", HEADERS.join(",")).into());
    }
    let mut fields = Vec::new();
    let mut controls = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let record = result?;
        let row_number = index + 2;
        if record.len() != HEADERS.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                HEADERS.len(),
                record.len()
            )
            .into());
        }
        let field = FormatField {
            control: record[0].to_owned(),
            row: record[1].to_owned(),
            column: record[2].to_owned(),
            value_type: record[3].to_owned(),
            display_format: record[4].to_owned(),
            width: record[5].to_owned(),
            field_state: record[6].to_owned(),
            field_kind: record[7].to_owned(),
            label: record[8].to_owned(),
        };
        validate_field(&field).map_err(|error| format!("row {row_number}: {error}"))?;
        if !controls.insert(field.control.clone()) {
            return Err(format!("row {row_number}: duplicate control {}", field.control).into());
        }
        fields.push(field);
    }
    Ok(Format { fields })
}

fn read_native(path: &Path) -> Result<Format, Box<dyn Error>> {
    parse_native(&fs::read(path)?)
}

fn write_format(format: &Format, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for field in &format.fields {
        writer.write_record([
            field.control.as_str(),
            field.row.as_str(),
            field.column.as_str(),
            field.value_type.as_str(),
            field.display_format.as_str(),
            field.width.as_str(),
            field.field_state.as_str(),
            field.field_kind.as_str(),
            field.label.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_format(&parse_legacy(&fs::read(path)?)?, out)
}

pub fn listar(path: &Path, query: Option<&str>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut format = read_native(path)?;
    if let Some(query) = query {
        let query = query.to_lowercase();
        format.fields.retain(|field| {
            field.control.to_lowercase().contains(&query)
                || field.label.to_lowercase().contains(&query)
        });
    }
    write_format(&format, out)
}

pub fn consultar(path: &Path, control: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut format = read_native(path)?;
    format.fields.retain(|field| field.control == control);
    if format.fields.is_empty() {
        return Err(format!("unknown cheque format control {control}").into());
    }
    write_format(&format, out)
}

pub fn agregar(
    path: &Path,
    control: &str,
    row: &str,
    column: &str,
    value_type: &str,
    display_format: &str,
    width: &str,
    field_state: &str,
    field_kind: &str,
    label: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut format = read_native(path)?;
    let field = FormatField {
        control: control.to_owned(),
        row: row.to_owned(),
        column: column.to_owned(),
        value_type: optional_value(value_type).to_owned(),
        display_format: optional_value(display_format).to_owned(),
        width: optional_value(width).to_owned(),
        field_state: optional_value(field_state).to_owned(),
        field_kind: optional_value(field_kind).to_owned(),
        label: optional_value(label).to_owned(),
    };
    validate_field(&field)?;
    if format
        .fields
        .iter()
        .any(|existing| existing.control == control)
    {
        return Err(format!("duplicate cheque format control {control}").into());
    }
    format.fields.push(field);
    write_format(&format, out)
}

pub fn modificar(
    path: &Path,
    control: &str,
    field_name: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut format = read_native(path)?;
    let field = format
        .fields
        .iter_mut()
        .find(|field| field.control == control)
        .ok_or_else(|| format!("unknown cheque format control {control}"))?;
    let value = if value == "-" { "" } else { value };
    match field_name {
        "row" => field.row = value.to_owned(),
        "column" => field.column = value.to_owned(),
        "value_type" => field.value_type = value.to_owned(),
        "display_format" => field.display_format = value.to_owned(),
        "width" => field.width = value.to_owned(),
        "field_state" => field.field_state = value.to_owned(),
        "field_kind" => field.field_kind = value.to_owned(),
        "label" => field.label = value.to_owned(),
        _ => return Err(format!("unknown mutable cheque format field {field_name}").into()),
    }
    validate_field(field).map_err(|error| format!("control {control}: {error}"))?;
    write_format(&format, out)
}

pub fn eliminar(path: &Path, control: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut format = read_native(path)?;
    let original_len = format.fields.len();
    format.fields.retain(|field| field.control != control);
    if format.fields.len() == original_len {
        return Err(format!("unknown cheque format control {control}").into());
    }
    write_format(&format, out)
}
