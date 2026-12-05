use crate::contabilidad::{conciliacion::estado, cuentas_bancos};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const REPORT_HEADERS: [&str; 22] = [
    "bank",
    "month",
    "statement",
    "row_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "status",
    "match_result",
    "statement_situation",
];

pub fn emitir(
    history_path: &Path,
    bank_accounts_path: &Path,
    currency: &str,
    bank_start: &str,
    bank_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_filters(currency, bank_start, bank_end)?;
    let history = estado::filas_historial(history_path)?;
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let mut latest_runs = BTreeMap::new();
    for row in history.iter().filter(|row| row[0] == "RUN") {
        latest_runs
            .entry(row[1].clone())
            .and_modify(|latest: &mut (String, String)| {
                if (row[2].as_str(), row[3].as_str()) > (latest.0.as_str(), latest.1.as_str()) {
                    *latest = (row[2].clone(), row[3].clone());
                }
            })
            .or_insert_with(|| (row[2].clone(), row[3].clone()));
    }

    let mut selected_runs = BTreeMap::new();
    for (bank, (month, run)) in latest_runs {
        if bank.as_str() < bank_start || bank.as_str() > bank_end {
            continue;
        }
        let bank_currency = currencies
            .get(&bank)
            .ok_or_else(|| format!("bank account {bank} is missing from the bank registry"))?;
        if !matches!(bank_currency.as_str(), "MN" | "US") {
            return Err(
                format!("bank account {bank} has invalid currency {bank_currency:?}").into(),
            );
        }
        if bank_currency == currency {
            selected_runs.insert(bank, (month, run));
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    for (bank, (month, run)) in selected_runs {
        for row in history.iter().filter(|row| {
            row[0] == "ROW"
                && row[1] == bank
                && row[2] == month
                && row[3] == run
                && row[21] == "PENDIENTE"
        }) {
            let mut report_row = vec![bank.clone(), month.clone(), row[4].clone()];
            report_row.extend(row[5..].iter().cloned());
            writer.write_record(report_row)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn validate_filters(
    currency: &str,
    bank_start: &str,
    bank_end: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }
    Ok(())
}
