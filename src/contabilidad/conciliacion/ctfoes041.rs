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
    "accounting_period",
    "parity_status",
];

pub fn listar(
    bank_accounts_path: &Path,
    statements_path: &Path,
    bank: &str,
    accounting_period: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_accounting_period(accounting_period)?;
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    if !currencies.contains_key(bank) {
        return Err(format!("unknown bank account {bank}").into());
    }
    let statements = estados_cuenta::parse_statements(&fs::read(statements_path)?, &currencies)?;
    let mut selected = statements
        .values()
        .filter(|statement| {
            statement.bank == bank && statement.end_date.get(..7) == Some(accounting_period)
        })
        .collect::<Vec<_>>();
    selected.sort_by(|left, right| {
        left.number
            .cmp(&right.number)
            .then_with(|| left.start_date.cmp(&right.start_date))
            .then_with(|| left.end_date.cmp(&right.end_date))
    });
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for statement in selected {
        let opening_balance = statement.opening_balance.unwrap_or_default();
        let charges = statement.charges.unwrap_or_default();
        let credits = statement.credits.unwrap_or_default();
        let grid_balance = opening_balance
            .checked_sub(charges)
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
            accounting_period.to_owned(),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_accounting_period(value: &str) -> Result<(), Box<dyn Error>> {
    let Some((year, month)) = value.split_once('-') else {
        return Err("accounting period must use YYYY-MM".into());
    };
    if value.len() != 7
        || year.len() != 4
        || month.len() != 2
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || !month.bytes().all(|byte| byte.is_ascii_digit())
        || year.parse::<u16>()? < 1000
        || !(1..=12).contains(&month.parse::<u8>()?)
    {
        return Err("accounting period must use a year of at least 1000 and month 01-12".into());
    }
    Ok(())
}
