use std::{collections::BTreeMap, error::Error, path::Path};

use csv::ReaderBuilder;

use crate::vouchers::column;

#[derive(Clone, Default)]
pub(crate) struct Adjunto {
    pub(crate) tipo: String,
    pub(crate) numero: String,
    pub(crate) archivo_hex: Option<String>,
}

#[derive(Default)]
pub(crate) struct PorComprobante {
    pub(crate) xml: Vec<Adjunto>,
    pub(crate) pdf: Vec<Adjunto>,
}

pub(crate) type Indice = BTreeMap<(String, String), PorComprobante>;

pub(crate) fn index(path: &Path) -> Result<Indice, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "UV_CSUBDIA")?;
    let voucher = column(&headers, "UV_CCOMPRO")?;
    let attachment_type = column(&headers, "UV_CIMATDO")?;
    let attachment_number = column(&headers, "UV_CIMANDO")?;
    let blob = headers
        .iter()
        .position(|header| header == "UV_BARCHIVO_HEX")
        .or_else(|| headers.iter().position(|header| header == "UV_BARCHIVO"))
        .ok_or("UTFREC is missing required column UV_BARCHIVO_HEX or UV_BARCHIVO")?;

    let mut attachments = Indice::new();
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("UTFREC row {row_number} has the wrong number of fields").into());
        }
        let kind = record[attachment_type].trim();
        if !matches!(kind, "XML" | "PDF") {
            continue;
        }
        let key = (
            record[subjournal].trim().to_owned(),
            record[voucher].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("UTFREC row {row_number} has an empty voucher key").into());
        }
        let encoded = record[blob].trim();
        let archivo_hex = if encoded.is_empty() {
            None
        } else {
            let normalized = normalize_hex(encoded)
                .map_err(|error| format!("UTFREC row {row_number}: {error}"))?;
            Some(normalized)
        };
        let attachment = Adjunto {
            tipo: kind.to_owned(),
            numero: record[attachment_number].trim().to_owned(),
            archivo_hex,
        };
        let voucher_attachments = attachments.entry(key).or_default();
        match kind {
            "XML" => voucher_attachments.xml.push(attachment),
            "PDF" => voucher_attachments.pdf.push(attachment),
            _ => unreachable!("attachment type was filtered above"),
        }
    }
    Ok(attachments)
}

fn normalize_hex(value: &str) -> Result<String, Box<dyn Error>> {
    let digits = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    if digits.len() % 2 != 0 {
        return Err("UV_BARCHIVO must contain an even number of hexadecimal digits".into());
    }
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("UV_BARCHIVO must be hexadecimal or blank for SQL NULL".into());
    }
    Ok(format!("0x{}", digits.to_ascii_uppercase()))
}
