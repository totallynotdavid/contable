use csv::{ReaderBuilder, StringRecord, WriterBuilder};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

struct AnnexTable {
    headers: StringRecord,
    columns: HashMap<String, usize>,
    rows: Vec<StringRecord>,
}

pub(crate) struct MergeOutput {
    pub(crate) data: Vec<u8>,
    pub(crate) added: usize,
    pub(crate) already_present: usize,
}

pub fn cargar(
    source_dbf: &Path,
    current: &Path,
    types: &Path,
    output_dir: &Path,
    encoding: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_dbf_paths(source_dbf, current, types, output_dir)?;
    let mut source_csv = Vec::new();
    crate::export::export(source_dbf, encoding, &mut source_csv)?;
    let source_annexes = super::anexos::importar_datos(&source_csv, &fs::read(types)?, None, None)?;
    let current_data = fs::read(current)?;
    let merged = merge_data_union(&source_annexes, &current_data)?;
    write_csv_output_directory(output_dir, &merged.data)?;

    writeln!(out, "annexes_added,already_present")?;
    writeln!(out, "{},{}", merged.added, merged.already_present)?;
    Ok(())
}

pub fn cargar_csv(
    source: &Path,
    current: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_paths(source, current, output_dir)?;
    let source_data = fs::read(source)?;
    let current_data = fs::read(current)?;
    let merged = merge_data(&source_data, &current_data)?;
    write_csv_output_directory(output_dir, &merged.data)?;

    writeln!(out, "annexes_added,already_present")?;
    writeln!(out, "{},{}", merged.added, merged.already_present)?;
    Ok(())
}

