use super::asientos_apertura;
use std::{error::Error, io::Write, path::Path};

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    writeln!(out, "source_account,target_account")?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn validar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    asientos_apertura::validar_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        opening_date,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    currency: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    asientos_apertura::generar_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        opening_date,
        currency,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar_por_moneda(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    mn_output: &Path,
    us_output: &Path,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    asientos_apertura::generar_con_equivalencias_por_moneda(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        opening_date,
        mn_output,
        us_output,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        out,
    )
}
