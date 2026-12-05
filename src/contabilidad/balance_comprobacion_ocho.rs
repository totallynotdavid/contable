use super::balance_comprobacion::{self, Filters};
use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Filters {
            account_start: Some(account_start),
            account_end: Some(account_end),
            currency: Some(currency),
        },
        cost_centers,
        annexes,
        document_types,
        out,
    )
}
