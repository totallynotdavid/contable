use crate::contabilidad::ctrgnd01;
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

type Key = (String, String, String, String);
type Records = BTreeMap<Key, Vec<String>>;

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&Records::new(), out)
}

pub(crate) fn rows_for_month(
    path: &Path,
    current_month: &str,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    Ok(read(path)?
        .into_values()
        .filter(|row| row[ctrgnd01::field("ND_CPERIOD")] == current_period)
        .collect())
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(ctrgnd01::headers())?;
    writer.write_record(std::iter::repeat_n("", ctrgnd01::COLUMNS.len()))?;
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, current_month: &str, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    let selected = read(path)?
        .into_iter()
        .filter(|(_, row)| row[ctrgnd01::field("ND_CPERIOD")] == current_period)
        .collect();
    write(&selected, &mut out)
}

pub fn consultar(
    path: &Path,
    current_month: &str,
    original_period: &str,
    original_voucher: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    let key = (
        original_period.to_owned(),
        original_voucher.to_owned(),
        document_type.to_owned(),
        document_number.to_owned(),
    );
    let records = read(path)?;
    let row = records
        .get(&key)
        .filter(|row| row[ctrgnd01::field("ND_CPERIOD")] == current_period)
        .ok_or("additional non-domiciled purchase record not found")?;
    write(&Records::from([(key, row.clone())]), out)
}

pub fn agregar(
    path: &Path,
    entry_path: &Path,
    current_month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    validate_addition(&row, &current_period, 2)?;
    let key = key(&row);
    if records.contains_key(&key) {
        return Err("additional non-domiciled purchase record already exists".into());
    }
    records.insert(key, row);
    write(&records, out)
}

pub fn modificar(
    path: &Path,
    entry_path: &Path,
    current_month: &str,
    original_period: &str,
    original_voucher: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    let selection = (
        original_period.to_owned(),
        original_voucher.to_owned(),
        document_type.to_owned(),
        document_number.to_owned(),
    );
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    validate_addition(&row, &current_period, 2)?;
    if key(&row) != selection {
        return Err("replacement row must keep the selected original document key".into());
    }
    let old_row = records
        .get(&selection)
        .ok_or("additional non-domiciled purchase record not found")?;
    if old_row[ctrgnd01::field("ND_CPERIOD")] != current_period {
        return Err("only records in the current reporting month can be modified".into());
    }
    records.insert(selection, row);
    write(&records, out)
}

pub fn eliminar(
    path: &Path,
    current_month: &str,
    original_period: &str,
    original_voucher: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let current_period = period_for_month(current_month)?;
    let selection = (
        original_period.to_owned(),
        original_voucher.to_owned(),
        document_type.to_owned(),
        document_number.to_owned(),
    );
    let mut records = read(path)?;
    let row = records
        .get(&selection)
        .ok_or("additional non-domiciled purchase record not found")?;
    if row[ctrgnd01::field("ND_CPERIOD")] != current_period {
        return Err("only records in the current reporting month can be deleted".into());
    }
    records.remove(&selection);
    write(&records, out)
}

fn read(path: &Path) -> Result<Records, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(ctrgnd01::headers()) {
        return Err(format!(
            "CTLIBC82 columns must be {}",
            ctrgnd01::headers().collect::<Vec<_>>().join(",")
        )
        .into());
    }
    let mut records = Records::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?.iter().map(str::to_owned).collect::<Vec<_>>();
        let line = index + 2;
        let reporting_period = row
            .get(ctrgnd01::field("ND_CPERIOD"))
            .ok_or_else(|| format!("row {line}: CTLIBC82 row has the wrong number of fields"))?
            .clone();
        validate_addition(&row, &reporting_period, line)?;
        let record_key = key(&row);
        if records.insert(record_key, row).is_some() {
            return Err(format!("row {line}: duplicate CTLIBC82 original document key").into());
        }
    }
    Ok(records)
}

fn read_entry(path: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(ctrgnd01::headers()) {
        return Err("entry columns must match the CTLIBC82 schema".into());
    }
    let rows = reader
        .records()
        .map(|record| record.map(|row| row.iter().map(str::to_owned).collect::<Vec<_>>()))
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("entry CSV must contain exactly one CTLIBC82 record".into());
    }
    Ok(rows.into_iter().next().expect("one row was checked"))
}

fn validate_addition(
    row: &[String],
    current_period: &str,
    line: usize,
) -> Result<(), Box<dyn Error>> {
    ctrgnd01::validate_row(row, line)?;
    let reporting_period = &row[ctrgnd01::field("ND_CPERIOD")];
    validate_ple_period(reporting_period, "ND_CPERIOD", line)?;
    if reporting_period != current_period {
        return Err(format!(
            "row {line}: ND_CPERIOD must match the selected current reporting month"
        )
        .into());
    }

    let original_period = &row[ctrgnd01::field("ND_CPERIOP")];
    validate_ple_period(original_period, "ND_CPERIOP", line)?;
    if original_period >= reporting_period {
        return Err(
            format!("row {line}: ND_CPERIOP must precede the current reporting month").into(),
        );
    }
    if row[ctrgnd01::field("ND_CNUMUNI")].is_empty() {
        return Err(format!("row {line}: ND_CNUMUNI is required").into());
    }
    if row[ctrgnd01::field("ND_CESTADO")] != "9" {
        return Err(format!("row {line}: CTLIBC82 records must use state 9").into());
    }
    Ok(())
}

fn validate_ple_period(value: &str, field: &str, line: usize) -> Result<(), Box<dyn Error>> {
    if value.len() != 8
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || !value.ends_with("00")
        || !crate::contabilidad::comprobantes::valid_date(&format!(
            "{}-{}-01",
            &value[..4],
            &value[4..6]
        ))
    {
        return Err(format!("row {line}: {field} must use YYYYMM00 with a valid month").into());
    }
    Ok(())
}

fn period_for_month(month: &str) -> Result<String, Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month[..4].bytes().all(|byte| byte.is_ascii_digit())
        || !month[5..].bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&month[5..].parse::<u8>().unwrap_or_default())
    {
        return Err("month must use YYYY-MM".into());
    }
    Ok(format!("{}{}00", &month[..4], &month[5..]))
}

fn key(row: &[String]) -> Key {
    (
        row[ctrgnd01::field("ND_CPERIOP")].clone(),
        row[ctrgnd01::field("ND_CNUMUNI")].clone(),
        row[ctrgnd01::field("ND_TIPDOC")].clone(),
        row[ctrgnd01::field("ND_NUMDOC")].clone(),
    )
}

fn write(records: &Records, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ctrgnd01::headers())?;
    for row in records.values() {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
