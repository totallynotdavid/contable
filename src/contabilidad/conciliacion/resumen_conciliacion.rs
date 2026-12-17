use crate::contabilidad::{
    conciliacion::estado,
    cuentas_bancos,
    importes::{cents, money},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const REPORT_HEADERS: [&str; 16] = [
    "bank",
    "month",
    "run",
    "currency",
    "statement_count",
    "statement_amount",
    "accounting_count",
    "accounting_amount",
    "matched_count",
    "matched_amount",
    "pending_statement_count",
    "pending_statement_amount",
    "pending_accounting_count",
    "pending_accounting_amount",
    "manual_required_count",
    "manual_required_amount",
];

#[derive(Default)]
struct Summary {
    statement_count: usize,
    statement_amount: i128,
    accounting_count: usize,
    accounting_amount: i128,
    matched_count: usize,
    matched_amount: i128,
    pending_statement_count: usize,
    pending_statement_amount: i128,
    pending_accounting_count: usize,
    pending_accounting_amount: i128,
    manual_required_count: usize,
    manual_required_amount: i128,
}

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
    let month = history
        .iter()
        .filter(|row| row[0] == "RUN")
        .map(|row| row[2].as_str())
        .max();

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    let Some(month) = month else {
        writer.flush()?;
        return Ok(());
    };

    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let mut runs = BTreeMap::new();
    for row in history
        .iter()
        .filter(|row| row[0] == "RUN" && row[2] == month)
    {
        let bank = row[1].as_str();
        if bank < bank_start || bank > bank_end {
            continue;
        }
        let bank_currency = currencies
            .get(bank)
            .ok_or_else(|| format!("bank account {bank} is missing from the bank registry"))?;
        if !matches!(bank_currency.as_str(), "MN" | "US") {
            return Err(
                format!("bank account {bank} has invalid currency {bank_currency:?}").into(),
            );
        }
        if bank_currency != currency {
            continue;
        }
        runs.entry(row[1].clone())
            .and_modify(|latest: &mut String| {
                if row[3].as_str() > latest.as_str() {
                    *latest = row[3].clone();
                }
            })
            .or_insert_with(|| row[3].clone());
    }

    for (bank, run) in runs {
        let mut summary = Summary::default();
        for row in history
            .iter()
            .filter(|row| row[0] == "ROW" && row[1] == bank && row[2] == month && row[3] == run)
        {
            summary.add(row)?;
        }
        summary.write(&mut writer, &bank, month, &run, currency)?;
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

impl Summary {
    fn add(&mut self, row: &[String]) -> Result<(), Box<dyn Error>> {
        match row[5].as_str() {
            "CONCILIADO" => {
                add_movement(
                    &mut self.statement_count,
                    &mut self.statement_amount,
                    &row[11],
                )?;
                add_movement(
                    &mut self.accounting_count,
                    &mut self.accounting_amount,
                    &row[20],
                )?;
                if row[21] == "CANCELADO" {
                    add_movement(&mut self.matched_count, &mut self.matched_amount, &row[11])?;
                }
            }
            "ESTADO" => {
                add_movement(
                    &mut self.statement_count,
                    &mut self.statement_amount,
                    &row[11],
                )?;
                if row[21] == "PENDIENTE" {
                    add_movement(
                        &mut self.pending_statement_count,
                        &mut self.pending_statement_amount,
                        &row[11],
                    )?;
                }
                if row[23] == "R" {
                    add_movement(
                        &mut self.manual_required_count,
                        &mut self.manual_required_amount,
                        &row[11],
                    )?;
                }
            }
            "CONTABLE" => {
                add_movement(
                    &mut self.accounting_count,
                    &mut self.accounting_amount,
                    &row[20],
                )?;
                if row[21] == "PENDIENTE" {
                    add_movement(
                        &mut self.pending_accounting_count,
                        &mut self.pending_accounting_amount,
                        &row[20],
                    )?;
                }
            }
            _ => return Err("invalid reconciliation row type in history".into()),
        }
        Ok(())
    }

    fn write(
        &self,
        writer: &mut csv::Writer<impl Write>,
        bank: &str,
        month: &str,
        run: &str,
        currency: &str,
    ) -> Result<(), csv::Error> {
        writer.write_record([
            bank,
            month,
            run,
            currency,
            &self.statement_count.to_string(),
            &money(self.statement_amount),
            &self.accounting_count.to_string(),
            &money(self.accounting_amount),
            &self.matched_count.to_string(),
            &money(self.matched_amount),
            &self.pending_statement_count.to_string(),
            &money(self.pending_statement_amount),
            &self.pending_accounting_count.to_string(),
            &money(self.pending_accounting_amount),
            &self.manual_required_count.to_string(),
            &money(self.manual_required_amount),
        ])
    }
}

fn add_movement(count: &mut usize, total: &mut i128, amount: &str) -> Result<(), Box<dyn Error>> {
    *count = (*count).checked_add(1).ok_or("movement count overflow")?;
    *total = (*total)
        .checked_add(cents(amount)?)
        .ok_or("movement amount overflow")?;
    Ok(())
}
