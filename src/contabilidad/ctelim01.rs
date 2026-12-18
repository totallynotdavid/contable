use super::comprobantes::{self, ComprobanteEliminado};
use crate::vouchers::column;
use std::{
    collections::{BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const SELECTION_HEADERS: [&str; 5] = ["date", "subjournal", "voucher", "status", "journal_hash"];
pub(super) const AUDIT_LOG_HEADERS: [&str; 7] = [
    "deleted_on",
    "deleted_by",
    "date",
    "subjournal",
    "voucher",
    "status",
    "detail_count",
];

pub fn previsualizar(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    status: &str,
    subjournal: &str,
    voucher: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let status_filter = match status {
        "todos" => None,
        "pendiente" => Some("P"),
        "finalizado" => Some("F"),
        _ => return Err("status must be todos, pendiente, or finalizado".into()),
    };
    let subjournal_filter = (subjournal != "-").then_some(subjournal);
    let voucher_filter = (voucher != "-").then_some(voucher);
    if subjournal_filter.is_some_and(str::is_empty) || voucher_filter.is_some_and(str::is_empty) {
        return Err("subjournal and voucher filters must be - or nonempty".into());
    }

    let mut report = Vec::new();
    comprobantes::situacion_con_estado(
        states,
        journal,
        year,
        month,
        None,
        status_filter,
        &mut report,
    )?;
    let mut reader = csv::Reader::from_reader(report.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let date_column = column(&headers, "date")?;
    let status_column = column(&headers, "status")?;
    let mut selected = BTreeSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("row {}: invalid voucher status report row", index + 2).into());
        }
        if subjournal_filter.is_some_and(|filter| row[subjournal_column] != *filter)
            || voucher_filter.is_some_and(|filter| row[voucher_column] != *filter)
        {
            continue;
        }
        selected.insert((
            row[date_column].to_owned(),
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
            row[status_column].to_owned(),
        ));
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(SELECTION_HEADERS)?;
    let selected_keys = selected
        .iter()
        .map(|(_, subjournal, voucher, _)| (subjournal.clone(), voucher.clone()))
        .collect::<Vec<_>>();
    let fingerprints = comprobantes::voucher_fingerprints(journal, &selected_keys)?;
    for (date, subjournal, voucher, status) in selected {
        let key = (subjournal.clone(), voucher.clone());
        let journal_hash = fingerprints
            .get(&key)
            .ok_or("voucher fingerprint was not generated")?;
        writer.write_record([date, subjournal, voucher, status, journal_hash.clone()])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn eliminar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    selection: &Path,
    deletion_log: Option<&Path>,
    user: &str,
    deleted_on: &str,
    journal_output: &Path,
    states_output: &Path,
    deletion_log_output: &Path,
) -> Result<(), Box<dyn Error>> {
    if user.trim().is_empty() {
        return Err("deletion user is required".into());
    }
    if !comprobantes::valid_date(deleted_on) {
        return Err("deletion date must be YYYY-MM-DD".into());
    }

    let selected = read_selection(selection)?;
    let keys = selected
        .iter()
        .map(|row| (row.subjournal.clone(), row.voucher.clone()))
        .collect::<Vec<_>>();
    let (journal_bytes, states_bytes, removed) =
        comprobantes::preparar_eliminaciones(periods, states, journal, &keys)?;
    validate_selection_is_current(&selected, &removed)?;
    let log_bytes = append_deletion_log(deletion_log, user, deleted_on, &removed)?;

    let mut inputs = vec![periods, states, journal, selection];
    if let Some(path) = deletion_log {
        inputs.push(path);
    }
    comprobantes::write_new_files(
        &[
            (journal_output, &journal_bytes),
            (states_output, &states_bytes),
            (deletion_log_output, &log_bytes),
        ],
        &inputs,
    )
}

#[derive(Debug, PartialEq, Eq)]
struct SelectionRow {
    date: String,
    subjournal: String,
    voucher: String,
    status: String,
    journal_hash: String,
}

fn read_selection(path: &Path) -> Result<Vec<SelectionRow>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(SELECTION_HEADERS) {
        return Err("selection columns must be date,subjournal,voucher,status,journal_hash".into());
    }
    let mut selected = Vec::new();
    let mut keys = BTreeSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != SELECTION_HEADERS.len() {
            return Err(format!("row {}: invalid voucher selection", index + 2).into());
        }
        if !comprobantes::valid_date(&row[0]) || row[1].is_empty() || row[2].is_empty() {
            return Err(format!("row {}: invalid voucher selection", index + 2).into());
        }
        if !matches!(row[3].as_ref(), "P" | "F") {
            return Err(format!("row {}: status must be P or F", index + 2).into());
        }
        if row[4].len() != 64 || !row[4].bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!(
                "row {}: journal_hash must be a SHA-256 hex digest",
                index + 2
            )
            .into());
        }
        let key = (row[1].to_owned(), row[2].to_owned());
        if !keys.insert(key) {
            return Err(format!("row {}: duplicate voucher selection", index + 2).into());
        }
        selected.push(SelectionRow {
            date: row[0].to_owned(),
            subjournal: row[1].to_owned(),
            voucher: row[2].to_owned(),
            status: row[3].to_owned(),
            journal_hash: row[4].to_owned(),
        });
    }
    if selected.is_empty() {
        return Err("selection contains no vouchers".into());
    }
    Ok(selected)
}

fn validate_selection_is_current(
    selected: &[SelectionRow],
    removed: &[ComprobanteEliminado],
) -> Result<(), Box<dyn Error>> {
    let current = removed
        .iter()
        .map(|row| {
            (
                (row.subjournal.as_str(), row.voucher.as_str()),
                (
                    row.date.as_str(),
                    row.status.as_str(),
                    row.journal_hash.as_str(),
                ),
            )
        })
        .collect::<HashMap<_, _>>();
    if current.len() != selected.len()
        || selected.iter().any(|row| {
            current.get(&(row.subjournal.as_str(), row.voucher.as_str()))
                != Some(&(
                    row.date.as_str(),
                    row.status.as_str(),
                    row.journal_hash.as_str(),
                ))
        })
    {
        return Err("selection is stale; create a new preview before deleting".into());
    }
    Ok(())
}

fn append_deletion_log(
    path: Option<&Path>,
    user: &str,
    deleted_on: &str,
    removed: &[ComprobanteEliminado],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut existing = Vec::new();
    if let Some(path) = path {
        let data = fs::read(path)?;
        let mut reader = csv::Reader::from_reader(data.as_slice());
        let headers = reader.headers()?.clone();
        if headers.iter().ne(AUDIT_LOG_HEADERS) {
            return Err("deletion log columns must be deleted_on,deleted_by,date,subjournal,voucher,status,detail_count".into());
        }
        for (index, row) in reader.records().enumerate() {
            let row = row?;
            if row.len() != AUDIT_LOG_HEADERS.len() {
                return Err(format!(
                    "deletion log row {} has the wrong number of columns",
                    index + 2
                )
                .into());
            }
            existing.push(row);
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(AUDIT_LOG_HEADERS)?;
    for row in existing {
        writer.write_record(&row)?;
    }
    for row in removed {
        writer.write_record([
            deleted_on,
            user,
            &row.date,
            &row.subjournal,
            &row.voucher,
            &row.status,
            &row.detail_count.to_string(),
        ])?;
    }
    Ok(writer.into_inner()?)
}
