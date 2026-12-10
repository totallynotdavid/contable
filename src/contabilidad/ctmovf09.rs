use crate::contabilidad::ctmovi09;
use std::{error::Error, io::Write, path::Path};

pub fn preparar_journal(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    ctmovi09::preparar_journal(path, out)
}

pub fn generar(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctmovi09::generar_sin_credito_fiscal_con_conversion(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header_path,
        details_path,
        rates_path,
        general_tables_path,
        general_settings_path,
        out,
    )
}
