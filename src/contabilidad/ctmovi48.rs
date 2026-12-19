use std::{error::Error, io::Write, path::Path};

pub fn preparar_journal(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    super::ctmovi38::preparar_journal_para_modulo(path, "ctmovi48", out)
}

#[allow(clippy::too_many_arguments)]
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
    parts_path: &Path,
    selected_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    document_date_start: &str,
    document_date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctmovi38::generar_por_fecha_documento(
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
        parts_path,
        selected_path,
        rates_path,
        general_tables_path,
        general_settings_path,
        document_date_start,
        document_date_end,
        out,
    )
}
