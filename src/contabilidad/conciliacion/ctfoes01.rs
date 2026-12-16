use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, Writer};
use encoding_rs::WINDOWS_1252;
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

struct ModelInput<'a> {
    code: &'a str,
    name: &'a str,
    bank_code: &'a str,
    file_path: &'a str,
    user: &'a str,
    date: &'a str,
}

#[derive(Clone, Copy)]
enum ModelChange {
    Create,
    Modify,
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

pub fn crear(
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    general_tables_path: &Path,
    code: &str,
    name: &str,
    bank_code: &str,
    file_path: &str,
    user: &str,
    created_date: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    guardar_modelo(
        ModelChange::Create,
        models_path,
        formats_path,
        details_path,
        general_tables_path,
        ModelInput {
            code,
            name,
            bank_code,
            file_path,
            user,
            date: created_date,
        },
        output_dir,
    )
}

pub fn modificar(
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    general_tables_path: &Path,
    code: &str,
    name: &str,
    bank_code: &str,
    file_path: &str,
    user: &str,
    modified_date: &str,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    guardar_modelo(
        ModelChange::Modify,
        models_path,
        formats_path,
        details_path,
        general_tables_path,
        ModelInput {
            code,
            name,
            bank_code,
            file_path,
            user,
            date: modified_date,
        },
        output_dir,
    )
}

fn guardar_modelo(
    change: ModelChange,
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    general_tables_path: &Path,
    input: ModelInput<'_>,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    let code = validate_code(input.code, "model code")?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 50 {
        return Err("model name must contain 1 to 50 characters".into());
    }
    let bank_code = validate_code(input.bank_code, "bank code")?;
    let file_path = input.file_path.trim();
    if file_path.is_empty() {
        return Err("file path must not be blank".into());
    }
    let file_type = Path::new(file_path)
        .extension()
        .and_then(|extension| extension.to_str())
        .ok_or("file path must have a supported extension")?
        .to_ascii_lowercase();
    if !matches!(file_type.as_str(), "csv" | "xls" | "xlsx" | "ods") {
        return Err(format!("unsupported bank statement file type .{file_type}").into());
    }
    if matches!(change, ModelChange::Create) && !Path::new(file_path).is_file() {
        return Err(format!("bank statement file {} does not exist", file_path).into());
    }
    let user = input.user.trim();
    if user.is_empty() || user.chars().count() > 5 {
        return Err("user must contain 1 to 5 characters".into());
    }
    validate_date(input.date)?;
    ensure_bank(general_tables_path, &bank_code)?;

    let mut models = read_table(models_path, "FS_CCODIGO", &["FS_CCODIGO"])?;
    let mut formats = read_table(formats_path, "FC_CCODIGO", &FORMAT_KEY)?;
    let mut details = read_table(details_path, "FD_CCODIGO", &DETAIL_KEY)?;
    match change {
        ModelChange::Create => {
            if models
                .rows
                .iter()
                .any(|row| row[models.code].trim() == code)
            {
                return Err(format!("model {code} already exists").into());
            }
            let format_code = formats.code;
            formats.rows.retain(|row| row[format_code].trim() != code);
            let detail_code = details.code;
            details.rows.retain(|row| row[detail_code].trim() != code);
            let row = row_with_fields(
                &models.headers,
                &[
                    ("FS_CCODIGO", &code),
                    ("FS_CNOMBRE", name),
                    ("FS_CENTFIN", &bank_code),
                    ("FS_CTIPARC", &file_type),
                    ("FS_CUBIARC", file_path),
                    ("FS_CUSUCRE", user),
                    ("FS_DFECCRE", input.date),
                    ("FS_CUSUMOD", ""),
                    ("FS_DFECMOD", ""),
                    ("FS_CNOMTEM", ""),
                ],
            )?;
            models.rows.push(row);
            add_default_formats(&mut formats, &code)?;
        }
        ModelChange::Modify => {
            let Some(index) = models
                .rows
                .iter()
                .position(|row| row[models.code].trim() == code)
            else {
                return Err(format!("model {code} does not exist").into());
            };
            let row = &models.rows[index];
            if let Some(deleted_column) = models
                .headers
                .iter()
                .position(|header| header == "_deleted")
                && is_deleted(row, Some(deleted_column), index + 2)?
            {
                return Err(format!("model {code} is marked deleted").into());
            }
            models.rows[index] = replace_named_fields(
                row,
                &models.headers,
                &[
                    ("FS_CNOMBRE", name),
                    ("FS_CENTFIN", &bank_code),
                    ("FS_CTIPARC", &file_type),
                    ("FS_CUBIARC", file_path),
                    ("FS_CUSUMOD", user),
                    ("FS_DFECMOD", input.date),
                    ("FS_CNOMTEM", ""),
                ],
            )?;
            if !formats
                .rows
                .iter()
                .any(|row| row[formats.code].trim() == code)
            {
                add_default_formats(&mut formats, &code)?;
            }
        }
    }
    validate_unique_keys(&models, "CTFOES")?;
    validate_unique_keys(&formats, "CTFESC")?;
    write_new_directory(
        output_dir,
        [
            ("CTFOES.csv", write_table(&models)?),
            ("CTFESC.csv", write_table(&formats)?),
            ("CTFESD.csv", write_table(&details)?),
        ],
    )
}

