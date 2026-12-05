use crate::{
    contabilidad::comprobantes::valid_date,
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 6] = [
    "source_table",
    "program",
    "payment_method",
    "module",
    "created_by",
    "created_date",
];
const METHOD_HEADERS: [&str; 2] = ["code", "name"];

type Key = (String, String, String, String);
type PaymentPrograms = BTreeMap<Key, [String; 6]>;

fn valid_code(value: &str, label: &str, max_bytes: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty()
        || value.len() > max_bytes
        || value.trim() != value
        || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{label} must contain one to {max_bytes} bytes without surrounding whitespace"
        )
        .into());
    }
    Ok(())
}

fn source_table(value: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(value, "PGP01" | "PGP02") {
        return Err("source table must be PGP01 or PGP02".into());
    }
    Ok(())
}

fn key(row: &[String; 6]) -> Key {
    (
        row[0].clone(),
        row[3].clone(),
        row[1].clone(),
        row[2].clone(),
    )
}

fn parse_settings(data: &[u8]) -> Result<PaymentPrograms, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("payment program columns must be {}", HEADERS.join(",")).into());
    }

    let mut settings = PaymentPrograms::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != HEADERS.len() {
            return Err(format!("row {}: expected six payment program fields", index + 2).into());
        }
        let row: [String; 6] = std::array::from_fn(|column| record[column].trim_end().to_owned());
        let row_number = index + 2;
        source_table(&row[0]).map_err(|error| format!("row {row_number}: {error}"))?;
        valid_code(&row[1], "program", 10).map_err(|error| format!("row {row_number}: {error}"))?;
        valid_code(&row[2], "payment method", 8)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if row[3].len() > 2 || row[3].chars().any(char::is_control) {
            return Err(format!("row {row_number}: module must contain at most two bytes").into());
        }
        if row[4].len() > 5 || row[4].chars().any(char::is_control) {
            return Err(
                format!("row {row_number}: created_by must contain at most five bytes").into(),
            );
        }
        if !row[5].is_empty() && !valid_date(&row[5]) {
            return Err(format!("row {row_number}: invalid created_date").into());
        }
        if settings.insert(key(&row), row).is_some() {
            return Err(format!("row {row_number}: duplicate program payment method").into());
        }
    }
    Ok(settings)
}

fn parse_methods(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(METHOD_HEADERS) {
        return Err("payment method columns must be code,name".into());
    }

    let mut methods = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != METHOD_HEADERS.len() {
            return Err(format!("row {}: expected two payment method fields", index + 2).into());
        }
        let code = record[0].trim_end().to_owned();
        let name = record[1].trim_end().to_owned();
        valid_code(&code, "payment method", 8)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if name.trim().is_empty() {
            return Err(format!("row {}: payment method name is required", index + 2).into());
        }
        if methods.insert(code.clone(), name).is_some() {
            return Err(format!("row {}: duplicate payment method {code}", index + 2).into());
        }
    }
    Ok(methods)
}

pub(crate) fn validar_comprobante(
    voucher: &[u8],
    settings_data: &[u8],
    methods_data: &[u8],
    table: &str,
    module: &str,
    program: &str,
) -> Result<(), Box<dyn Error>> {
    source_table(table)?;
    if !matches!(module, "SP" | "CO") {
        return Err("module must be SP or CO".into());
    }
    valid_code(program, "program", 10)?;

    let settings = parse_settings(settings_data)?;
    let methods = parse_methods(methods_data)?;
    let allowed: HashSet<_> = settings
        .values()
        .filter(|row| row[0] == table && row[3] == module && row[1] == program)
        .filter(|row| methods.contains_key(&row[2]))
        .map(|row| row[2].clone())
        .collect();

    let mut reader = csv::Reader::from_reader(voucher);
    let headers = reader.headers()?.clone();
    let Some(payment_method) = headers.iter().position(|header| header == "payment_method") else {
        return Ok(());
    };
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let code = &record[payment_method];
        if code.is_empty() {
            continue;
        }
        if !methods.contains_key(code) {
            return Err(
                format!("row {}: unknown Table 51 payment method {code}", index + 2).into(),
            );
        }
        // The legacy form falls back to its complete Table 51 list when the
        // program-specific list is empty.
        if !allowed.is_empty() && !allowed.contains(code) {
            return Err(format!(
                "row {}: payment method {code} is not enabled for {table}/{module}/{program}",
                index + 2
            )
            .into());
        }
    }
    Ok(())
}

