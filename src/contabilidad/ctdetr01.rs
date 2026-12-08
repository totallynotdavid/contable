use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, WriterBuilder};
use std::{
    collections::HashSet,
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

// Recovered CTDETRA01 Proc_360_6 pairings from decompiled.vb:573275–573329.
const CODE_MAPPINGS: [(&str, &str); 26] = [
    ("001", "00501"),
    ("002", "00101"),
    ("003", "00602"),
    ("004", "00702"),
    ("005", "00401"),
    ("006", "00402"),
    ("007", "00801"),
    ("008", "00902"),
    ("009", "01002"),
    ("010", "01101"),
    ("011", "01202"),
    ("012", "01301"),
    ("013", "01401"),
    ("014", "01501"),
    ("015", "01601"),
    ("016", "01701"),
    ("017", "01801"),
    ("018", "01901"),
    ("019", "02001"),
    ("020", "02102"),
    ("021", "02202"),
    ("022", "00301"),
    ("023", "02301"),
    ("024", "02401"),
    ("025", "02501"),
    ("026", "02601"),
];

struct SourceFile<'a> {
    path: &'a Path,
    column: &'static str,
    table_filter: Option<(&'static str, &'static str)>,
}

pub fn migrar(
    general_tables: &Path,
    accounts: &Path,
    annexes: &Path,
    voucher_details: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let sources = [
        SourceFile {
            path: general_tables,
            column: "TCLAVE",
            table_filter: Some(("TCOD", "28")),
        },
        SourceFile {
            path: accounts,
            column: "AC_CTASDET",
            table_filter: None,
        },
        SourceFile {
            path: annexes,
            column: "ATASDET",
            table_filter: None,
        },
        SourceFile {
            path: voucher_details,
            column: "DTIPTAS",
            table_filter: None,
        },
    ];
    validate_paths(&sources, output_dir)?;

    let mut converted = Vec::with_capacity(sources.len());
    let mut row_counts = Vec::with_capacity(sources.len());
    for source in sources {
        let input = fs::read(source.path)?;
        let (output, rows) = rewrite_csv(&input, source.column, source.table_filter)?;
        let name = source
            .path
            .file_name()
            .ok_or_else(|| format!("{} has no file name", source.path.display()))?
            .to_owned();
        converted.push((name, output));
        row_counts.push(rows);
    }

    write_new_directory(output_dir, &converted)?;
    writeln!(
        out,
        "general_table_rows_updated,account_rows_updated,annex_rows_updated,voucher_rows_updated"
    )?;
    writeln!(
        out,
        "{},{},{},{}",
        row_counts[0], row_counts[1], row_counts[2], row_counts[3]
    )?;

    Ok(())
}

fn validate_paths(sources: &[SourceFile<'_>], output_dir: &Path) -> Result<(), Box<dyn Error>> {
    if output_dir.exists() {
        return Err(format!("output directory {} already exists", output_dir.display()).into());
    }
    let parent = parent_directory(output_dir);
    if !parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }

    let mut paths = HashSet::new();
    let mut names = HashSet::new();
    for source in sources {
        let canonical = source.path.canonicalize()?;
        if !paths.insert(canonical) {
            return Err("each migration input must be a different file".into());
        }
        let name = source
            .path
            .file_name()
            .ok_or_else(|| format!("{} has no file name", source.path.display()))?;
        if !names.insert(name.to_owned()) {
            return Err("migration inputs must have different file names".into());
        }
    }
    Ok(())
}

fn rewrite_csv(
    data: &[u8],
    field: &str,
    table_filter: Option<(&str, &str)>,
) -> Result<(Vec<u8>, usize), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_reader(data);
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let field_column = column(&headers, field)?;
    let table_column = table_filter
        .map(|(table_field, _)| column(&headers, table_field))
        .transpose()?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut writer = WriterBuilder::new().from_writer(Vec::new());
    writer.write_record(&headers)?;
    let mut updated = 0;
    let mut table_codes = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("row {row_number}: expected {} fields", headers.len()).into());
        }
        if is_deleted(&record, deleted_column, row_number)? {
            writer.write_record(&record)?;
            continue;
        }
        if let (Some((_, selected_table)), Some(table_index)) = (table_filter, table_column) {
            if record.get(table_index).unwrap_or_default().trim() != selected_table {
                writer.write_record(&record)?;
                continue;
            }
        }
        let current_code = record.get(field_column).unwrap_or_default();
        let replacement = convert_code(current_code);
        if replacement.is_some() {
            updated += 1;
        }
        if table_filter.is_some() {
            let code = replacement.unwrap_or(current_code).trim();
            if !code.is_empty() && !table_codes.insert(code.to_owned()) {
                return Err(format!("row {row_number}: duplicate Table 28 code {code}").into());
            }
        }
        if let Some(replacement) = replacement {
            let mut fields: Vec<String> = record.iter().map(str::to_owned).collect();
            fields[field_column] = replacement.to_owned();
            writer.write_record(fields)?;
        } else {
            writer.write_record(&record)?;
        }
    }
    Ok((writer.into_inner()?, updated))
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

fn is_deleted(
    record: &StringRecord,
    deleted_column: Option<usize>,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(index) = deleted_column else {
        return Ok(false);
    };
    deleted(record.get(index).unwrap_or_default())
        .map_err(|error| format!("row {row_number}: {error}").into())
}

fn convert_code(value: &str) -> Option<&'static str> {
    let value = value.trim();
    CODE_MAPPINGS
        .iter()
        .find_map(|(old, new)| (*old == value).then_some(*new))
}

fn write_new_directory(
    output_dir: &Path,
    files: &[(std::ffi::OsString, Vec<u8>)],
) -> Result<(), Box<dyn Error>> {
    let parent = parent_directory(output_dir);
    let dir_name = output_dir
        .file_name()
        .ok_or_else(|| format!("{} has no directory name", output_dir.display()))?
        .to_string_lossy();
    let staging = parent.join(format!(".{dir_name}.ctdetr01-{}.tmp", std::process::id()));
    fs::create_dir(&staging)?;
    let result = write_staging_files(&staging, files);
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    if let Err(error) = fs::rename(&staging, output_dir) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error.into());
    }
    Ok(())
}

fn write_staging_files(
    staging: &Path,
    files: &[(std::ffi::OsString, Vec<u8>)],
) -> Result<(), Box<dyn Error>> {
    for (name, data) in files {
        let path: PathBuf = staging.join(name);
        fs::write(path, data)?;
    }
    Ok(())
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}