fn ensure_bank(path: &Path, bank_code: &str) -> Result<(), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers)?;
    let table_code = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut found = false;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        validate_width(&row, headers.len(), "CTTABL", index + 2)?;
        if is_deleted(&row, deleted_column, index + 2)? || row[table_code].trim() != "S3" {
            continue;
        }
        if row[code].trim_end() == bank_code {
            if found {
                return Err(format!("duplicate active Table S3 bank code {bank_code}").into());
            }
            found = true;
        }
    }
    if found {
        Ok(())
    } else {
        Err(format!("bank code {bank_code} is not an active Table S3 entry").into())
    }
}

fn row_with_fields(
    headers: &StringRecord,
    fields: &[(&str, &str)],
) -> Result<StringRecord, Box<dyn Error>> {
    for (name, _) in fields {
        column(headers, name)?;
    }
    let mut row = StringRecord::new();
    for header in headers {
        if header == "_deleted" {
            row.push_field("false");
        } else if let Some((_, value)) = fields.iter().find(|(name, _)| name == &header) {
            row.push_field(value);
        } else {
            row.push_field("");
        }
    }
    Ok(row)
}

fn replace_named_fields(
    row: &StringRecord,
    headers: &StringRecord,
    fields: &[(&str, &str)],
) -> Result<StringRecord, Box<dyn Error>> {
    let replacements = fields
        .iter()
        .map(|(name, value)| Ok((column(headers, name)?, *value)))
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    Ok(replace_fields(row, &replacements))
}

fn add_default_formats(formats: &mut Table, code: &str) -> Result<(), Box<dyn Error>> {
    for (block, sequence, concept) in [
        ("C", "01", "Número de Cuenta"),
        ("C", "02", "Saldo Anterior"),
        ("D", "01", "Fecha"),
        ("D", "02", "Referencia"),
        ("D", "03", "Tipo documento"),
        ("D", "04", "Numero documento"),
        ("D", "05", "Monto cargo (-)"),
        ("D", "06", "Monto abono (+)"),
        ("D", "07", "Saldo"),
    ] {
        formats.rows.push(row_with_fields(
            &formats.headers,
            &[
                ("FC_CCODIGO", code),
                ("FC_CBLOQUE", block),
                ("FC_CSECUEN", sequence),
                ("FC_CCONCEP", concept),
            ],
        )?);
    }
    Ok(())
}

