use super::asientos_diferencia_cambio::CANDIDATE_HEADERS;
use crate::vouchers::column;
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
struct CandidateKeyColumns {
    account: usize,
    annex: usize,
    document_type: usize,
    document_number: usize,
}

pub fn consultar(
    path: &Path,
    account: &str,
    annex: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (headers, rows, key_columns) = read_candidates(path)?;
    let selected = selected_candidate(
        &rows,
        key_columns,
        account,
        annex,
        document_type,
        document_number,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    writer.write_record(&rows[selected])?;
    writer.flush()?;
    Ok(())
}

pub fn eliminar(
    path: &Path,
    account: &str,
    annex: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (headers, rows, key_columns) = read_candidates(path)?;
    let selected = selected_candidate(
        &rows,
        key_columns,
        account,
        annex,
        document_type,
        document_number,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for (index, row) in rows.iter().enumerate() {
        if index != selected {
            writer.write_record(row)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn read_candidates(
    path: &Path,
) -> Result<
    (
        csv::StringRecord,
        Vec<csv::StringRecord>,
        CandidateKeyColumns,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!("candidate columns must be {}", CANDIDATE_HEADERS.join(",")).into());
    }

    let key_columns = CandidateKeyColumns {
        account: column(&headers, "account")?,
        annex: column(&headers, "annex")?,
        document_type: column(&headers, "document_type")?,
        document_number: column(&headers, "document_number")?,
    };
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    Ok((headers, rows, key_columns))
}

fn selected_candidate(
    rows: &[csv::StringRecord],
    columns: CandidateKeyColumns,
    account: &str,
    annex: &str,
    document_type: &str,
    document_number: &str,
) -> Result<usize, Box<dyn Error>> {
    if account.trim().is_empty() {
        return Err("regularization candidate account is required".into());
    }

    let mut selected = None;
    for (index, row) in rows.iter().enumerate() {
        if row.get(columns.account) == Some(account)
            && row.get(columns.annex) == Some(annex)
            && row.get(columns.document_type) == Some(document_type)
            && row.get(columns.document_number) == Some(document_number)
        {
            if selected.is_some() {
                return Err("regularization candidate key is ambiguous".into());
            }
            selected = Some(index);
        }
    }
    selected.ok_or_else(|| "regularization candidate not found".into())
}
