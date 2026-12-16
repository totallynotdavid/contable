use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use time::{Date, format_description};

const FORMAT_KEY: [&str; 3] = ["FC_CCODIGO", "FC_CBLOQUE", "FC_CSECUEN"];
const DETAIL_KEY: [&str; 4] = ["FD_CCODIGO", "FD_CBLOQUE", "FD_CSECUEN", "FD_CCORREL"];

struct Table {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    code: usize,
    keys: Vec<usize>,
}

pub fn listar(
    models_path: &Path,
    general_tables_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let models = read_table(models_path, "FS_CCODIGO", &["FS_CCODIGO"])?;
    let mut tables = ReaderBuilder::new().from_path(general_tables_path)?;
    let headers = tables.headers()?.clone();
    validate_headers(&headers)?;
    let table_code = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut bank_names = BTreeMap::new();
    for (index, row) in tables.records().enumerate() {
        let row = row?;
        validate_width(&row, headers.len(), "CTTABL", index + 2)?;
        if is_deleted(&row, deleted_column, index + 2)? || row[table_code].trim() != "S3" {
            continue;
        }
        let bank_code = row[code].trim_end().to_owned();
        let bank_name = row[name].trim_end().to_owned();
        if bank_names.insert(bank_code.clone(), bank_name).is_some() {
            return Err(format!("duplicate active Table S3 code {bank_code}").into());
        }
    }

    let model_code = column(&models.headers, "FS_CCODIGO")?;
    let model_name = column(&models.headers, "FS_CNOMBRE")?;
    let bank = column(&models.headers, "FS_CENTFIN")?;
    let file_type = column(&models.headers, "FS_CTIPARC")?;
    let mut rows = Vec::new();
    for model in &models.rows {
        let bank_code = model[bank].trim_end();
        let Some(bank_name) = bank_names.get(bank_code) else {
            continue;
        };
        rows.push((
            bank_code.to_owned(),
            bank_name.clone(),
            model[model_name].trim_end().to_owned(),
            model[model_code].trim_end().to_owned(),
            model[file_type].trim_end().to_owned(),
        ));
    }
    rows.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.3.cmp(&right.3)));

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "bank_code",
        "bank_name",
        "model_name",
        "model_code",
        "file_type",
        "parity",
    ])?;
    for (bank_code, bank_name, model_name, model_code, file_type) in rows {
        writer.write_record([
            bank_code,
            bank_name,
            model_name,
            model_code,
            file_type,
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn copiar(
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    source_code: &str,
    destination_code: &str,
    destination_name: &str,
    user: &str,
    created_date: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    let source_code = validate_code(source_code, "source model code")?;
    let destination_code = validate_code(destination_code, "destination model code")?;
    if source_code == destination_code {
        return Err("destination model code must differ from source".into());
    }
    let destination_name = destination_name.trim();
    if destination_name.chars().count() > 50 {
        return Err("destination model name must be at most 50 characters".into());
    }
    let user = user.trim();
    if user.is_empty() || user.chars().count() > 5 {
        return Err("user must contain 1 to 5 characters".into());
    }
    validate_date(created_date)?;

    let mut models = read_table(models_path, "FS_CCODIGO", &["FS_CCODIGO"])?;
    let mut formats = read_table(formats_path, "FC_CCODIGO", &FORMAT_KEY)?;
    let mut details = read_table(details_path, "FD_CCODIGO", &DETAIL_KEY)?;
    if models
        .rows
        .iter()
        .any(|row| row[models.code].trim() == destination_code)
    {
        return Err(format!("model {destination_code} already exists").into());
    }
    let source = models
        .rows
        .iter()
        .find(|row| row[models.code].trim() == source_code)
        .cloned()
        .ok_or_else(|| format!("source model {source_code} does not exist"))?;

    let model_code = column(&models.headers, "FS_CCODIGO")?;
    let model_name = column(&models.headers, "FS_CNOMBRE")?;
    let model_user = column(&models.headers, "FS_CUSUCRE")?;
    let model_created = column(&models.headers, "FS_DFECCRE")?;
    let model_modified_by = column(&models.headers, "FS_CUSUMOD")?;
    let model_modified_at = column(&models.headers, "FS_DFECMOD")?;
    let model_temp_name = column(&models.headers, "FS_CNOMTEM")?;
    let copy = replace_fields(
        &source,
        &[
            (model_code, &destination_code),
            (model_name, destination_name),
            (model_user, user),
            (model_created, created_date),
            (model_modified_by, ""),
            (model_modified_at, ""),
            (model_temp_name, ""),
        ],
    );
    models.rows.push(copy);

    let copied_formats = clone_rows(&formats, &source_code, &destination_code);
    let copied_details = clone_rows(&details, &source_code, &destination_code);
    formats.rows.extend(copied_formats);
    details.rows.extend(copied_details);
    validate_unique_keys(&formats, "CTFESC")?;
    validate_unique_keys(&details, "CTFESD")?;
    let models = write_table(&models)?;
    let formats = write_table(&formats)?;
    let details = write_table(&details)?;
    write_new_directory(
        output_dir,
        [
            ("CTFOES.csv", models),
            ("CTFESC.csv", formats),
            ("CTFESD.csv", details),
        ],
    )
}

pub fn eliminar(
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    model_code: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    let model_code = validate_code(model_code, "model code")?;
    let mut models = read_table(models_path, "FS_CCODIGO", &["FS_CCODIGO"])?;
    let mut formats = read_table(formats_path, "FC_CCODIGO", &FORMAT_KEY)?;
    let mut details = read_table(details_path, "FD_CCODIGO", &DETAIL_KEY)?;
    let Some(index) = models
        .rows
        .iter()
        .position(|row| row[models.code].trim() == model_code)
    else {
        return Err(format!("model {model_code} does not exist").into());
    };
    models.rows.remove(index);
    let format_code = formats.code;
    formats
        .rows
        .retain(|row| row[format_code].trim() != model_code);
    let detail_code = details.code;
    details
        .rows
        .retain(|row| row[detail_code].trim() != model_code);
    write_new_directory(
        output_dir,
        [
            ("CTFOES.csv", write_table(&models)?),
            ("CTFESC.csv", write_table(&formats)?),
            ("CTFESD.csv", write_table(&details)?),
        ],
    )
}

fn read_table(path: &Path, code_field: &str, key_fields: &[&str]) -> Result<Table, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let code = column(&headers, code_field)?;
    let columns = key_fields
        .iter()
        .map(|field| column(&headers, field))
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        validate_width(
            &record,
            headers.len(),
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
            row_number,
        )?;
        if record[code].trim().is_empty() {
            return Err(format!("{} row {row_number}: blank {code_field}", path.display()).into());
        }
        if !keys.insert(record_key(&record, &columns)) {
            return Err(format!("{} row {row_number}: duplicate key", path.display()).into());
        }
        rows.push(record);
    }
    Ok(Table {
        headers,
        rows,
        code,
        keys: columns,
    })
}

fn validate_unique_keys(table: &Table, name: &str) -> Result<(), Box<dyn Error>> {
    let mut keys = HashSet::new();
    for (index, row) in table.rows.iter().enumerate() {
        if !keys.insert(record_key(row, &table.keys)) {
            return Err(format!("{name} row {}: duplicate key", index + 2).into());
        }
    }
    Ok(())
}

fn record_key(row: &StringRecord, columns: &[usize]) -> Vec<String> {
    columns
        .iter()
        .map(|column| row[*column].trim_end().to_owned())
        .collect()
}

fn clone_rows(table: &Table, source_code: &str, destination_code: &str) -> Vec<StringRecord> {
    let mut copied = Vec::new();
    for row in &table.rows {
        if row[table.code].trim() == source_code {
            copied.push(replace_fields(row, &[(table.code, destination_code)]));
        }
    }
    copied
}

fn replace_fields(row: &StringRecord, replacements: &[(usize, &str)]) -> StringRecord {
    let mut copy = StringRecord::new();
    for (index, value) in row.iter().enumerate() {
        let value = replacements
            .iter()
            .find_map(|(column, replacement)| (*column == index).then_some(*replacement))
            .unwrap_or(value);
        copy.push_field(value);
    }
    copy
}

fn write_table(table: &Table) -> Result<Vec<u8>, Box<dyn Error>> {
    write_cloned_table(table, table.rows.clone())
}

fn write_cloned_table(table: &Table, rows: Vec<StringRecord>) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(&table.headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn validate_date(value: &str) -> Result<(), Box<dyn Error>> {
    let format = format_description::parse_borrowed::<3>("[year]-[month]-[day]")?;
    if Date::parse(value, &format).is_err() {
        return Err("created date must be a valid YYYY-MM-DD date".into());
    }
    Ok(())
}

fn validate_code(value: &str, label: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 3 || value.chars().any(char::is_control) {
        return Err(format!("{label} must contain 1 to 3 non-control characters").into());
    }
    Ok(value.to_owned())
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
        .ok_or_else(|| format!("CSV is missing required column {name}").into())
}

fn validate_width(
    row: &StringRecord,
    expected: usize,
    table: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if row.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "{table} row {row_number}: expected {expected} columns, found {}",
            row.len()
        )
        .into())
    }
}

fn is_deleted(
    row: &StringRecord,
    deleted_column: Option<usize>,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(column) = deleted_column else {
        return Ok(false);
    };
    deleted(&row[column]).map_err(|error| format!("CTTABL row {row_number}: {error}").into())
}

fn write_new_directory<const N: usize>(
    output_dir: &Path,
    files: [(&str, Vec<u8>); N],
) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(output_dir) {
        Ok(_) => {
            return Err(format!("output directory {} already exists", output_dir.display()).into());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = output_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }
    let name = output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let staging = parent.join(format!(
        ".{}.ctfoes01-{}-{nonce}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::create_dir(&staging)?;
    let result = (|| -> Result<(), Box<dyn Error>> {
        for (name, data) in files {
            fs::write(staging.join(name), data)?;
        }
        match fs::symlink_metadata(output_dir) {
            Ok(_) => {
                return Err(
                    format!("output directory {} already exists", output_dir.display()).into(),
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::rename(&staging, output_dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}
