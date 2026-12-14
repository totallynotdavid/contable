use std::{collections::BTreeMap, error::Error, fs::File, io::Write, path::Path};

use csv::{Reader, ReaderBuilder, StringRecord, Writer};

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

struct Tabla {
    headers: StringRecord,
    subjournal: usize,
    voucher: usize,
    attachment_type: usize,
    attachment_number: usize,
    blob: usize,
}

impl Tabla {
    fn abrir(path: &Path) -> Result<(Reader<File>, Self), Box<dyn Error>> {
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
        Ok((
            reader,
            Self {
                headers,
                subjournal,
                voucher,
                attachment_type,
                attachment_number,
                blob,
            },
        ))
    }

    fn validate(&self, row: &StringRecord, row_number: usize) -> Result<(), Box<dyn Error>> {
        if row.len() != self.headers.len() {
            return Err(format!("UTFREC row {row_number} has the wrong number of fields").into());
        }
        if !matches!(row[self.attachment_type].trim(), "XML" | "PDF") {
            return Ok(());
        }
        if row[self.subjournal].trim().is_empty() || row[self.voucher].trim().is_empty() {
            return Err(format!("UTFREC row {row_number} has an empty attachment key").into());
        }
        if !row[self.blob].trim().is_empty() {
            normalize_hex(row[self.blob].trim())
                .map_err(|error| format!("UTFREC row {row_number}: {error}"))?;
        }
        Ok(())
    }

    fn matches(
        &self,
        row: &StringRecord,
        kind: &str,
        subjournal: &str,
        voucher: &str,
        number: &str,
    ) -> bool {
        row[self.attachment_type].trim() == kind
            && row[self.subjournal].trim() == subjournal
            && row[self.voucher].trim() == voucher
            && row[self.attachment_number].trim() == number
    }
}

pub(crate) fn index(path: &Path) -> Result<Indice, Box<dyn Error>> {
    let (mut reader, table) = Tabla::abrir(path)?;
    let mut attachments = Indice::new();
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = record?;
        table.validate(&row, row_number)?;
        let kind = row[table.attachment_type].trim();
        if !matches!(kind, "XML" | "PDF") {
            continue;
        }
        let key = (
            row[table.subjournal].trim().to_owned(),
            row[table.voucher].trim().to_owned(),
        );
        let encoded = row[table.blob].trim();
        let archivo_hex = if encoded.is_empty() {
            None
        } else {
            Some(normalize_hex(encoded)?)
        };
        let attachment = Adjunto {
            tipo: kind.to_owned(),
            numero: row[table.attachment_number].trim().to_owned(),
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

pub(crate) fn extraer(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = attachment_type(kind)?;
    validate_key(subjournal, voucher)?;
    let (table, row) = matching_record(path, kind, subjournal, voucher, number)?;
    let encoded = row[table.blob].trim();
    if encoded.is_empty() {
        return Err(format!("UTFREC {kind} attachment has a NULL BLOB").into());
    }
    let bytes = decode_hex(encoded)?;
    crate::contabilidad::comprobantes::write_new_files(&[(output, &bytes)], &[path])?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "attachment_type",
        "subjournal",
        "voucher",
        "attachment_number",
        "output_file",
        "bytes",
        "parity",
    ])?;
    writer.write_record([
        kind,
        subjournal,
        voucher,
        number,
        &output.display().to_string(),
        &bytes.len().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn eliminar(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = attachment_type(kind)?;
    validate_key(subjournal, voucher)?;
    let mut removed = false;
    crate::contabilidad::comprobantes::write_new_file_with(output, &[path], |file| {
        let (mut reader, table) = Tabla::abrir(path)?;
        let mut writer = Writer::from_writer(file);
        writer.write_record(table.headers.iter())?;
        for (index, record) in reader.records().enumerate() {
            let row_number = index + 2;
            let row = record?;
            table.validate(&row, row_number)?;
            if table.matches(&row, kind, subjournal, voucher, number) {
                if removed {
                    return Err(format!(
                        "UTFREC has duplicate {kind} attachment key {subjournal}/{voucher}/{number}"
                    )
                    .into());
                }
                removed = true;
                continue;
            }
            writer.write_record(row.iter())?;
        }
        if !removed {
            return Err(
                format!("UTFREC has no {kind} attachment {subjournal}/{voucher}/{number}").into(),
            );
        }
        writer.flush()?;
        Ok(())
    })?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "attachment_type",
        "subjournal",
        "voucher",
        "attachment_number",
        "output_catalog",
        "parity",
    ])?;
    writer.write_record([
        kind,
        subjournal,
        voucher,
        number,
        &output.display().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

fn matching_record(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
) -> Result<(Tabla, StringRecord), Box<dyn Error>> {
    let (mut reader, table) = Tabla::abrir(path)?;
    let mut selected = None;
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = record?;
        table.validate(&row, row_number)?;
        if table.matches(&row, kind, subjournal, voucher, number) {
            if selected.is_some() {
                return Err(format!(
                    "UTFREC has duplicate {kind} attachment key {subjournal}/{voucher}/{number}"
                )
                .into());
            }
            selected = Some(row);
        }
    }
    let row = selected.ok_or_else(|| {
        format!("UTFREC has no {kind} attachment {subjournal}/{voucher}/{number}")
    })?;
    Ok((table, row))
}

fn attachment_type(value: &str) -> Result<&str, Box<dyn Error>> {
    match value {
        "XML" | "PDF" => Ok(value),
        _ => Err("attachment type must be XML or PDF".into()),
    }
}

fn validate_key(subjournal: &str, voucher: &str) -> Result<(), Box<dyn Error>> {
    if subjournal.trim().is_empty() || voucher.trim().is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    Ok(())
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

fn decode_hex(value: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let normalized = normalize_hex(value)?;
    let digits = normalized
        .strip_prefix("0x")
        .expect("prefix was normalized");
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.as_bytes().chunks_exact(2) {
        let high = hex_digit(pair[0]).expect("normalized hex digit");
        let low = hex_digit(pair[1]).expect("normalized hex digit");
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}
