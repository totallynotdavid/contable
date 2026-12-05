use crate::contabilidad::{
    conciliacion::{estado, proceso},
    cuentas_bancos,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

pub fn cancelacion_documentos(
    history_path: &Path,
    bank_accounts_path: &Path,
    currency: &str,
    bank_start: &str,
    bank_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }

    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let history = estado::filas_historial(history_path)?;
    let mut latest_runs = BTreeMap::new();
    for row in history.iter().filter(|row| row[0] == "RUN") {
        latest_runs
            .entry(row[1].clone())
            .and_modify(|latest: &mut String| {
                if row[3].as_str() > latest.as_str() {
                    *latest = row[3].clone();
                }
            })
            .or_insert_with(|| row[3].clone());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(proceso::REPORT_HEADERS)?;
    for (bank, run) in latest_runs {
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
        if bank_currency != currency {
            continue;
        }
        for row in history
            .iter()
            .filter(|row| row[0] == "ROW" && row[1] == bank && row[3] == run)
        {
            let mut report_row = vec![row[1].clone(), row[4].clone()];
            report_row.extend(row[5..].iter().cloned());
            writer.write_record(report_row)?;
        }
    }
    writer.flush()?;
    Ok(())
}
