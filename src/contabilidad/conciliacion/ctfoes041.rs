use super::estados_cuenta;
use crate::contabilidad::cuentas_bancos;
use std::{error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 11] = [
    "bank",
    "statement",
    "currency",
    "start_date",
    "end_date",
    "opening_balance",
    "charges",
    "credits",
    "grid_balance",
    "accounting_year",
    "parity_status",
];

pub fn listar(
    bank_accounts_path: &Path,
    statements_path: &Path,
    bank: &str,
    accounting_year: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if accounting_year.len() != 4 || !accounting_year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("accounting year must use four digits".into());
    }
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    if !currencies.contains_key(bank) {
        return Err(format!("unknown bank account {bank}").into());
    }
    let statements = estados_cuenta::parse_statements(&fs::read(statements_path)?, &currencies)?;
    let selected = statements
        .values()
        .filter(|statement| {
            statement.bank == bank && statement.end_date.get(..4) == Some(accounting_year)
        })
        .collect::<Vec<_>>();
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for statement in selected {
        let opening_balance = statement.opening_balance.unwrap_or_default();
        let charges = statement.charges.unwrap_or_default();
        let credits = statement.credits.unwrap_or_default();
        let grid_balance = opening_balance
            .checked_add(charges)
            .and_then(|balance| balance.checked_add(credits))
            .ok_or_else(|| format!("statement {} balance overflow", statement.number))?;
        writer.write_record([
            statement.bank.clone(),
            statement.number.clone(),
            statement.currency.clone(),
            statement.start_date.clone(),
            statement.end_date.clone(),
            crate::contabilidad::importes::money(opening_balance),
            crate::contabilidad::importes::money(charges),
            crate::contabilidad::importes::money(credits),
            crate::contabilidad::importes::money(grid_balance),
            accounting_year.to_owned(),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
