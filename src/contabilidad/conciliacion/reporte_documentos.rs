use super::carga_inicial;
use crate::contabilidad::{
    comprobantes,
    conciliacion::{consultas, proceso},
    importes::cents,
};
use crate::vouchers::column;
use std::{error::Error, io::Write, path::Path};

fn validar_rangos(
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
) -> Result<(), Box<dyn Error>> {
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }
    if !comprobantes::valid_date(date_start)
        || !comprobantes::valid_date(date_end)
        || date_start > date_end
    {
        return Err("date range must contain ordered valid dates".into());
    }
    Ok(())
}

pub fn carga_inicial(
    path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_rangos(bank_start, bank_end, date_start, date_end)?;

    let movements = carga_inicial::filas_para_reporte(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(carga_inicial::HEADERS)?;
    for row in movements {
        if row[0].as_str() < bank_start
            || row[0].as_str() > bank_end
            || row[1].as_str() < date_start
            || row[1].as_str() > date_end
        {
            continue;
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn movimientos_pendientes(
    movements_path: &Path,
    history_path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_rangos(bank_start, bank_end, date_start, date_end)?;

    let mut query_output = Vec::new();
    consultas::movimiento_contable_banco(movements_path, history_path, "", &mut query_output)?;
    let mut reader = csv::Reader::from_reader(query_output.as_slice());
    let headers = reader.headers()?.clone();
    let bank = column(&headers, "bank")?;
    let voucher_date = column(&headers, "voucher_date")?;
    let situation = column(&headers, "situation")?;
    let mut selected = Vec::new();
    for row in reader.records() {
        let row = row?;
        let row_bank = row.get(bank).ok_or("accounting movement is missing bank")?;
        let row_date = row
            .get(voucher_date)
            .ok_or("accounting movement is missing voucher date")?;
        let row_situation = row
            .get(situation)
            .ok_or("accounting movement is missing situation")?;
        if row_bank >= bank_start
            && row_bank <= bank_end
            && row_date >= date_start
            && row_date <= date_end
            && row_situation == "P"
        {
            selected.push(row);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in selected {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn movimientos_estado_cuenta(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    history_path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_rangos(bank_start, bank_end, date_start, date_end)?;

    let mut query_output = Vec::new();
    consultas::movimientos_estado_banco(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        history_path,
        "",
        &mut query_output,
    )?;
    let mut reader = csv::Reader::from_reader(query_output.as_slice());
    let headers = reader.headers()?.clone();
    let bank = column(&headers, "bank")?;
    let date = column(&headers, "date")?;
    let mut selected = Vec::new();
    for row in reader.records() {
        let row = row?;
        let row_bank = row.get(bank).ok_or("statement movement is missing bank")?;
        let row_date = row.get(date).ok_or("statement movement is missing date")?;
        if row_bank >= bank_start
            && row_bank <= bank_end
            && row_date >= date_start
            && row_date <= date_end
        {
            selected.push(row);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in selected {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn movimientos_manuales(
    comparison_path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_rangos(bank_start, bank_end, date_start, date_end)?;
    let mut reader = csv::Reader::from_path(comparison_path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(proceso::REPORT_HEADERS) {
        return Err("invalid reconciliation comparison columns".into());
    }
    let bank = column(&headers, "bank")?;
    let statement = column(&headers, "statement")?;
    let row_type = column(&headers, "row_type")?;
    let statement_item = column(&headers, "statement_item")?;
    let statement_date = column(&headers, "statement_date")?;
    let statement_side = column(&headers, "statement_side")?;
    let statement_amount = column(&headers, "statement_amount")?;
    let accounting_subjournal = column(&headers, "accounting_subjournal")?;
    let accounting_voucher = column(&headers, "accounting_voucher")?;
    let accounting_sequence = column(&headers, "accounting_sequence")?;
    let accounting_side = column(&headers, "accounting_side")?;
    let accounting_amount = column(&headers, "accounting_amount")?;
    let status = column(&headers, "status")?;
    let match_result = column(&headers, "match_result")?;
    let mut selected = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: invalid comparison row width").into());
        }
        let result = row
            .get(match_result)
            .ok_or_else(|| format!("row {row_number}: missing reconciliation result"))?;
        if !matches!(
            result,
            "MANUAL" | "COINCIDE" | "SIN_COINCIDENCIA" | "AMBIGUO" | "REQUIERE_MANUAL"
        ) {
            return Err(format!("row {row_number}: invalid reconciliation result").into());
        }
        if result != "MANUAL" {
            continue;
        }
        if row.get(row_type) != Some("CONCILIADO") || row.get(status) != Some("CANCELADO") {
            return Err(
                format!("row {row_number}: manual selection must be a canceled pair").into(),
            );
        }
        let date = row
            .get(statement_date)
            .ok_or_else(|| format!("row {row_number}: missing statement date"))?;
        if !comprobantes::valid_date(date) {
            return Err(format!("row {row_number}: invalid statement date").into());
        }
        if row[bank].is_empty()
            || row[statement].is_empty()
            || row[statement_item].is_empty()
            || row[accounting_subjournal].is_empty()
            || row[accounting_voucher].is_empty()
            || row[accounting_sequence].is_empty()
            || !matches!(row[statement_side].as_ref(), "D" | "H")
            || row[statement_side] != row[accounting_side]
        {
            return Err(format!("row {row_number}: incomplete manual selection").into());
        }
        let statement_cents = cents(&row[statement_amount])
            .map_err(|error| format!("row {row_number}: invalid statement amount: {error}"))?;
        let accounting_cents = cents(&row[accounting_amount])
            .map_err(|error| format!("row {row_number}: invalid accounting amount: {error}"))?;
        if statement_cents <= 0 || statement_cents != accounting_cents {
            return Err(format!("row {row_number}: manual selection amounts do not match").into());
        }
        let bank_code = row.get(bank).ok_or("manual selection is missing bank")?;
        if bank_code >= bank_start
            && bank_code <= bank_end
            && date >= date_start
            && date <= date_end
        {
            selected.push(row);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in selected {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}
