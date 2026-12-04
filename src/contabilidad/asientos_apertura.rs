use crate::contabilidad::{comprobantes, consolidacion, periodos, plan_de_cuentas};
use crate::vouchers::{cents, column, money};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub fn validar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(opening_date) {
        return Err("invalid opening date".into());
    }
    let year = opening_date[..4].parse::<u16>()?;
    if year < 2 {
        return Err("opening year must be later than 0001".into());
    }

    let prior_month = format!("{:04}-12", year - 1);
    let current_month = &opening_date[..7];
    periodos::validar_definitivo(prior_periods, &prior_month)?;
    consolidacion::verificar_con_referencias(
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        &prior_month,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        std::io::sink(),
    )?;
    periodos::validar_abierto(current_periods, current_month)?;

    let prior = plan_de_cuentas::load_account_settings(&fs::read(prior_accounts)?)?;
    let current = plan_de_cuentas::load_account_settings(&fs::read(current_accounts)?)?;
    let prior_codes: BTreeSet<_> = prior.keys().collect();
    let current_codes: BTreeSet<_> = current.keys().collect();
    if prior_codes != current_codes {
        return Err("prior and current charts have different account codes".into());
    }
    validar_saldos_de_cierre(prior_journal, &prior, &prior_month)?;

    let subjournal = if &opening_date[5..7] == "01" {
        "00"
    } else {
        "92"
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["opening_date", "prior_month", "current_month", "subjournal"])?;
    writer.write_record([opening_date, &prior_month, current_month, subjournal])?;
    writer.flush()?;
    Ok(())
}

fn validar_saldos_de_cierre(
    journal: &Path,
    accounts: &std::collections::HashMap<String, plan_de_cuentas::AccountSettings>,
    prior_month: &str,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let mut balances = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if &row[date][..7] > prior_month {
            continue;
        }
        let account_code = &row[account];
        let currency_code = &row[currency];
        let amount = cents(&row[amount])?;
        let signed = match &row[side] {
            "D" | "+" => amount,
            "H" | "-" => amount.checked_neg().ok_or("opening balance overflow")?,
            _ => return Err("invalid debit/credit side".into()),
        };
        let balance = balances
            .entry((account_code.to_owned(), currency_code.to_owned()))
            .or_insert(0i128);
        *balance = balance
            .checked_add(signed)
            .ok_or("opening balance overflow")?;
    }
    for ((account, currency), balance) in balances {
        if balance == 0 {
            continue;
        }
        let settings = accounts
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        if !matches!(settings.kind.as_str(), "A" | "P") {
            return Err(format!(
                "account {account} of type {} has a nonzero closing balance of {} in {currency}",
                settings.kind,
                money(balance)
            )
            .into());
        }
    }
    Ok(())
}
