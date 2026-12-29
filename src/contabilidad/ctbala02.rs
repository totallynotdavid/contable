use super::balance_comprobacion;
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub level: &'a str,
    pub currency: &'a str,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    balance_comprobacion::emitir_por_nivel(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.month,
        selection.level,
        selection.currency,
        cost_centers,
        annexes,
        document_types,
        true,
        out,
    )
}
