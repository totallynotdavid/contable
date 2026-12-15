use super::tipo_cambio;
pub use super::tipo_cambio::{agregar, consultar, crear, eliminar, emitir, modificar};
use csv::{ReaderBuilder, Writer};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

fn column(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("CTCAMB export is missing column {name}").into())
}

fn parse_deleted(value: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid _deleted value".into()),
    }
}

fn rate_date(value: &str, century_prefix: &str) -> Result<String, Box<dyn Error>> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("XFECCAM must contain six digits in YYMMDD order".into());
    }
    let date = format!(
        "{century_prefix}{}-{}-{}",
        &value[0..2],
        &value[2..4],
        &value[4..6]
    );
    if !crate::contabilidad::comprobantes::valid_date(&date) {
        return Err(format!("invalid XFECCAM date {value}").into());
    }
    Ok(date)
}

pub fn importar(path: &Path, century_prefix: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    if century_prefix.len() != 2 || !century_prefix.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("century prefix must be two digits, such as 19 or 20".into());
    }

    let mut reader = ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("CTCAMB export has empty or duplicate columns".into());
    }
    let deleted = column(&headers, "_deleted")?;
    let currency = column(&headers, "XCODMON")?;
    let date = column(&headers, "XFECCAM")?;
    let buy = column(&headers, "XMEIMP")?;
    let sell = column(&headers, "XMEIMP2")?;
    let mut seen = HashSet::new();
    let mut values = Vec::new();

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        if parse_deleted(&row[deleted]).map_err(|error| format!("row {row_number}: {error}"))? {
            continue;
        }

        let currency = row[currency].trim();
        let date = rate_date(row[date].trim(), century_prefix)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let buy = row[buy].trim();
        let sell = row[sell].trim();
        tipo_cambio::validate(&date, currency, buy, sell)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if !seen.insert((date.clone(), currency.to_owned())) {
            return Err(
                format!("row {row_number}: duplicate exchange rate date and currency").into(),
            );
        }
        values.push((date, currency.to_owned(), buy.to_owned(), sell.to_owned()));
    }

    let mut writer = Writer::from_writer(out);
    writer.write_record(["date", "currency", "buy", "sell"])?;
    for (date, currency, buy, sell) in values {
        writer.write_record([date, currency, buy, sell])?;
    }
    writer.flush()?;
    Ok(())
}
