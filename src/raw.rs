use std::{error::Error, fmt::Write as _, fs, io::Write, path::Path};

pub fn export(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let data = fs::read(path)?;
    let schema = crate::fields(&data)?;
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
    let memo = if schema.iter().any(|f| f.1 == 'M') {
        Some(crate::export::read_memo(path)?)
    } else {
        None
    };
    let mut csv = csv::Writer::from_writer(out);
    csv.write_record(["part", "ordinal", "hex"])?;
    row(&mut csv, "header", "", &data[..header])?;
    for (index, record) in data[header..end].chunks_exact(record_len).enumerate() {
        row(&mut csv, "record", &(index + 1).to_string(), record)?;
    }
    row(&mut csv, "trailer", "", &data[end..])?;
    if let Some(memo) = memo {
        row(&mut csv, "memo", "", &memo)?;
    }
    csv.flush()?;
    Ok(())
}

fn row(
    out: &mut csv::Writer<impl Write>,
    part: &str,
    ordinal: &str,
    bytes: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(hex, "{byte:02x}")?;
    }
    out.write_record([part, ordinal, &hex])?;
    Ok(())
}
