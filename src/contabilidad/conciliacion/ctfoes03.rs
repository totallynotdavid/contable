use super::ctfoes02::{self, ConsolidationMode};
use crate::contabilidad::importes::money;
use std::{
    error::Error,
    io::{Cursor, Write},
    path::Path,
};

const HEADERS: [&str; 14] = [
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
    "bank",
    "format",
    "source_account_number",
    "parity_status",
];

pub fn previsualizar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    bank: &str,
    workbook_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    mode: ConsolidationMode,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let parameters =
        ctfoes02::read_template_parameters(workbook_path, format_path, format, selected_sheet)?;
    if parameters.source_account_number.trim().is_empty() {
        return Err("CTFESC C block did not provide a bank account number".into());
    }
    ctfoes02::validar_cuenta_origen(bank_accounts_path, bank, &parameters.source_account_number)?;

    let mut source_csv = Vec::new();
    ctfoes02::extraer_movimientos_para_previsualizar(
        workbook_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        matches!(mode, ConsolidationMode::Consolidate),
        &mut source_csv,
    )?;
    let (movements, first_movement) = ctfoes02::movimientos_preliminares_con_primero(
        Cursor::new(source_csv),
        document_types_path,
        mode,
    )?;
    let opening_balance = ctfoes02::saldo_inicial_preliminar(
        &parameters,
        workbook_path,
        format,
        selected_sheet,
        &first_movement,
    )?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    let mut running_balance = opening_balance;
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
            bank.to_owned(),
            format.to_owned(),
            parameters.source_account_number.clone(),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
