use super::{ctregc22, pdb};
use std::{error::Error, ffi::OsString, io::Write, path::Path};

const HEADERS: [&str; 22] = [
    "record_type",
    "parity",
    "source_row",
    "month",
    "voucher_date",
    "subjournal",
    "voucher",
    "purchase_column",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "legacy_document_type",
    "sunat_document_type",
    "document_number",
    "document_date",
    "due_date",
    "taxable_base",
    "igv_amount",
    "total_amount",
    "reference_annex",
    "source",
];

const USAGE: &str = "usage: contable ctcoa01 PURCHASES.csv TABLE_GENERAL.csv YYYY-MM";

pub fn emitir(
    purchases_path: &Path,
    table_general_path: &Path,
    month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc22::validar_mes(month)?;
    let purchases = ctregc22::leer(purchases_path)?;
    let document_types = pdb::leer_tipos_sunat(table_general_path)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (index, row) in purchases.rows.iter().enumerate() {
        if row[ctregc22::MONTH] != month {
            continue;
        }
        let sunat_type = document_types
            .get(&row[ctregc22::DOCUMENT_TYPE])
            .map(String::as_str)
            .unwrap_or_default();
        let record_type = match sunat_type {
            "07" => "credit-note",
            "08" => "debit-note",
            "" => "unclassified",
            _ => "purchase-document",
        };
        writer.write_record([
            record_type,
            "partial",
            &(index + 2).to_string(),
            &row[ctregc22::MONTH],
            &row[ctregc22::VOUCHER_DATE],
            &row[ctregc22::SUBJOURNAL],
            &row[ctregc22::VOUCHER],
            &row[ctregc22::PURCHASE_COLUMN],
            &row[ctregc22::CURRENCY],
            &row[ctregc22::PROVIDER],
            &row[ctregc22::RUC],
            &row[ctregc22::PROVIDER_NAME],
            &row[ctregc22::DOCUMENT_TYPE],
            sunat_type,
            &row[ctregc22::DOCUMENT_NUMBER],
            &row[ctregc22::DOCUMENT_DATE],
            &row[ctregc22::DUE_DATE],
            &row[ctregc22::TAXABLE_BASE],
            &row[ctregc22::IGV_AMOUNT],
            &row[ctregc22::TOTAL_AMOUNT],
            &row[ctregc22::REFERENCE_ANNEX],
            &row[ctregc22::SOURCE],
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn ejecutar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 5 || args[1] != "ctcoa01" {
        return Err(USAGE.into());
    }
    emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        std::io::stdout().lock(),
    )
}