pub fn importar_sql(
    models_path: &Path,
    formats_path: &Path,
    details_path: &Path,
    sql_path: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(sql_path)?;
    let script = decode_sql(&bytes)?;
    let mut models = read_table(models_path, "FS_CCODIGO", &["FS_CCODIGO"])?;
    let mut formats = read_table(formats_path, "FC_CCODIGO", &FORMAT_KEY)?;
    let mut details = read_table(details_path, "FD_CCODIGO", &DETAIL_KEY)?;
    let model_name = column(&models.headers, "FS_CNOMBRE")?;
    let mut imported_models = Vec::new();
    let mut imported_formats = Vec::new();
    let mut imported_details = Vec::new();
    let mut imported_codes = HashSet::new();
    let mut statement_count = 0;

    for (index, line) in script.lines().enumerate() {
        let line_number = index + 1;
        let statement = line.trim();
        if statement.is_empty() || statement.starts_with('/') || statement.starts_with('-') {
            continue;
        }
        let (table, rows) = parse_insert(statement, line_number)?;
        statement_count += 1;
        match table.as_str() {
            "CTFOES" => {
                for values in rows {
                    let mut row =
                        record_from_values(values, &models.headers, "CTFOES", line_number)?;
                    normalize_sql_date(
                        &mut row,
                        column(&models.headers, "FS_DFECCRE")?,
                        line_number,
                        "FS_DFECCRE",
                    )?;
                    normalize_sql_date(
                        &mut row,
                        column(&models.headers, "FS_DFECMOD")?,
                        line_number,
                        "FS_DFECMOD",
                    )?;
                    let code = row[models.code].trim().to_owned();
                    if code.is_empty() || !imported_codes.insert(code.clone()) {
                        return Err(format!(
                            "SQL line {line_number}: blank or duplicate CTFOES code {code:?}"
                        )
                        .into());
                    }
                    if let Some(existing) = models
                        .rows
                        .iter()
                        .find(|existing| existing[models.code].trim() == code)
                    {
                        if existing[model_name].trim().is_empty() {
                            return Err(format!(
                                "model {code} exists with a blank name; refusing SQL import"
                            )
                            .into());
                        }
                        models
                            .rows
                            .retain(|existing| existing[models.code].trim() != code);
                        let format_code = formats.code;
                        formats
                            .rows
                            .retain(|existing| existing[format_code].trim() != code);
                        let detail_code = details.code;
                        details
                            .rows
                            .retain(|existing| existing[detail_code].trim() != code);
                    }
                    imported_models.push(row);
                }
            }
            "CTFESC" => {
                for values in rows {
                    imported_formats.push(record_from_values(
                        values,
                        &formats.headers,
                        "CTFESC",
                        line_number,
                    )?);
                }
            }
            "CTFESD" => {
                for values in rows {
                    imported_details.push(record_from_values(
                        values,
                        &details.headers,
                        "CTFESD",
                        line_number,
                    )?);
                }
            }
            _ => {
                return Err(format!("SQL line {line_number}: unsupported table {table}").into());
            }
        }
    }
    if statement_count == 0 {
        return Err("SQL file contains no supported INSERT statements".into());
    }

    let imported_count = imported_models.len();
    models.rows.extend(imported_models);
    formats.rows.extend(imported_formats);
    details.rows.extend(imported_details);
    validate_unique_keys(&models, "CTFOES")?;
    validate_unique_keys(&formats, "CTFESC")?;
    validate_unique_keys(&details, "CTFESD")?;
    write_new_directory(
        output_dir,
        [
            ("CTFOES.csv", write_table(&models)?),
            ("CTFESC.csv", write_table(&formats)?),
            ("CTFESD.csv", write_table(&details)?),
        ],
    )?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["models_imported"])?;
    writer.write_record([imported_count.to_string()])?;
    writer.flush()?;
    Ok(())
}

fn decode_sql(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    if let Some(utf8) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return Ok(std::str::from_utf8(utf8)?.to_owned());
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return Ok(utf8.to_owned());
    }
    Ok(WINDOWS_1252.decode(bytes).0.into_owned())
}

fn parse_insert(
    statement: &str,
    line: usize,
) -> Result<(String, Vec<Vec<String>>), Box<dyn Error>> {
    let statement = statement.trim();
    if !statement
        .get(..12)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("insert into "))
    {
        return Err(format!("SQL line {line}: expected INSERT INTO").into());
    }
    let rest = &statement[12..];
    let table_end = rest
        .find(char::is_whitespace)
        .ok_or_else(|| format!("SQL line {line}: missing VALUES clause"))?;
    let table_token = &rest[..table_end];
    let clause = rest[table_end..].trim_start();
    if !clause
        .get(..6)
        .is_some_and(|keyword| keyword.eq_ignore_ascii_case("values"))
    {
        return Err(format!("SQL line {line}: expected VALUES after table name").into());
    }
    let table = table_token
        .rsplit('.')
        .next()
        .unwrap_or(table_token)
        .trim_matches(|character| matches!(character, '[' | ']' | '"' | '`'))
        .to_ascii_uppercase();
    Ok((table, parse_value_tuples(&clause[6..], line)?))
}

