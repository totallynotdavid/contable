use super::ctcpl533::{self, PLERecord};
use crate::contabilidad::importes::{cents, money};
use std::{error::Error, io::Write, path::Path};

pub(crate) const PLE_COLUMNS: [&str; 41] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "dua_year",
    "document_number",
    "document_number_end",
    "identity_type",
    "identity_number",
    "supplier_name",
    "taxable_base_1",
    "igv_1",
    "taxable_base_2",
    "igv_2",
    "taxable_base_3",
    "igv_3",
    "unaffected_amount",
    "isc",
    "other_concepts_taxes_charges",
    "total_amount",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_customs_office",
    "reference_number",
    "detraction_date",
    "detraction_number",
    "retention_indicator",
    "goods_service_type",
    "contract_project",
    "exchange_rate_error",
    "unlocated_supplier_error",
    "igv_exemption_renunciation_error",
    "dni_ruc_error",
    "payment_method_indicator",
    "state",
];

#[allow(clippy::too_many_arguments)]
pub fn emitir(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        company_ruc,
        output_dir,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn emitir_con_cuentas(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    journal: &Path,
    accounts: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        company_ruc,
        output_dir,
        Some((journal, accounts)),
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn emitir_interno(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    account_defaults: Option<(&Path, &Path)>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }

    let current_records = match account_defaults {
        Some((journal, accounts)) => ctcpl533::build_records_con_cuentas(
            purchase_register,
            additions,
            voucher_map,
            metadata_path,
            month,
            currency,
            false,
            true,
            journal,
            accounts,
        )?,
        None => ctcpl533::build_records(
            purchase_register,
            additions,
            voucher_map,
            metadata_path,
            month,
            currency,
            false,
            true,
        )?,
    };
    let records = to_ple40(&current_records)?;
    let text = ple_text(&records)?;
    let review = review_csv(&records)?;
    let period = month.replace('-', "");
    let information = if records.is_empty() { "0" } else { "1" };
    let stem = format!("LE{company_ruc}{period}00080100001{information}11");
    let text_path = output_dir.join(format!("{stem}.TXT"));
    let review_path = output_dir.join(format!("{stem}-review.csv"));
    ctcpl533::write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

fn to_ple40(records: &[PLERecord]) -> Result<Vec<PLERecord>, Box<dyn Error>> {
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            if record.len() != ctcpl533::PLE_COLUMNS.len() {
                return Err(format!("CTCPL533 row {} must contain 42 fields", index + 1).into());
            }
            let combined_other_concepts = cents(&record[21])?
                .checked_add(cents(&record[22])?)
                .ok_or("combined other concepts amount overflow")?;
            let mut legacy = Vec::with_capacity(PLE_COLUMNS.len());
            legacy.extend(record[..21].iter().cloned());
            legacy.push(money(combined_other_concepts));
            legacy.extend(record[23..41].iter().cloned());
            legacy.push(record[41].clone());
            if legacy.len() != PLE_COLUMNS.len() {
                return Err(format!("PLE 4.0 row {} has an invalid field count", index + 1).into());
            }
            Ok(legacy)
        })
        .collect()
}

fn ple_text(records: &[PLERecord]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    for (index, record) in records.iter().enumerate() {
        if record.len() != PLE_COLUMNS.len() {
            return Err(format!("PLE 4.0 row {} must contain 41 fields", index + 1).into());
        }
        if !matches!(record[40].as_str(), "0" | "1" | "6" | "7" | "9") {
            return Err(format!("PLE 4.0 row {} has an invalid state", index + 1).into());
        }
        output.extend_from_slice(record.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    Ok(output)
}

fn review_csv(records: &[PLERecord]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(PLE_COLUMNS)?;
    for record in records {
        writer.write_record(record)?;
    }
    Ok(writer.into_inner()?)
}
