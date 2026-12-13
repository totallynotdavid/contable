use crate::vouchers::{column, deleted};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    ffi::OsString,
    io::{self, Write},
    path::Path,
};

const USAGE: &str = "usage: contable ctpbis01 listar ACCOUNTS.csv ACCOUNT_PREFIX|- TYPE|NINGUNO|TODOS | asignar ACCOUNTS.csv ACCOUNT TYPE|NINGUNO | masivo ACCOUNTS.csv ACCOUNT_PREFIX|- CURRENT_TYPE|NINGUNO|TODOS NEW_TYPE|NINGUNO";
const GOODS_SERVICES_TYPE: &str = "goods_services_type";
const LEGACY_GOODS_SERVICES_TYPE: &str = "legacy_PVGLODET";

struct Chart {
    headers: Vec<String>,
    rows: Vec<csv::StringRecord>,
    code: usize,
    name: usize,
    kind: usize,
    goods_services_type: Option<usize>,
    deleted: Option<usize>,
}

impl Chart {
    fn ensure_goods_services_type(&mut self) {
        if self.goods_services_type.is_some() {
            return;
        }
        let index = self.headers.len();
        self.headers.push(GOODS_SERVICES_TYPE.to_owned());
        for row in &mut self.rows {
            let mut fields: Vec<String> = row.iter().map(str::to_owned).collect();
            fields.push(String::new());
            *row = csv::StringRecord::from(fields);
        }
        self.goods_services_type = Some(index);
    }
}

enum TypeFilter {
    Any,
    Exact(String),
}

pub fn ejecutar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(2).and_then(|value| value.to_str()) {
        Some("listar") if args.len() == 6 => listar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        Some("asignar") if args.len() == 6 => asignar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        Some("masivo") if args.len() == 7 => asignar_masivo(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

pub fn listar(
    path: &Path,
    account_prefix: &str,
    type_filter: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let chart = read_chart(path)?;
    let prefix = selected_prefix(account_prefix);
    let filter = parse_filter(type_filter)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["code", "name", GOODS_SERVICES_TYPE])?;
    for row in &chart.rows {
        if is_deleted(row, chart.deleted)? {
            continue;
        }
        let code = &row[chart.code];
        let value = chart
            .goods_services_type
            .map(|index| row[index].trim())
            .unwrap_or_default();
        if prefix.is_some_and(|prefix| !code.starts_with(prefix)) || !filter.matches(value) {
            continue;
        }
        writer.write_record([code, &row[chart.name], value])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn asignar(
    path: &Path,
    account: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if account.is_empty() {
        return Err("account code is required".into());
    }
    let value = parse_value(value)?;
    let mut chart = read_chart(path)?;
    chart.ensure_goods_services_type();
    let code_column = chart.code;
    let kind_column = chart.kind;
    let type_column = chart.goods_services_type.unwrap();
    let deleted_column = chart.deleted;
    let mut found = false;
    for row in &mut chart.rows {
        if &row[code_column] != account || is_deleted(row, deleted_column)? {
            continue;
        }
        if row[kind_column].trim() == "X" {
            return Err("title accounts cannot have a goods/services type".into());
        }
        set_field(row, type_column, &value);
        found = true;
        break;
    }
    if !found {
        return Err(format!("unknown active account {account}").into());
    }
    write_chart(&chart, out)
}

pub fn asignar_masivo(
    path: &Path,
    account_prefix: &str,
    current_type: &str,
    new_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prefix = selected_prefix(account_prefix);
    let filter = parse_filter(current_type)?;
    let new_type = parse_value(new_type)?;
    let mut chart = read_chart(path)?;
    chart.ensure_goods_services_type();
    let type_column = chart.goods_services_type.unwrap();
    let code_column = chart.code;
    let kind_column = chart.kind;
    let deleted_column = chart.deleted;
    let mut updated = 0;
    for row in &mut chart.rows {
        if is_deleted(row, deleted_column)?
            || row[kind_column].trim() == "X"
            || prefix.is_some_and(|prefix| !row[code_column].starts_with(prefix))
            || !filter.matches(row[type_column].trim())
        {
            continue;
        }
        set_field(row, type_column, &new_type);
        updated += 1;
    }
    if updated == 0 {
        return Err("no active analytical accounts matched the filters".into());
    }
    write_chart(&chart, out)
}

impl TypeFilter {
    fn matches(&self, value: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Exact(expected) => value == expected,
        }
    }
}

fn parse_filter(value: &str) -> Result<TypeFilter, Box<dyn Error>> {
    if value == "TODOS" {
        return Ok(TypeFilter::Any);
    }
    Ok(TypeFilter::Exact(parse_value(value)?))
}

fn parse_value(value: &str) -> Result<String, Box<dyn Error>> {
    if value == "NINGUNO" {
        return Ok(String::new());
    }
    if !matches!(value, "1" | "2" | "3" | "4" | "5") {
        return Err("goods/services type must be 1 through 5 or NINGUNO".into());
    }
    Ok(value.to_owned())
}

fn selected_prefix(value: &str) -> Option<&str> {
    (value != "-").then_some(value)
}

fn read_chart(path: &Path) -> Result<Chart, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let original_headers = reader.headers()?.clone();
    let mut headers: Vec<String> = original_headers.iter().map(str::to_owned).collect();
    let mut unique = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique.insert(header.clone()))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&original_headers, "code")?;
    let name = column(&original_headers, "name")?;
    let _kind = column(&original_headers, "type")?;
    let native_type = original_headers
        .iter()
        .position(|header| header == GOODS_SERVICES_TYPE);
    let legacy_type = original_headers
        .iter()
        .position(|header| header == LEGACY_GOODS_SERVICES_TYPE);
    let mut rows = Vec::new();
    let mut seen_codes = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != original_headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if !seen_codes.insert(row[code].to_owned()) {
            return Err(format!("row {row_number}: duplicate account {}", &row[code]).into());
        }
        rows.push(row);
    }

    normalize_goods_services_type(&mut headers, &mut rows, native_type, legacy_type)?;
    let code = headers.iter().position(|header| header == "code").unwrap();
    let name = headers.iter().position(|header| header == "name").unwrap();
    let kind = headers.iter().position(|header| header == "type").unwrap();
    let goods_services_type = headers
        .iter()
        .position(|header| header == GOODS_SERVICES_TYPE);
    let deleted = headers.iter().position(|header| header == "_deleted");
    Ok(Chart {
        headers,
        rows,
        code,
        name,
        kind,
        goods_services_type,
        deleted,
    })
}

