use super::ctfoes02::{self, ConsolidationMode};
use crate::contabilidad::importes::{cents, money};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 12] = [
    "item",
    "source_row",
    "date",
    "reference",
    "document_type",
    "document_number",
    "charge",
    "credit",
    "opening_balance",
    "running_balance",
    "accounting_year",
    "parity_status",
];

pub fn emitir(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    bank: &str,
    source_account_number: &str,
    opening_balance: &str,
    accounting_year: &str,
    source_path: &Path,
    mode: ConsolidationMode,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if accounting_year.len() != 4 || !accounting_year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("accounting year must use four digits".into());
    }
    let opening_balance =
        cents(opening_balance).map_err(|error| format!("invalid opening balance: {error}"))?;
    ctfoes02::validar_cuenta_origen(bank_accounts_path, bank, source_account_number)?;
    let movements = ctfoes02::movimientos_preliminares(source_path, document_types_path, mode)?;
    let movements = movements
        .into_iter()
        .filter(|movement| movement.date.get(..4) == Some(accounting_year))
        .collect::<Vec<_>>();
    if movements.is_empty() {
        return Err(
            format!("no statement movements fall in accounting year {accounting_year}").into(),
        );
    }

    let mut running_balance = opening_balance;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for (index, movement) in movements.iter().enumerate() {
        running_balance = running_balance
            .checked_sub(movement.charge)
            .and_then(|balance| balance.checked_add(movement.credit))
            .ok_or_else(|| format!("row {}: running balance overflow", movement.row_number))?;
        writer.write_record([
            format!("{:03}", index + 1),
            movement.row_number.to_string(),
            movement.date.clone(),
            movement.reference.clone(),
            movement.document_type.clone(),
            movement.document_number.clone(),
            money(movement.charge),
            money(movement.credit),
            money(opening_balance),
            money(running_balance),
            accounting_year.to_owned(),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
