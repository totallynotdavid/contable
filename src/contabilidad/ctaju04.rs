use crate::contabilidad::{ctaju01, importes};
use csv::StringRecord;
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const ADJUSTMENT_HEADERS: [&str; 4] = [
    "month",
    "account_type",
    "account_to_adjust",
    "signed_amount",
];
const OUTPUT_HEADERS: [&str; 6] = [
    "month",
    "account_type",
    "account_to_adjust",
    "adjustment_account",
    "signed_amount",
    "parity_status",
];

struct SummaryRow {
    account_to_adjust: String,
    adjustment_account: String,
    amount: i128,
}

pub fn resumir(
    mappings_path: &Path,
    adjustments_path: &Path,
    month: &str,
    account_type: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month = checked_month(month)?;
    let account_type = checked_account_type(account_type)?;
    let mappings = ctaju01::load_mappings(mappings_path)?;
    let rows = load_selected_rows(adjustments_path, &month, &account_type, &mappings)?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(OUTPUT_HEADERS)?;
    for row in rows.values() {
        writer.write_record([
            month.as_str(),
            account_type.as_str(),
            row.account_to_adjust.as_str(),
            row.adjustment_account.as_str(),
            &importes::money(row.amount),
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn load_selected_rows(
    path: &Path,
    month: &str,
    account_type: &str,
    mappings: &BTreeMap<(String, String), String>,
) -> Result<BTreeMap<String, SummaryRow>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(ADJUSTMENT_HEADERS) {
        return Err(format!(
            "adjustment columns must be {}",
            ADJUSTMENT_HEADERS.join(",")
        )
        .into());
    }

    let mut rows = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        accumulate_selected_row(
            &record,
            row_number,
            month,
            account_type,
            mappings,
            &mut rows,
        )?;
    }
    Ok(rows)
}

fn accumulate_selected_row(
    record: &StringRecord,
    row_number: usize,
    month: &str,
    account_type: &str,
    mappings: &BTreeMap<(String, String), String>,
    rows: &mut BTreeMap<String, SummaryRow>,
) -> Result<(), Box<dyn Error>> {
    let row_month =
        checked_month(&record[0]).map_err(|error| format!("row {row_number}: {error}"))?;
    let (row_type, account_to_adjust) = ctaju01::checked_key(&record[1], &record[2])
        .map_err(|error| format!("row {row_number}: {error}"))?;
    let amount = importes::cents(record[3].trim())
        .map_err(|error| format!("row {row_number}: signed_amount: {error}"))?;
    if row_month != month || row_type != account_type {
        return Ok(());
    }

    let key = (row_type.clone(), account_to_adjust.clone());
    let adjustment_account = mappings.get(&key).ok_or_else(|| {
        format!("row {row_number}: no CAJ mapping for {row_type}/{account_to_adjust}")
    })?;
    let entry = rows
        .entry(account_to_adjust.clone())
        .or_insert_with(|| SummaryRow {
            account_to_adjust,
            adjustment_account: adjustment_account.clone(),
            amount: 0,
        });

    entry.amount = entry
        .amount
        .checked_add(amount)
        .ok_or_else(|| format!("row {row_number}: signed amount overflow"))?;
    Ok(())
}

fn checked_month(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    let valid = value.len() == 7
        && value.as_bytes()[4] == b'-'
        && value[..4].bytes().all(|byte| byte.is_ascii_digit())
        && value[5..].bytes().all(|byte| byte.is_ascii_digit())
        && matches!(value[5..].parse::<u8>(), Ok(1..=12));
    if !valid {
        return Err("month must use YYYY-MM".into());
    }
    Ok(value.to_owned())
}

fn checked_account_type(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if !matches!(value, "B" | "N" | "F") {
        return Err("account type must be B, N, or F".into());
    }
    Ok(value.to_owned())
}