pub(crate) fn load_goods_services_defaults(
    path: &Path,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let chart = read_chart(path)?;
    let mut defaults = HashMap::new();
    for (index, row) in chart.rows.iter().enumerate() {
        if is_deleted(row, chart.deleted)? || row[chart.kind].trim() == "X" {
            continue;
        }
        let Some(column) = chart.goods_services_type else {
            continue;
        };
        let value = row[column].trim();
        if value.is_empty() {
            continue;
        }
        if !matches!(value, "1" | "2" | "3" | "4" | "5") {
            return Err(format!(
                "account row {} has an invalid goods/services type",
                index + 2
            )
            .into());
        }
        defaults.insert(row[chart.code].trim().to_owned(), value.to_owned());
    }
    Ok(defaults)
}

fn normalize_goods_services_type(
    headers: &mut Vec<String>,
    rows: &mut [csv::StringRecord],
    native_type: Option<usize>,
    legacy_type: Option<usize>,
) -> Result<(), Box<dyn Error>> {
    match (native_type, legacy_type) {
        (Some(native), Some(legacy)) => {
            for (index, row) in rows.iter_mut().enumerate() {
                if !row[native].is_empty() && !row[legacy].is_empty() && row[native] != row[legacy]
                {
                    return Err(format!(
                        "row {}: goods_services_type conflicts with legacy_PVGLODET",
                        index + 2
                    )
                    .into());
                }
                if row[native].is_empty() {
                    let legacy_value = row[legacy].to_owned();
                    set_field(row, native, &legacy_value);
                }
                let mut fields: Vec<String> = row.iter().map(str::to_owned).collect();
                fields.remove(legacy);
                *row = csv::StringRecord::from(fields);
            }
            headers.remove(legacy);
        }
        (Some(_), None) => {}
        (None, Some(legacy)) => headers[legacy] = GOODS_SERVICES_TYPE.to_owned(),
        (None, None) => {}
    }
    Ok(())
}

fn set_field(row: &mut csv::StringRecord, index: usize, value: &str) {
    let mut fields: Vec<String> = row.iter().map(str::to_owned).collect();
    fields[index] = value.to_owned();
    *row = csv::StringRecord::from(fields);
}

fn is_deleted(row: &csv::StringRecord, index: Option<usize>) -> Result<bool, Box<dyn Error>> {
    match index {
        Some(index) => deleted(&row[index]),
        None => Ok(false),
    }
}

fn write_chart(chart: &Chart, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&chart.headers)?;
    for row in &chart.rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