fn write(settings: PaymentPrograms, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in settings.into_values() {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar_metodos(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut methods = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[is_deleted])? || record.get(table) != Some("51") {
            continue;
        }
        let code = record[code].trim_end().to_owned();
        let name = record[description].trim_end().to_owned();
        valid_code(&code, "payment method", 8)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        if name.trim().is_empty() {
            return Err(format!("row {}: payment method name is required", index + 2).into());
        }
        if methods.insert(code.clone(), name).is_some() {
            return Err(format!("row {}: duplicate payment method {code}", index + 2).into());
        }
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(METHOD_HEADERS)?;
    for (code, name) in methods {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar(path: &Path, table: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    source_table(table)?;
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let mapped = [
        column(&headers, "CP_CPROGRA")?,
        column(&headers, "CP_CMEDPAG")?,
        column(&headers, "CP_CUSUCRE")?,
        column(&headers, "CP_DFECCRE")?,
        column(&headers, "CP_CMODULO")?,
    ];

    let mut settings = PaymentPrograms::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[is_deleted])? {
            continue;
        }
        let row = [
            table.to_owned(),
            record[mapped[0]].trim_end().to_owned(),
            record[mapped[1]].trim_end().to_owned(),
            record[mapped[4]].trim_end().to_owned(),
            record[mapped[2]].trim_end().to_owned(),
            record[mapped[3]].trim_end().to_owned(),
        ];
        let row_number = index + 2;
        valid_code(&row[1], "program", 10).map_err(|error| format!("row {row_number}: {error}"))?;
        valid_code(&row[2], "payment method", 8)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if row[3].len() > 2 || row[4].len() > 5 || row[3].chars().any(char::is_control) {
            return Err(format!("row {row_number}: invalid payment program metadata").into());
        }
        if !row[5].is_empty() && !valid_date(&row[5]) {
            return Err(format!("row {row_number}: invalid created date").into());
        }
        if settings.insert(key(&row), row).is_some() {
            return Err(format!("row {row_number}: duplicate program payment method").into());
        }
    }
    write(settings, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let settings = parse_settings(&fs::read(path)?)?;
    let query = query.to_lowercase();
    let filtered = settings.into_values().filter(|row| {
        query.is_empty()
            || row
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
    });
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in filtered {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn configurar(
    path: &Path,
    methods_path: &Path,
    table: &str,
    module: &str,
    program: &str,
    created_by: &str,
    created_date: &str,
    selection_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    source_table(table)?;
    if !matches!(module, "SP" | "CO") {
        return Err("module must be SP or CO".into());
    }
    valid_code(program, "program", 10)?;
    valid_code(created_by, "created_by", 5)?;
    if !valid_date(created_date) {
        return Err("invalid created_date".into());
    }

    let methods = parse_methods(&fs::read(methods_path)?)?;
    let mut selection_reader = csv::Reader::from_path(selection_path)?;
    if selection_reader.headers()?.iter().ne(["code"]) {
        return Err("payment selection columns must be code".into());
    }
    let mut selected = BTreeMap::new();
    for (index, record) in selection_reader.records().enumerate() {
        let record = record?;
        if record.len() != 1 {
            return Err(format!("row {}: expected one payment method code", index + 2).into());
        }
        let code = record[0].to_owned();
        if !methods.contains_key(&code) {
            return Err(format!("row {}: unknown payment method {code}", index + 2).into());
        }
        if selected.insert(code.clone(), ()).is_some() {
            return Err(format!("row {}: duplicate payment method {code}", index + 2).into());
        }
    }

    let mut settings = parse_settings(&fs::read(path)?)?;
    settings.retain(|(source, existing_module, existing_program, _), _| {
        source != table || existing_module != module || existing_program != program
    });
    for method in selected.into_keys() {
        let row = [
            table.to_owned(),
            program.to_owned(),
            method,
            module.to_owned(),
            created_by.to_owned(),
            created_date.to_owned(),
        ];
        settings.insert(key(&row), row);
    }
    write(settings, out)
}
