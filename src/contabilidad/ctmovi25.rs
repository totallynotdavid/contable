use crate::contabilidad::consolidacion;
use std::{error::Error, io::Write, path::Path};

pub use super::asientos_apertura::{
    generar, generar_con_equivalencias, generar_y_registrar, validar, validar_con_equivalencias,
};

#[allow(clippy::too_many_arguments)]
pub fn reconstruir_saldos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cutoff: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    reconstruir_saldos_con_tablas_generales(
        periods,
        states,
        journal,
        accounts,
        rates,
        cutoff,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn reconstruir_saldos_con_tablas_generales(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cutoff: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    general_tables: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    consolidacion::reconstruir_saldos_con_tablas_generales(
        periods,
        states,
        journal,
        accounts,
        rates,
        cutoff,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        general_tables,
        out,
    )
}
