use crate::{
    contabilidad::{
        balance_comprobacion, cuentas_bancos,
        importes::{cents, money},
        periodos,
    },
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

const REPORT_HEADERS: [&str; 11] = [
    "bank",
    "description",
    "ledger_account",
    "currency",
    "month",
    "prior_debit_balance",
    "prior_credit_balance",
    "period_debit",
    "period_credit",
    "current_debit_balance",
    "current_credit_balance",
];

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
    debit_balance: i128,
    credit_balance: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    bank_accounts: &Path,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let month = periodos::ultimo_procesado(periods)?;
    let mut selected = BTreeMap::new();
    let mut ledger_banks = HashMap::new();
    for bank in cuentas_bancos::load_report_accounts(bank_accounts)? {
        if !matches!(bank.currency.as_str(), "MN" | "US") {
            return Err(format!(
                "bank account {} has invalid currency {:?}",
                bank.code, bank.currency
            )
            .into());
        }
        if bank.currency != currency {
            continue;
        }
        if bank.ledger_account.is_empty() {
            return Err(format!("bank account {} has no ledger account", bank.code).into());
        }
        if let Some(previous) = ledger_banks.insert(bank.ledger_account.clone(), bank.code.clone())
        {
            return Err(format!(
                "ledger account {} maps to bank accounts {} and {}",
                bank.ledger_account, previous, bank.code
            )
            .into());
        }
        selected.insert(bank.code.clone(), bank);
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    if selected.is_empty() {
        writer.flush()?;
        return Ok(());
    }

    let current = balances_at(
        periods,
        states,
        journal,
        accounts,
        rates,
        &month,
        cost_centers,
        annexes,
        document_types,
    )?;
    let previous = match periodos::mes_anterior(&month)? {
        Some(previous_month) => balances_at(
            periods,
            states,
            journal,
            accounts,
            rates,
            &previous_month,
            cost_centers,
            annexes,
            document_types,
        )?,
        None => BTreeMap::new(),
    };

    for bank in selected.values() {
        reject_currency_mismatch(bank, &current, &previous)?;
        let current_totals = current
            .get(&(bank.ledger_account.clone(), currency.to_owned()))
            .copied()
            .unwrap_or_default();
        let previous_totals = previous
            .get(&(bank.ledger_account.clone(), currency.to_owned()))
            .copied()
            .unwrap_or_default();
        let period_debit = current_totals
            .debit
            .checked_sub(previous_totals.debit)
            .filter(|amount| *amount >= 0)
            .ok_or("period debit movement is invalid")?;
        let period_credit = current_totals
            .credit
            .checked_sub(previous_totals.credit)
            .filter(|amount| *amount >= 0)
            .ok_or("period credit movement is invalid")?;

        writer.write_record([
            bank.code.as_str(),
            bank.description.as_str(),
            bank.ledger_account.as_str(),
            currency,
            month.as_str(),
            &money(previous_totals.debit_balance),
            &money(previous_totals.credit_balance),
            &money(period_debit),
            &money(period_credit),
            &money(current_totals.debit_balance),
            &money(current_totals.credit_balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn balances_at(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut data = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters::default(),
        cost_centers,
        annexes,
        document_types,
        &mut data,
    )?;
    read_balances(&data)
}

fn read_balances(data: &[u8]) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let debit_balance = column(&headers, "debit_balance")?;
    let credit_balance = column(&headers, "credit_balance")?;
    let mut totals = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let key = (row[account].to_owned(), row[currency].to_owned());
        let values = Totals {
            debit: cents(&row[debit])?,
            credit: cents(&row[credit])?,
            debit_balance: cents(&row[debit_balance])?,
            credit_balance: cents(&row[credit_balance])?,
        };
        if totals.insert(key.clone(), values).is_some() {
            return Err(format!(
                "duplicate balance for account {} in currency {}",
                key.0, key.1
            )
            .into());
        }
    }
    Ok(totals)
}

fn reject_currency_mismatch(
    bank: &cuentas_bancos::BankAccountDetails,
    current: &BTreeMap<(String, String), Totals>,
    previous: &BTreeMap<(String, String), Totals>,
) -> Result<(), Box<dyn Error>> {
    for (account, currency) in current.keys().chain(previous.keys()) {
        if account == &bank.ledger_account && currency != &bank.currency {
            return Err(format!(
                "ledger account {} has journal activity in currency {}, but bank account {} uses {}",
                bank.ledger_account, currency, bank.code, bank.currency
            )
            .into());
        }
    }
    Ok(())
}
