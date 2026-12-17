use super::{EstadoComprobante, valid_date, validar_comprobante_finalizado};
use crate::vouchers::{self, column};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) struct ConteoComprobante {
    pub(crate) subjournal: String,
    pub(crate) voucher: String,
    pub(crate) date: String,
    pub(crate) lines: usize,
}

pub(crate) fn conteos_por_comprobante(
    states: &Path,
    journal: &Path,
) -> Result<Vec<ConteoComprobante>, Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let state_deleted = state_headers.iter().position(|header| header == "_deleted");
    let mut statuses = HashMap::new();
    for (index, row) in state_reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, state_deleted, index + 2)? {
            continue;
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let status = row[state_status].to_owned();
        let hash = row[state_hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || !valid_date(&row[state_date])
            || !matches!(status.as_str(), "P" | "F")
            || (status == "P" && !hash.is_empty())
            || (status == "F" && hash.is_empty())
        {
            return Err("invalid voucher status row".into());
        }
        if statuses
            .insert(
                key,
                EstadoComprobante {
                    date: row[state_date].to_owned(),
                    status,
                    hash,
                },
            )
            .is_some()
        {
            return Err("duplicate voucher status".into());
        }
    }

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut voucher_rows: HashMap<(String, String), Vec<csv::StringRecord>> = HashMap::new();
    let mut lines_by_voucher: HashMap<(String, String), usize> = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let is_deleted = vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if is_deleted && !statuses.contains_key(&key) {
            continue;
        }
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("row {}: invalid voucher detail", index + 2).into());
        }
        let status = statuses
            .get(&key)
            .ok_or_else(|| format!("missing status for voucher {}/{}", key.0, key.1))?;
        if status.date != row[date] {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        if !is_deleted {
            let count = lines_by_voucher.entry(key.clone()).or_default();
            *count = count.checked_add(1).ok_or("journal line count overflow")?;
        }
        voucher_rows.entry(key).or_default().push(row);
    }

    let mut totals = Vec::with_capacity(statuses.len());
    for ((subjournal, voucher), status) in &statuses {
        if status.status == "F" {
            let rows = voucher_rows
                .get(&(subjournal.clone(), voucher.clone()))
                .ok_or_else(|| format!("missing details for voucher {subjournal}/{voucher}"))?;
            validar_comprobante_finalizado(&headers, rows, &status.hash)?;
        }
        let key = (subjournal.clone(), voucher.clone());
        totals.push(ConteoComprobante {
            subjournal: subjournal.clone(),
            voucher: voucher.clone(),
            date: status.date.clone(),
            lines: lines_by_voucher.get(&key).copied().unwrap_or_default(),
        });
    }
    totals.sort_by(|left, right| {
        left.subjournal
            .cmp(&right.subjournal)
            .then_with(|| left.voucher.cmp(&right.voucher))
    });
    Ok(totals)
}

pub fn reporte_totales(
    states: &Path,
    journal: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut totals: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for voucher in conteos_por_comprobante(states, journal)? {
        let counts = totals.entry(voucher.subjournal).or_default();
        counts.0 = counts.0.checked_add(1).ok_or("voucher count overflow")?;
        counts.1 = counts
            .1
            .checked_add(voucher.lines)
            .ok_or("journal line count overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["subjournal", "voucher_count", "line_count"])?;
    for (subjournal, (vouchers, lines)) in totals {
        writer.write_record([subjournal, vouchers.to_string(), lines.to_string()])?;
    }
    writer.flush()?;
    Ok(())
}
