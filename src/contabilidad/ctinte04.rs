use std::{error::Error, io::Write, path::Path};

pub fn consolidar(
    month: &str,
    companies_manifest: &Path,
    target_accounts: &Path,
    voucher_map: &Path,
    journal_output: &Path,
    states_output: &Path,
    applied_map_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctinte03::consolidar_independientes(
        month,
        companies_manifest,
        target_accounts,
        voucher_map,
        journal_output,
        states_output,
        applied_map_output,
        out,
    )
}
