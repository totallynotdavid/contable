use super::plan_de_cuentas;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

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
const MAPPING_HEADERS: [&str; 2] = ["source_account", "target_account"];
const TABLE_HEADERS: [&str; 4] = ["source_table", "path", "key_columns", "account_fields"];
const HOMOLOGATION_HEADERS: [&str; 7] = [
    "record_type",
    "parity",
    "source_table",
    "record_key",
    "account_field",
    "source_account",
    "target_account",
];
const HOMOLOGATION_FILE: &str = "CTUTIL60-HOMOLOGACION.csv";

struct Reference {
    source_table: String,
    record_key: String,
    account_field: String,
    account_code: String,
}

struct TableSpec {
    source_table: String,
    path: PathBuf,
    key_columns: Option<Vec<String>>,
    account_fields: Vec<String>,
}

struct HomologationChange {
    source_table: String,
    record_key: String,
    account_field: String,
    source_account: String,
    target_account: String,
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(REFERENCE_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn tablas_plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(TABLE_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn equivalencias_plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(MAPPING_HEADERS)?;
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

pub fn homologar(
    source_dir: &Path,
    tables_path: &Path,
    mappings_path: &Path,
    target_accounts_path: &Path,
    target_chart_path: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_root = source_dir.canonicalize()?;
    if !source_root.is_dir() {
        return Err(format!(
            "source directory {} is not a directory",
            source_dir.display()
        )
        .into());
    }
    ensure_report_path_available(&source_root)?;
    let output = validate_output_dir(&source_root, output_dir)?;
    let account_bytes = fs::read(target_accounts_path)?;
    let target_accounts = super::plan_de_cuentas::load_active_account_names(&account_bytes)?;
    let tables = read_table_specs(tables_path)?;
    if !is_safe_relative_csv_path(target_chart_path)
        || target_chart_path == Path::new(HOMOLOGATION_FILE)
    {
        return Err(
            "target chart path must be a relative CSV path other than the reserved report path"
                .into(),
        );
    }
    if tables.iter().any(|table| table.path == target_chart_path) {
        return Err("target chart path cannot also be a table manifest path".into());
    }
    let mappings = read_mappings(mappings_path, &target_accounts)?;
    let (rewrites, changes, used_mappings) =
        prepare_homologation(&source_root, &tables, &mappings, &target_accounts)?;
    let unused = mappings
        .keys()
        .filter(|source| !used_mappings.contains(*source))
        .cloned()
        .collect::<Vec<_>>();
    if let Some(source) = unused.first() {
        return Err(format!(
            "homologation mapping for account {source} is not used by the table manifest"
        )
        .into());
    }

    let report = write_homologation_report(&changes)?;
    let staging = staging_directory(&output)?;
    fs::create_dir(&staging)?;
    let staged = (|| -> Result<(), Box<dyn Error>> {
        copy_tree(&source_root, &staging)?;
        for (relative_path, data) in rewrites {
            fs::write(staging.join(relative_path), data)?;
        }
        let target_chart_destination = staging.join(target_chart_path);
        if let Some(parent) = target_chart_destination.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::symlink_metadata(&target_chart_destination) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(format!(
                    "target chart destination {} is not a regular file",
                    target_chart_path.display()
                )
                .into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::write(target_chart_destination, account_bytes)?;
        fs::write(staging.join(HOMOLOGATION_FILE), &report)?;
        fs::rename(&staging, &output)?;
        Ok(())
    })();
    if let Err(error) = staged {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    out.write_all(&report)?;
    Ok(())
}

fn read_table_specs(path: &Path) -> Result<Vec<TableSpec>, Box<dyn Error>> {
    let (headers, rows) = read_table_csv(path)?;
    let indexes = TABLE_HEADERS
        .iter()
        .map(|header| unique_column_index(&headers, header))
        .collect::<Result<Vec<_>, _>>()?;
    let mut seen_paths = HashSet::new();
    let mut seen_tables = HashSet::new();
    let mut specs = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        let source_table = row[indexes[0]].trim().to_owned();
        let path_value = row[indexes[1]].trim();
        let keys_value = row[indexes[2]].trim();
        let fields_value = row[indexes[3]].trim();
        if source_table.is_empty() || path_value.is_empty() {
            return Err(
                format!("table manifest row {row_number} requires source_table and path").into(),
            );
        }
        if !seen_tables.insert(source_table.clone()) {
            return Err(format!("table manifest duplicates source table {source_table}").into());
        }
        let relative_path = PathBuf::from(path_value);
        if !is_safe_relative_csv_path(&relative_path) {
            return Err(format!("table manifest row {row_number} path must be a relative CSV path without parent components").into());
        }
        if relative_path == Path::new(HOMOLOGATION_FILE) {
            return Err(format!(
                "table manifest cannot use reserved output file {HOMOLOGATION_FILE}"
            )
            .into());
        }
        if !seen_paths.insert(relative_path.clone()) {
            return Err(
                format!("table manifest duplicates path {}", relative_path.display()).into(),
            );
        }
        let key_columns = if keys_value == "-" {
            None
        } else {
            Some(parse_column_list(keys_value, row_number, "key column")?)
        };
        let account_fields = parse_column_list(fields_value, row_number, "account field")?;
        specs.push(TableSpec {
            source_table,
            path: relative_path,
            key_columns,
            account_fields,
        });
    }
    if specs.is_empty() {
        return Err("CTUTIL60 table manifest has no source tables".into());
    }
    Ok(specs)
}

fn parse_column_list(
    value: &str,
    row_number: usize,
    label: &str,
) -> Result<Vec<String>, Box<dyn Error>> {
    let columns = value
        .split(',')
        .map(str::trim)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    if columns.is_empty()
        || columns.iter().any(String::is_empty)
        || columns.iter().any(|column| !seen.insert(column.clone()))
    {
        return Err(
            format!("table manifest row {row_number} has empty or duplicate {label}s").into(),
        );
    }
    Ok(columns)
}

fn is_safe_relative_csv_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path.extension().is_some_and(|extension| extension == "csv")
        && !path.to_string_lossy().contains('\\')
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn read_mappings(
    path: &Path,
    target_accounts: &HashMap<String, String>,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let (headers, rows) = read_table_csv(path)?;
    let indexes = MAPPING_HEADERS
        .iter()
        .map(|header| unique_column_index(&headers, header))
        .collect::<Result<Vec<_>, _>>()?;
    let mut mappings = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        let source = row[indexes[0]].trim();
        let target = row[indexes[1]].trim();
        if source.is_empty() || target.is_empty() {
            return Err(
                format!("mapping row {row_number} requires source and target accounts").into(),
            );
        }
        if source == target {
            return Err(format!("mapping row {row_number} maps account {source} to itself").into());
        }
        if target_accounts.contains_key(source) {
            return Err(format!("mapping row {row_number}: source account {source} already exists in the target chart").into());
        }
        if !target_accounts.contains_key(target) {
            return Err(format!(
                "mapping row {row_number}: target account {target} is absent from the target chart"
            )
            .into());
        }
        if mappings
            .insert(source.to_owned(), target.to_owned())
            .is_some()
        {
            return Err(
                format!("mapping row {row_number} duplicates source account {source}").into(),
            );
        }
    }
    if mappings.is_empty() {
        return Err("CTUTIL60 homologar requires at least one account mapping".into());
    }
    Ok(mappings)
}

fn prepare_homologation(
    source_root: &Path,
    tables: &[TableSpec],
    mappings: &HashMap<String, String>,
    target_accounts: &HashMap<String, String>,
) -> Result<
    (
        Vec<(PathBuf, Vec<u8>)>,
        Vec<HomologationChange>,
        HashSet<String>,
    ),
    Box<dyn Error>,
> {
    let mut rewrites = Vec::with_capacity(tables.len());
    let mut changes = Vec::new();
    let mut used_mappings = HashSet::new();
    for table in tables {
        let source_path = resolve_source_csv(source_root, &table.path)?;
        let (headers, rows) = read_table_csv(&source_path)?;
        let mut rows = rows
            .into_iter()
            .map(|row| row.iter().map(str::to_owned).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let field_indexes = table
            .account_fields
            .iter()
            .map(|field| unique_column_index(&headers, field))
            .collect::<Result<Vec<_>, _>>()?;
        let key_indexes = match &table.key_columns {
            Some(columns) => Some(
                columns
                    .iter()
                    .map(|column| {
                        unique_column_index(&headers, column).map(|index| (column.clone(), index))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            None => None,
        };
        if key_indexes.is_none() && rows.len() != 1 {
            return Err(format!(
                "{} uses key_columns=- and must contain exactly one data row",
                table.path.display()
            )
            .into());
        }
        let mut seen_keys = HashSet::new();
        for (row_index, row) in rows.iter_mut().enumerate() {
            let row_number = row_index + 2;
            let record_key = make_record_key(row, key_indexes.as_deref(), row_number, &table.path)?;
            if !seen_keys.insert(record_key.clone()) {
                return Err(format!(
                    "{} row {row_number} duplicates record key {record_key}",
                    table.path.display()
                )
                .into());
            }
            for (field, column) in table.account_fields.iter().zip(&field_indexes) {
                let source_account = row[*column].trim().to_owned();
                if source_account.is_empty() || source_account == r"\N" {
                    continue;
                }
                if let Some(target_account) = mappings.get(&source_account) {
                    row[*column] = target_account.clone();
                    used_mappings.insert(source_account.clone());
                    changes.push(HomologationChange {
                        source_table: table.source_table.clone(),
                        record_key: record_key.clone(),
                        account_field: field.clone(),
                        source_account: source_account.clone(),
                        target_account: target_account.clone(),
                    });
                } else if !target_accounts.contains_key(&source_account) {
                    return Err(format!(
                        "{} row {row_number} field {field} references missing target account {source_account}; add an explicit mapping",
                        table.path.display()
                    ).into());
                }
            }
        }
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(&headers)?;
        for row in rows {
            writer.write_record(&row)?;
        }
        writer.flush()?;
        rewrites.push((table.path.clone(), writer.into_inner()?));
    }
    Ok((rewrites, changes, used_mappings))
}

fn make_record_key(
    row: &[String],
    key_indexes: Option<&[(String, usize)]>,
    row_number: usize,
    source_path: &Path,
) -> Result<String, Box<dyn Error>> {
    let Some(indexes) = key_indexes else {
        return Ok("settings".to_owned());
    };
    let key = indexes
        .iter()
        .map(|(field, index)| (field, row[*index].trim()))
        .collect::<Vec<_>>();
    if key.iter().any(|(_, value)| value.is_empty()) {
        return Err(format!(
            "{} row {row_number} has an empty key",
            source_path.display()
        )
        .into());
    }
    Ok(serde_json::to_string(&key)?)
}

fn resolve_source_csv(source_root: &Path, relative_path: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let path = source_root.join(relative_path);
    let mut component_path = source_root.to_path_buf();
    for component in relative_path.components() {
        if let Component::Normal(name) = component {
            component_path.push(name);
            let metadata = fs::symlink_metadata(&component_path)?;
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "source path {} contains a symbolic link",
                    relative_path.display()
                )
                .into());
            }
        }
    }
    if !path.is_file() {
        return Err(format!("source table {} is not a file", relative_path.display()).into());
    }
    Ok(path)
}

fn write_homologation_report(changes: &[HomologationChange]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HOMOLOGATION_HEADERS)?;
    writer.write_record(["criteria", "partial", "", "", "", "", ""])?;
    for change in changes {
        writer.write_record([
            "detail",
            "partial",
            change.source_table.as_str(),
            change.record_key.as_str(),
            change.account_field.as_str(),
            change.source_account.as_str(),
            change.target_account.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn validate_output_dir(source_root: &Path, output_dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    match fs::symlink_metadata(output_dir) {
        Ok(_) => {
            return Err(format!("output directory {} already exists", output_dir.display()).into());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = parent_directory(output_dir);
    let canonical_parent = parent.canonicalize()?;
    if !canonical_parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }
    let name = output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?;
    let output = canonical_parent.join(name);
    if output.starts_with(source_root) || source_root.starts_with(&output) {
        return Err("output directory must not overlap the source directory".into());
    }
    Ok(output)
}

fn ensure_report_path_available(source_root: &Path) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(source_root.join(HOMOLOGATION_FILE)) {
        Ok(_) => Err(format!(
            "source directory already contains reserved report file {HOMOLOGATION_FILE}"
        )
        .into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn staging_directory(output: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let parent = parent_directory(output);
    let name = output
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output.display()))?
        .to_string_lossy();
    Ok(parent.join(format!(".{name}.ctutil60-{}.tmp", std::process::id())))
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if file_type.is_symlink() {
            return Err(format!(
                "source directory contains symbolic link {}",
                source_path.display()
            )
            .into());
        }
        if file_type.is_dir() {
            fs::create_dir(&destination_path)?;
            copy_tree(&source_path, &destination_path)?;
        } else if file_type.is_file() {
            fs::copy(&source_path, &destination_path)?;
        } else {
            return Err(format!(
                "source directory contains unsupported entry {}",
                source_path.display()
            )
            .into());
        }
    }
    Ok(())
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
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