pub(crate) fn merge_data(
    source_data: &[u8],
    current_data: &[u8],
) -> Result<MergeOutput, Box<dyn Error>> {
    let source_table = parse_table(&source_data, "source")?;
    let current_table = parse_table(&current_data, "current")?;
    if source_table.columns.len() != current_table.columns.len()
        || current_table
            .columns
            .keys()
            .any(|name| !source_table.columns.contains_key(name))
    {
        return Err("source and current annex CSVs must have the same columns".into());
    }

    let type_column = column(&current_table, "type")?;
    let code_column = column(&current_table, "code")?;
    let source_type_column = column(&source_table, "type")?;
    let source_code_column = column(&source_table, "code")?;

    let mut keys = HashSet::new();
    for (index, row) in current_table.rows.iter().enumerate() {
        let key = annex_key(row, type_column, code_column, index + 2)?;
        if !keys.insert(key.clone()) {
            return Err(format!(
                "current annex CSV row {}: duplicate annex {}/{}",
                index + 2,
                key.0,
                key.1
            )
            .into());
        }
    }

    let source_columns = current_table
        .headers
        .iter()
        .map(|header| source_table.columns[header])
        .collect::<Vec<_>>();
    let mut source_keys = HashSet::new();
    let mut rows = current_table.rows;
    let mut added = 0usize;
    let mut already_present = 0usize;
    for (index, row) in source_table.rows.iter().enumerate() {
        let row_number = index + 2;
        let key = annex_key(row, source_type_column, source_code_column, row_number)?;
        if !source_keys.insert(key.clone()) {
            return Err(format!(
                "source annex CSV row {row_number}: duplicate annex {}/{}",
                key.0, key.1
            )
            .into());
        }
        if !keys.insert(key) {
            already_present += 1;
            continue;
        }
        rows.push(StringRecord::from(
            source_columns
                .iter()
                .map(|column| row[*column].to_owned())
                .collect::<Vec<_>>(),
        ));
        added += 1;
    }

    let mut writer = WriterBuilder::new().from_writer(Vec::new());
    writer.write_record(&current_table.headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    Ok(MergeOutput {
        data: writer.into_inner()?,
        added,
        already_present,
    })
}

pub(crate) fn merge_data_union(
    source_data: &[u8],
    current_data: &[u8],
) -> Result<MergeOutput, Box<dyn Error>> {
    let source_table = parse_table(source_data, "source")?;
    let current_table = parse_table(current_data, "current")?;
    let mut headers = current_table.headers.clone();
    let mut columns = current_table.columns.clone();
    for header in &source_table.headers {
        if !columns.contains_key(header) {
            columns.insert(header.to_owned(), headers.len());
            headers.push_field(header);
        }
    }
    let current_positions = headers
        .iter()
        .map(|header| current_table.columns.get(header).copied())
        .collect::<Vec<_>>();
    let source_positions = headers
        .iter()
        .map(|header| source_table.columns.get(header).copied())
        .collect::<Vec<_>>();
    let type_column = columns["type"];
    let code_column = columns["code"];

    let mut keys = HashSet::new();
    let mut rows = Vec::new();
    for (index, row) in current_table.rows.iter().enumerate() {
        let key = annex_key(row, type_column, code_column, index + 2)?;
        if !keys.insert(key.clone()) {
            return Err(format!(
                "current annex CSV row {}: duplicate annex {}/{}",
                index + 2,
                key.0,
                key.1
            )
            .into());
        }
        rows.push(StringRecord::from(
            current_positions
                .iter()
                .map(|position| {
                    position
                        .and_then(|column| row.get(column))
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect::<Vec<_>>(),
        ));
    }

    let source_type_column = source_table.columns["type"];
    let source_code_column = source_table.columns["code"];
    let mut source_keys = HashSet::new();
    let mut added = 0usize;
    let mut already_present = 0usize;
    for (index, row) in source_table.rows.iter().enumerate() {
        let row_number = index + 2;
        let key = annex_key(row, source_type_column, source_code_column, row_number)?;
        if !source_keys.insert(key.clone()) {
            return Err(format!(
                "source annex CSV row {row_number}: duplicate annex {}/{}",
                key.0, key.1
            )
            .into());
        }
        if !keys.insert(key) {
            already_present += 1;
            continue;
        }
        rows.push(StringRecord::from(
            source_positions
                .iter()
                .map(|position| {
                    position
                        .and_then(|column| row.get(column))
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect::<Vec<_>>(),
        ));
        added += 1;
    }

    let mut writer = WriterBuilder::new().from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    Ok(MergeOutput {
        data: writer.into_inner()?,
        added,
        already_present,
    })
}

fn validate_dbf_paths(
    source_dbf: &Path,
    current: &Path,
    types: &Path,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    validate_output_directory(output_dir)?;
    let source_path = source_dbf.canonicalize()?;
    let current_path = current.canonicalize()?;
    let types_path = types.canonicalize()?;
    if source_path == current_path || source_path == types_path || current_path == types_path {
        return Err("source DBF, current annexes, and annex types must be different files".into());
    }
    let stem = source_dbf
        .file_stem()
        .ok_or("missing CAN table name")?
        .to_string_lossy()
        .to_ascii_uppercase();
    let valid_table_name = stem == "CAN"
        || (stem.len() == 5
            && stem.starts_with("CAN")
            && stem[3..].bytes().all(|byte| byte.is_ascii_digit()));
    if !valid_table_name
        || !source_dbf
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("dbf"))
    {
        return Err("CTANEX07 source must be a CANxx.DBF file".into());
    }
    Ok(())
}

fn validate_paths(source: &Path, current: &Path, output_dir: &Path) -> Result<(), Box<dyn Error>> {
    validate_output_directory(output_dir)?;
    if source.canonicalize()? == current.canonicalize()? {
        return Err("source and current annex CSVs must be different files".into());
    }
    Ok(())
}

fn validate_output_directory(output_dir: &Path) -> Result<(), Box<dyn Error>> {
    match fs::symlink_metadata(output_dir) {
        Ok(_) => {
            return Err(format!("output directory {} already exists", output_dir.display()).into());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let parent = parent_directory(output_dir);
    if !parent.is_dir() {
        return Err(format!("output parent {} is not a directory", parent.display()).into());
    }
    Ok(())
}

fn parse_table(data: &[u8], label: &str) -> Result<AnnexTable, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_reader(data);
    let headers = reader.headers()?.clone();
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        if header.is_empty() || columns.insert(header.to_owned(), index).is_some() {
            return Err(format!("{label} annex CSV has empty or duplicate columns").into());
        }
    }
    if !columns.contains_key("type") || !columns.contains_key("code") {
        return Err(format!("{label} annex CSV must contain type and code columns").into());
    }

    let mut rows = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "{label} annex CSV row {}: expected {} fields",
                index + 2,
                headers.len()
            )
            .into());
        }
        rows.push(row);
    }
    Ok(AnnexTable {
        headers,
        columns,
        rows,
    })
}

fn column(table: &AnnexTable, name: &str) -> Result<usize, Box<dyn Error>> {
    table
        .columns
        .get(name)
        .copied()
        .ok_or_else(|| format!("annex CSV is missing required column {name}").into())
}

fn annex_key(
    row: &StringRecord,
    type_column: usize,
    code_column: usize,
    row_number: usize,
) -> Result<(String, String), Box<dyn Error>> {
    let kind = row.get(type_column).unwrap_or_default().to_owned();
    let code = row.get(code_column).unwrap_or_default().to_owned();
    if kind.trim().is_empty() || code.trim().is_empty() {
        return Err(format!("row {row_number}: annex type and code must not be empty").into());
    }
    Ok((kind, code))
}

pub(crate) fn write_csv_output_directory(
    output_dir: &Path,
    data: &[u8],
) -> Result<(), Box<dyn Error>> {
    super::salida::write_new_directory(output_dir, [("ANEXOS.csv", data)])
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}