fn parse_value_tuples(input: &str, line: usize) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let characters: Vec<char> = input.chars().collect();
    let mut cursor = 0;
    let mut tuples = Vec::new();
    loop {
        skip_sql_whitespace(&characters, &mut cursor);
        if cursor == characters.len() || characters[cursor] == ';' {
            break;
        }
        if characters[cursor] != '(' {
            return Err(format!("SQL line {line}: expected a VALUES tuple").into());
        }
        cursor += 1;
        let mut values = Vec::new();
        loop {
            skip_sql_whitespace(&characters, &mut cursor);
            let value = parse_sql_value(&characters, &mut cursor, line)?;
            values.push(value);
            skip_sql_whitespace(&characters, &mut cursor);
            match characters.get(cursor) {
                Some(',') => cursor += 1,
                Some(')') => {
                    cursor += 1;
                    break;
                }
                _ => return Err(format!("SQL line {line}: expected ',' or ')' in VALUES").into()),
            }
        }
        tuples.push(values);
        skip_sql_whitespace(&characters, &mut cursor);
        match characters.get(cursor) {
            Some(',') => cursor += 1,
            Some(';') => {
                cursor += 1;
                skip_sql_whitespace(&characters, &mut cursor);
                if cursor != characters.len() {
                    return Err(format!("SQL line {line}: content after ';'").into());
                }
                break;
            }
            None => break,
            _ => return Err(format!("SQL line {line}: unexpected text after VALUES").into()),
        }
    }
    if tuples.is_empty() {
        return Err(format!("SQL line {line}: VALUES clause has no rows").into());
    }
    Ok(tuples)
}

fn parse_sql_value(
    characters: &[char],
    cursor: &mut usize,
    line: usize,
) -> Result<String, Box<dyn Error>> {
    if characters.get(*cursor).is_some_and(|character| {
        matches!(character, 'N' | 'n') && characters.get(*cursor + 1) == Some(&'\'')
    }) {
        *cursor += 1;
    }
    if characters.get(*cursor) == Some(&'\'') {
        *cursor += 1;
        let mut value = String::new();
        loop {
            match characters.get(*cursor) {
                Some('\'') if characters.get(*cursor + 1) == Some(&'\'') => {
                    value.push('\'');
                    *cursor += 2;
                }
                Some('\'') => {
                    *cursor += 1;
                    break;
                }
                Some(character) => {
                    value.push(*character);
                    *cursor += 1;
                }
                None => return Err(format!("SQL line {line}: unterminated string literal").into()),
            }
        }
        return Ok(value);
    }

    let start = *cursor;
    while characters
        .get(*cursor)
        .is_some_and(|character| !matches!(character, ',' | ')'))
    {
        *cursor += 1;
    }
    let value = characters[start..*cursor]
        .iter()
        .collect::<String>()
        .trim()
        .to_owned();
    if value.eq_ignore_ascii_case("NULL") {
        Ok(String::new())
    } else {
        Ok(value)
    }
}

fn skip_sql_whitespace(characters: &[char], cursor: &mut usize) {
    while characters
        .get(*cursor)
        .is_some_and(|character| character.is_whitespace())
    {
        *cursor += 1;
    }
}

fn record_from_values(
    values: Vec<String>,
    headers: &StringRecord,
    table: &str,
    line: usize,
) -> Result<StringRecord, Box<dyn Error>> {
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let expected = headers.len() - usize::from(deleted_column.is_some());
    validate_insert_width(&values, expected, table, line)?;
    let mut record = StringRecord::new();
    let mut values = values.into_iter();
    for index in 0..headers.len() {
        if deleted_column == Some(index) {
            record.push_field("false");
        } else if let Some(value) = values.next() {
            record.push_field(&value);
        } else {
            return Err(format!("SQL line {line}: missing {table} field value").into());
        }
    }
    Ok(record)
}

fn validate_insert_width(
    values: &[String],
    expected: usize,
    table: &str,
    line: usize,
) -> Result<(), Box<dyn Error>> {
    if values.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "SQL line {line}: {table} expects {expected} fields, found {}",
            values.len()
        )
        .into())
    }
}

fn normalize_sql_date(
    row: &mut StringRecord,
    column: usize,
    line: usize,
    field: &str,
) -> Result<(), Box<dyn Error>> {
    let value = row[column].trim();
    if value.is_empty() {
        return Ok(());
    }
    let iso = format_description::parse_borrowed::<3>("[year]-[month]-[day]")?;
    let date = if value.contains('/') {
        let dmy = format_description::parse_borrowed::<3>("[day]/[month]/[year]")?;
        Date::parse(value, &dmy)
    } else {
        Date::parse(value, &iso)
    }
    .map_err(|_| format!("SQL line {line}: invalid {field} date {value:?}"))?;
    let normalized = date.format(&iso)?;
    let mut normalized_row = StringRecord::new();
    for (index, field) in row.iter().enumerate() {
        normalized_row.push_field(if index == column { &normalized } else { field });
    }
    *row = normalized_row;
    Ok(())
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
