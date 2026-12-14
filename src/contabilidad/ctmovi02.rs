use super::comprobantes;
use std::{error::Error, fs, io::Write, path::Path};

use crate::vouchers::{column, journal_row_is_deleted};

pub fn emitir(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    search: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    comprobantes::situacion(states, journal, year, month, search, out)
}

pub fn filtrar_estado(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    selection: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let wanted_status = match selection {
        "todos" => None,
        "pendiente" => Some("P"),
        "finalizado" => Some("F"),
        _ => return Err("status selection must be todos, pendiente, or finalizado".into()),
    };
    comprobantes::situacion_con_estado(states, journal, year, month, None, wanted_status, out)
}

pub fn detalle(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    comprobantes::situacion(
        states,
        journal,
        year,
        month,
        Some((subjournal, voucher)),
        std::io::sink(),
    )?;

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_description = state_headers
        .iter()
        .position(|header| header == "description");
    let state_conversion = state_headers
        .iter()
        .position(|header| header == "conversion");
    let mut selected_metadata = None;
    for (index, row) in state_reader.records().enumerate() {
        let row = row?;
        if row.len() != state_headers.len() {
            return Err(format!("state row {} has the wrong number of columns", index + 2).into());
        }
        if row.get(state_subjournal) == Some(subjournal) && row.get(state_voucher) == Some(voucher)
        {
            selected_metadata = Some(row);
            break;
        }
    }
    let metadata = selected_metadata.ok_or("voucher status not found")?;
    let status = metadata[state_status].to_owned();
    let description = state_description
        .map(|index| metadata[index].to_owned())
        .unwrap_or_default();
    let conversion = state_conversion
        .map(|index| metadata[index].to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "N".to_owned());

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    for reserved in [
        "voucher_status",
        "voucher_description",
        "voucher_conversion",
        "parity",
    ] {
        if journal_headers.iter().any(|header| header == reserved) {
            return Err(format!("journal column {reserved} is reserved by CTMOVI02").into());
        }
    }
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(
        [
            "voucher_status",
            "voucher_description",
            "voucher_conversion",
            "parity",
        ]
        .into_iter()
        .chain(journal_headers.iter()),
    )?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if row.len() != journal_headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if row.get(journal_subjournal) != Some(subjournal)
            || row.get(journal_voucher) != Some(voucher)
        {
            continue;
        }
        let mut output = csv::StringRecord::new();
        output.push_field(&status);
        output.push_field(&description);
        output.push_field(&conversion);
        output.push_field("partial");
        for value in row.iter() {
            output.push_field(value);
        }
        writer.write_record(&output)?;
    }
    writer.flush()?;
    Ok(())
}
