use crate::contabilidad::{comprobantes, consolidacion, periodos, plan_de_cuentas};
use std::{collections::BTreeSet, error::Error, fs, io::Write, path::Path};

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
