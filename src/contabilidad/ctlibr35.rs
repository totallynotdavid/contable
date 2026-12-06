use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    annexes: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    extended_name: &str,
    mode: &str,
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if mode != "RESUMEN" {
        return Err("CTLIBR35 DETALLADO mode is not implemented".into());
    }
    super::libro_inventarios_auxiliares::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        annexes,
        month,
        account_start,
        account_end,
        currency,
        extended_name,
        mode,
        None,
        true,
        false,
        cost_centers,
        document_types,
        out,
    )
}
