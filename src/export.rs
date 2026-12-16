use std::{error::Error, fs, io::Write, path::Path};
use yore::code_pages::{CP850, CP1252};

use crate::raw::fields;

pub fn export(path: &Path, encoding: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    if !matches!(encoding, "cp1252" | "cp850") {
        return Err("encoding must be cp1252 or cp850".into());
    }
    let data = fs::read(path)?;
    let schema = fields(&data)?;
    let header = u16::from_le_bytes([data[8], data[9]]) as usize;
    let record_len = u16::from_le_bytes([data[10], data[11]]) as usize;
    let count = u32::from_le_bytes(data[4..8].try_into()?) as usize;
    let end = count
        .checked_mul(record_len)
        .and_then(|n| header.checked_add(n))
        .ok_or("record count overflow")?;
    if end > data.len() {
        return Err("truncated DBF records".into());
    }
    if schema
        .iter()
        .any(|(_, kind, _, _)| !matches!(kind, 'C' | 'N' | 'D' | 'M'))
    {
        return Err("unsupported field type".into());
    }
    let memo = if schema.iter().any(|(_, kind, _, _)| *kind == 'M') {
        if data[0] != 0x83 {
            return Err("unsupported memo format".into());
        }
        Some(read_memo(path)?)
    } else {
        None
    };
    let mut writer = csv::Writer::from_writer(out);
    let mut headings = vec!["_deleted".to_owned()];
    headings.extend(schema.iter().map(|f| f.0.clone()));
    writer.write_record(headings)?;
    for (index, record) in data[header..end].chunks_exact(record_len).enumerate() {
        let deleted = match record[0] {
            b' ' => "false",
            b'*' => "true",
            _ => return Err(format!("record {} has invalid deletion marker", index + 1).into()),
        };
        let mut row = vec![deleted.to_owned()];
        let mut offset = 1;
        for (_, kind, size, _) in &schema {
            let raw = &record[offset..offset + *size as usize];
            offset += *size as usize;
            let bytes = if *kind == 'M' {
                memo_value(raw, memo.as_deref().unwrap())?
            } else {
                raw
            };
            let trimmed = if *kind == 'C' {
                bytes.trim_ascii_end()
            } else if *kind == 'M' {
                bytes
            } else {
                bytes.trim_ascii()
            };
            let text = match encoding {
                "cp1252" => CP1252.decode(trimmed),
                "cp850" => CP850.decode(trimmed),
                _ => unreachable!(),
            };
            row.push(text.into_owned());
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn memo_value<'a>(pointer: &[u8], memo: &'a [u8]) -> Result<&'a [u8], Box<dyn Error>> {
    let pointer = std::str::from_utf8(pointer)?.trim_matches([' ', '\0']);
    if pointer.is_empty() || pointer == "0" {
        return Ok(&[]);
    }
    let block: usize = pointer.parse()?;
    let offset = block.checked_mul(512).ok_or("memo offset overflow")?;
    let bytes = memo.get(offset..).ok_or("memo pointer outside DBT")?;
    let end = bytes
        .iter()
        .position(|b| *b == 0x1a)
        .ok_or("unterminated memo")?;
    Ok(&bytes[..end])
}

pub fn read_memo(path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    let stem = path
        .file_stem()
        .ok_or("missing table name")?
        .to_string_lossy();
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut matches = Vec::new();
    for entry in fs::read_dir(dir)? {
        let candidate = entry?.path();
        if candidate
            .file_stem()
            .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(&stem))
            && candidate
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("dbt"))
        {
            matches.push(candidate);
        }
    }
    if matches.len() != 1 {
        return Err("expected exactly one matching DBT memo file".into());
    }
    Ok(fs::read(&matches[0])?)
}
