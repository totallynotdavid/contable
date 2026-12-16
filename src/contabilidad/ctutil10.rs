use super::{ctutil22, plan_de_cuentas};
use std::{
    collections::HashSet,
    error::Error,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

const TABLE_HEADERS: [&str; 4] = ["source_table", "path", "key_columns", "account_fields"];
const REPORT_HEADERS: [&str; 7] = [
    "record_type",
    "parity",
    "source_table",
    "record_key",
    "account_field",
    "source_account",
    "target_account",
];
const REPORT_FILE: &str = "CTUTIL10-MIGRATION.csv";

struct TableSpec {
    source_table: String,
    path: PathBuf,
    key_columns: Option<Vec<String>>,
    account_fields: Vec<String>,
}

struct Change {
    source_table: String,
    record_key: String,
    account_field: String,
    source_account: String,
    target_account: String,
}

struct Migration {
    rewrites: Vec<(PathBuf, Vec<u8>)>,
    report: Vec<u8>,
    target_chart: Vec<u8>,
}

pub fn tablas_plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(TABLE_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn validar(
    source_dir: &Path,
    tables_path: &Path,
    equivalences_path: &Path,
    target_accounts_path: &Path,
    source_chart_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_root = source_root(source_dir)?;
    ensure_report_path_available(&source_root)?;
    let migration = prepare_migration(
        &source_root,
        tables_path,
        equivalences_path,
        target_accounts_path,
        source_chart_path,
    )?;
    out.write_all(&migration.report)?;
    Ok(())
}

pub fn aplicar(
    source_dir: &Path,
    tables_path: &Path,
    equivalences_path: &Path,
    target_accounts_path: &Path,
    source_chart_path: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_root = source_root(source_dir)?;
    ensure_report_path_available(&source_root)?;
    let output = validate_output_dir(&source_root, output_dir)?;
    let migration = prepare_migration(
        &source_root,
        tables_path,
        equivalences_path,
        target_accounts_path,
        source_chart_path,
    )?;
    let staging = staging_directory(&output)?;
    fs::create_dir(&staging)?;
    let staged = (|| -> Result<(), Box<dyn Error>> {
        copy_tree(&source_root, &staging)?;
        for (relative_path, data) in migration.rewrites {
            fs::write(staging.join(relative_path), data)?;
        }
        let chart_destination = staging.join(source_chart_path);
        if let Some(parent) = chart_destination.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::symlink_metadata(&chart_destination) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(format!(
                    "source chart destination {} is not a regular file",
                    source_chart_path.display()
                )
                .into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::write(chart_destination, migration.target_chart)?;
        fs::write(staging.join(REPORT_FILE), &migration.report)?;
        fs::rename(&staging, &output)?;
        Ok(())
    })();
    if let Err(error) = staged {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    out.write_all(&migration.report)?;
    Ok(())
}

fn prepare_migration(
    source_root: &Path,
    tables_path: &Path,
    equivalences_path: &Path,
    target_accounts_path: &Path,
    source_chart_path: &Path,
) -> Result<Migration, Box<dyn Error>> {
    if !is_safe_relative_csv_path(source_chart_path) {
        return Err(
            "source chart path must be a relative CSV path without parent components".into(),
        );
    }
    if target_accounts_path
        .extension()
        .is_none_or(|extension| extension != "csv")
    {
        return Err("target accounts must be a CSV file".into());
    }
    if source_chart_path == Path::new(REPORT_FILE) {
        return Err(format!("source chart path is reserved for {REPORT_FILE}").into());
    }
    let tables = read_table_specs(tables_path)?;
    if tables.iter().any(|table| table.path == source_chart_path) {
        return Err("source chart path cannot also be a table manifest path".into());
    }
    if tables
        .iter()
        .any(|table| table.path == Path::new(REPORT_FILE))
    {
        return Err(format!("table manifest cannot use reserved output file {REPORT_FILE}").into());
    }

    let source_chart_file = resolve_source_csv(source_root, source_chart_path)?;
    let source_chart = fs::read(source_chart_file)?;
    let target_chart = fs::read(target_accounts_path)?;
    let source_names = plan_de_cuentas::load_active_account_names(&source_chart)?;
    let target_names = plan_de_cuentas::load_active_account_names(&target_chart)?;
    let mut source_settings = plan_de_cuentas::load_account_settings(&source_chart)?;
    let mut target_settings = plan_de_cuentas::load_account_settings(&target_chart)?;
    source_settings.retain(|account, _| source_names.contains_key(account));
    target_settings.retain(|account, _| target_names.contains_key(account));
    let mappings =
        ctutil22::load_equivalences(equivalences_path, &source_settings, &target_settings)?;

    let mut rewrites = Vec::with_capacity(tables.len());
    let mut changes = Vec::new();
    for table in &tables {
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
                        unique_column_index(&headers, column).map(|index| (column, index))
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
                if !source_names.contains_key(&source_account) {
                    return Err(format!(
                        "{} row {row_number} field {field} references source account {source_account} absent from the source chart",
                        table.path.display()
                    )
                    .into());
                }
                let target_account = mappings.get(&source_account).ok_or_else(|| {
                    format!(
                        "{} row {row_number} field {field} has no CTUTIL22 equivalence for source account {source_account}",
                        table.path.display()
                    )
                })?;
                row[*column] = target_account.clone();
                changes.push(Change {
                    source_table: table.source_table.clone(),
                    record_key: record_key.clone(),
                    account_field: field.clone(),
                    source_account,
                    target_account: target_account.clone(),
                });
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
    Ok(Migration {
        rewrites,
        report: write_report(&changes)?,
        target_chart,
    })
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
        let line = index + 2;
        let source_table = row[indexes[0]].trim().to_owned();
        let path = PathBuf::from(row[indexes[1]].trim());
        if source_table.is_empty() || path.as_os_str().is_empty() {
            return Err(format!("manifest row {line} requires source_table and path").into());
        }
        if !seen_tables.insert(source_table.clone()) {
            return Err(format!("manifest duplicates source table {source_table}").into());
        }
        if !is_safe_relative_csv_path(&path) {
            return Err(format!(
                "manifest row {line} path must be a relative CSV path without parent components"
            )
            .into());
        }
        if !seen_paths.insert(path.clone()) {
            return Err(format!("manifest duplicates path {}", path.display()).into());
        }
        let keys = row[indexes[2]].trim();
        let fields = row[indexes[3]].trim();
        specs.push(TableSpec {
            source_table,
            path,
            key_columns: if keys == "-" {
                None
            } else {
                Some(parse_columns(keys, line, "key")?)
            },
            account_fields: parse_columns(fields, line, "account field")?,
        });
    }
    if specs.is_empty() {
        return Err("CTUTIL10 table manifest has no source tables".into());
    }
    Ok(specs)
}

fn parse_columns(value: &str, line: usize, label: &str) -> Result<Vec<String>, Box<dyn Error>> {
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
        return Err(format!("manifest row {line} has empty or duplicate {label}s").into());
    }
    Ok(columns)
}

fn read_table_csv(
    path: &Path,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{} has empty or duplicate headers", path.display()).into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "{} row {} has the wrong number of columns",
                path.display(),
                index + 2
            )
            .into());
        }
        rows.push(row);
    }
    Ok((headers, rows))
}

