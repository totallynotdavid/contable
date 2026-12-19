use super::ctcpl514::{self, Regimen};
use crate::contabilidad::importes::{cents, money};
use std::{error::Error, io::Write, path::Path};

pub(crate) const PLE_COLUMNS: [&str; 34] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "customer_identity_type",
    "customer_identity_number",
    "customer_name",
    "export_value",
    "taxable_base",
    "base_discount",
    "igv",
    "igv_discount",
    "exempt",
    "unaffected",
    "isc",
    "rice_base",
    "rice_igv",
    "other_concepts_taxes_charges",
    "total",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "contract",
    "exchange_rate_error",
    "payment_method_indicator",
    "state",
];

#[allow(clippy::too_many_arguments)]
pub(crate) fn emitir(
    sales_register: &Path,
    voucher_map: &Path,
    additions: &Path,
    month: &str,
    company_ruc: &str,
    output_dir: &Path,
    regimen: Regimen,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctcpl514::validate_selection(month, company_ruc)?;
    let current_rows =
        ctcpl514::period_records(sales_register, voucher_map, additions, month, regimen)?;
    let rows = to_ple40(&current_rows)?;
    ctcpl514::write_outputs(
        output_dir,
        month,
        company_ruc,
        "00140100001",
        &PLE_COLUMNS,
        &rows,
        out,
    )
}

fn to_ple40(rows: &[Vec<String>]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            if row.len() != ctcpl514::HEADERS.len() {
                return Err(format!("CTCPL514 row {} must contain 35 fields", index + 1).into());
            }
            let combined_other_concepts = cents(&row[22])?
                .checked_add(cents(&row[23])?)
                .ok_or("combined other concepts amount overflow")?;
            let mut legacy = Vec::with_capacity(PLE_COLUMNS.len());
            legacy.extend(row[..22].iter().cloned());
            legacy.push(money(combined_other_concepts));
            legacy.extend(row[24..].iter().cloned());
            if legacy.len() != PLE_COLUMNS.len() {
                return Err(format!("PLE 4.0 row {} has an invalid field count", index + 1).into());
            }
            Ok(legacy)
        })
        .collect()
}
