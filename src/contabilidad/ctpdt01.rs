use crate::contabilidad::{anexos, ctregc22, ctregc23, daot_identidad};
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "year",
    "archive_months",
    "foreign_provider_filter",
    "provider",
    "ruc",
    "provider_name",
    "person_type",
    "identity_conflict",
    "identity_status",
    "PJSR",
    "PNSN",
    "PNSDOC",
    "purchase_count",
];

const ARCHIVE_MONTHS: usize = 12;

#[derive(Default)]
struct Supplier {
    ruc: String,
    name: String,
    identity_conflict: bool,
    purchase_count: u64,
}

pub fn consistencia(
    year: &str,
    annexes_path: &Path,
    archives: &[PathBuf],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(year, archives.len())?;
    let identities = anexos::load_pdb_identities(&fs::read(annexes_path)?)?;
    let mut suppliers = BTreeMap::<String, Supplier>::new();

    for (index, path) in archives.iter().enumerate() {
        let expected_month = format!("{year}-{:02}", index + 1);
        let archive = ctregc22::leer(path)?;
        for (row_index, row) in archive.rows.iter().enumerate() {
            if row[ctregc22::MONTH] != expected_month {
                return Err(format!(
                    "{} row {} belongs to {}, expected {expected_month}",
                    path.display(),
                    row_index + 2,
                    row[ctregc22::MONTH]
                )
                .into());
            }
            let document_type = row[ctregc22::DOCUMENT_TYPE].trim();
            if document_type.eq_ignore_ascii_case("RL") || document_type.eq_ignore_ascii_case("RH")
            {
                continue;
            }
            ctregc23::validar_compra(row)
                .map_err(|error| format!("{} row {}: {error}", path.display(), row_index + 2))?;

            let provider = row[ctregc22::PROVIDER].trim();
            if provider.is_empty() {
                return Err(format!(
                    "{} row {} has no provider code",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            let supplier = suppliers.entry(provider.to_owned()).or_default();
            merge_field(
                &mut supplier.ruc,
                row[ctregc22::RUC].trim(),
                &mut supplier.identity_conflict,
            );
            merge_field(
                &mut supplier.name,
                row[ctregc22::PROVIDER_NAME].trim(),
                &mut supplier.identity_conflict,
            );
            supplier.purchase_count = supplier
                .purchase_count
                .checked_add(1)
                .ok_or("supplier purchase count overflows")?;
        }
    }

    let mut suppliers = suppliers.into_iter().collect::<Vec<_>>();
    suppliers.sort_by_key(|(code, supplier)| {
        let identity = identities.get(&("P".to_owned(), code.clone()));
        (
            identity
                .map(|value| value.name.trim().to_lowercase())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| supplier.name.to_lowercase()),
            code.clone(),
        )
    });

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria".to_owned(),
        "partial".to_owned(),
        year.to_owned(),
        ARCHIVE_MONTHS.to_string(),
        "not-interpreted-atippro".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ])?;

    for (code, supplier) in suppliers {
        let identity = identities.get(&("P".to_owned(), code.clone()));
        let review = daot_identidad::revisar_identidad(
            identity,
            &supplier.ruc,
            &supplier.name,
            supplier.identity_conflict,
        );
        if review.estado == "complete" {
            continue;
        }
        writer.write_record([
            "supplier".to_owned(),
            "partial".to_owned(),
            year.to_owned(),
            ARCHIVE_MONTHS.to_string(),
            "not-interpreted-atippro".to_owned(),
            code,
            review.ruc,
            review.nombre,
            review.tipo_persona,
            if review.conflicto { "S" } else { "N" }.to_owned(),
            review.estado.to_owned(),
            review.pjsr.to_owned(),
            review.pnsn.to_owned(),
            review.pnsdoc.to_owned(),
            supplier.purchase_count.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_selection(year: &str, archive_count: usize) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be YYYY".into());
    }
    if archive_count != ARCHIVE_MONTHS {
        return Err("provide one purchase archive for each month, January through December".into());
    }
    Ok(())
}

fn merge_field(current: &mut String, incoming: &str, conflict: &mut bool) {
    if incoming.is_empty() {
        return;
    }
    if current.is_empty() {
        current.push_str(incoming);
    } else if current != incoming {
        *conflict = true;
    }
}