fn unique_column_index(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    let matches = headers
        .iter()
        .enumerate()
        .filter_map(|(index, header)| (header == name).then_some(index))
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(format!("CSV is missing required column {name}").into()),
        _ => Err(format!("CSV has duplicate column {name}").into()),
    }
}

fn make_record_key(
    row: &[String],
    key_indexes: Option<&[(&String, usize)]>,
    row_number: usize,
    path: &Path,
) -> Result<String, Box<dyn Error>> {
    let Some(indexes) = key_indexes else {
        return Ok("settings".to_owned());
    };
    let key = indexes
        .iter()
        .map(|(field, index)| (field.as_str(), row[*index].trim()))
        .collect::<Vec<_>>();
    if key.iter().any(|(_, value)| value.is_empty()) {
        return Err(format!("{} row {row_number} has an empty key", path.display()).into());
    }
    Ok(serde_json::to_string(&key)?)
}

fn write_report(changes: &[Change]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REPORT_HEADERS)?;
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

fn source_root(source_dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let source_root = source_dir.canonicalize()?;
    if !source_root.is_dir() {
        return Err(format!(
            "source directory {} is not a directory",
            source_dir.display()
        )
        .into());
    }
    Ok(source_root)
}

fn ensure_report_path_available(source_root: &Path) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(source_root.join(REPORT_FILE)) {
        Ok(_) => Err(format!(
            "source directory already contains reserved report file {REPORT_FILE}"
        )
        .into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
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

fn staging_directory(output: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let name = output
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output.display()))?
        .to_string_lossy();
    Ok(parent_directory(output).join(format!(".{name}.ctutil10-{}.tmp", std::process::id())))
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if kind.is_symlink() {
            return Err(
                format!("source directory contains symbolic link {}", from.display()).into(),
            );
        }
        if kind.is_dir() {
            fs::create_dir(&to)?;
            copy_tree(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
        } else {
            return Err(format!(
                "source directory contains unsupported entry {}",
                from.display()
            )
            .into());
        }
    }
    Ok(())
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

fn is_safe_relative_csv_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path.extension().is_some_and(|extension| extension == "csv")
        && !path.to_string_lossy().contains('\\')
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}
