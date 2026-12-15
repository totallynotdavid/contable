use super::plan_de_cuentas;
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const REFERENCE_HEADERS: [&str; 4] = [
    "source_table",
    "record_key",
    "account_field",
    "account_code",
];
const REPORT_HEADERS: [&str; 6] = [
    "record_type",
    "parity",
    "source_table",
    "record_key",
    "account_field",
    "account_code",
];

struct Reference {
    source_table: String,
    record_key: String,
    account_field: String,
    account_code: String,
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(REFERENCE_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn extraer_csv(
    source_path: &Path,
    source_table: &str,
    key_columns: &[String],
    account_fields: &[String],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_table = source_table.trim();
    if source_table.is_empty() {
        return Err("CTUTIL60 source table is required".into());
    }
    if key_columns.is_empty() || key_columns.iter().any(String::is_empty) {
        return Err("at least one CTUTIL60 key column or - is required".into());
    }
    let one_row_settings = key_columns.len() == 1 && key_columns[0] == "-";
    if key_columns.iter().any(|column| column == "-") && !one_row_settings {
        return Err("key column - cannot be combined with other key columns".into());
    }
    let mut seen_key_columns = HashSet::new();
    if key_columns
        .iter()
        .any(|column| !seen_key_columns.insert(column.as_str()))
    {
        return Err("duplicate CTUTIL60 key column".into());
    }
    if account_fields.is_empty() || account_fields.iter().any(String::is_empty) {
        return Err("at least one CTUTIL60 account field is required".into());
    }
    let mut seen_fields = HashSet::new();
    if account_fields
        .iter()
        .any(|field| !seen_fields.insert(field.as_str()))
    {
        return Err("duplicate CTUTIL60 account field".into());
    }

    let (headers, rows) = read_table_csv(source_path)?;
    let field_indexes = account_fields
        .iter()
        .map(|field| unique_column_index(&headers, field))
        .collect::<Result<Vec<_>, _>>()?;
    let key_indexes = if one_row_settings {
        None
    } else {
        Some(
            key_columns
                .iter()
                .map(|column| {
                    unique_column_index(&headers, column).map(|index| (column.as_str(), index))
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
    };
    if key_indexes.is_none() && rows.len() != 1 {
        return Err("key column - requires a one-row settings CSV".into());
    }

    if let Some(indexes) = &key_indexes {
        let mut seen_keys = HashSet::new();
        for (row_number, row) in rows.iter().enumerate() {
            let key = indexes
                .iter()
                .map(|(field, index)| (field, row[*index].trim()))
                .collect::<Vec<_>>();
            if key.iter().any(|(_, value)| value.is_empty()) {
                return Err(format!("source CSV row {} has an empty key", row_number + 2).into());
            }
            if !seen_keys.insert(serde_json::to_string(&key)?) {
                return Err(
                    format!("source CSV row {} has a duplicate key", row_number + 2).into(),
                );
            }
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REFERENCE_HEADERS)?;
    for row in &rows {
        let record_key = match &key_indexes {
            Some(indexes) => serde_json::to_string(
                &indexes
                    .iter()
                    .map(|(field, index)| (field, row[*index].trim()))
                    .collect::<Vec<_>>(),
            )?,
            None => "settings".to_owned(),
        };
        for (field, index) in account_fields.iter().zip(&field_indexes) {
            let account_code = row[*index].trim();
            if !account_code.is_empty() {
                writer.write_record([source_table, record_key.as_str(), field, account_code])?;
            }
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn verificar(
    references_paths: &[&Path],
    accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if references_paths.is_empty() {
        return Err("at least one CTUTIL60 references CSV is required".into());
    }
    let account_data = fs::read(accounts_path)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let mut references = Vec::new();
    for path in references_paths {
        references.extend(read_references(path)?);
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    writer.write_record(["criteria", "partial", "", "", "", ""])?;
    for reference in references {
        if !account_names.contains_key(&reference.account_code) {
            writer.write_record([
                "detail",
                "partial",
                reference.source_table.as_str(),
                reference.record_key.as_str(),
                reference.account_field.as_str(),
                reference.account_code.as_str(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn read_table_csv(
    path: &Path,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "source CSV row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        rows.push(row);
    }
    Ok((headers, rows))
}

fn read_references(path: &Path) -> Result<Vec<Reference>, Box<dyn Error>> {
    let (headers, rows) = read_table_csv(path)?;
    let indexes = REFERENCE_HEADERS
        .iter()
        .map(|name| unique_column_index(&headers, name))
        .collect::<Result<Vec<_>, _>>()?;
    let mut references = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let values = indexes
            .iter()
            .map(|column| row[*column].trim().to_owned())
            .collect::<Vec<_>>();
        if values.iter().any(String::is_empty) {
            return Err(format!("reference CSV row {} has an empty value", index + 2).into());
        }
        references.push(Reference {
            source_table: values[0].clone(),
            record_key: values[1].clone(),
            account_field: values[2].clone(),
            account_code: values[3].clone(),
        });
    }
    Ok(references)
}

fn validate_headers(headers: &csv::StringRecord) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CSV has empty or duplicate columns".into());
    }
    Ok(())
}

fn unique_column_index(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    let matches = headers
        .iter()
        .enumerate()
        .filter_map(|(index, header)| (header == name).then_some(index))
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(format!("CSV is missing column {name}").into()),
        _ => Err(format!("CSV has duplicate column {name}").into()),
    }
}
