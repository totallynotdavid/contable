use crate::contabilidad::ctpres12::{self, VarianceConvention};
use std::{error::Error, io::Write, path::Path};

pub type Selection<'a> = ctpres12::Selection<'a>;

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    centers_path: Option<&Path>,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctpres12::emitir_con_variance(
        budget_path,
        journal_path,
        accounts_path,
        centers_path,
        rates_path,
        selection,
        VarianceConvention::ExecutionMinusBudget,
        out,
    )
}
