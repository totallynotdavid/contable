use super::carga_inicial;
use crate::contabilidad::{comprobantes, conciliacion::consultas};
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
