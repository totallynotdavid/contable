use super::{ctmovi07, ctmovi09, parametros_generales};
use std::{error::Error, path::Path};

pub fn preparar_journal(
    journal_path: &Path,
    out: impl std::io::Write,
) -> Result<(), Box<dyn Error>> {
    ctmovi07::preparar_journal_para_modulo(journal_path, "CTMOVI31", out)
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
    sispag_suppliers_path: &Path,
    orders_path: &Path,
    receipts_path: &Path,
    receipt_lines_path: &Path,
    selected_receipts_path: &Path,
    company: &str,
    order_number: &str,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    out: impl std::io::Write,
) -> Result<(), Box<dyn Error>> {
    let general_settings_path = general_settings_path
        .ok_or("CTMOVI31 requires --system-settings with a raw CTG.csv export")?;
    parametros_generales::exigir_valor(general_settings_path, "SISPAG", "S")?;
    validar_proveedor_sispag(sispag_suppliers_path, header_path)?;

    ctmovi07::generar_para_modulo(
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
        orders_path,
        receipts_path,
        receipt_lines_path,
        selected_receipts_path,
        company,
        order_number,
        rates_path,
        general_tables_path,
        Some(general_settings_path),
        "ctmovi31",
        out,
    )
}

fn validar_proveedor_sispag(
    path: &Path,
    purchase_header_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let purchase_header = ctmovi09::read_purchase_header(purchase_header_path)?;
    let provider_code = purchase_header["provider"].trim();
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(["provider"]) {
        return Err("SISPAG supplier CSV columns must be provider".into());
    }
    let mut found = false;
    let mut seen = std::collections::HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let record = result?;
        if record.len() != 1 {
            return Err(format!("row {}: invalid SISPAG supplier row", index + 2).into());
        }
        let provider = record[0].trim();
        if provider.is_empty() {
            return Err(format!("row {}: SISPAG provider is required", index + 2).into());
        }
        if !seen.insert(provider.to_owned()) {
            return Err(format!("row {}: duplicate SISPAG provider {provider}", index + 2).into());
        }
        found |= provider == provider_code;
    }
    if !found {
        return Err(format!("provider {provider_code} is not registered in SISPAG").into());
    }
    Ok(())
}
