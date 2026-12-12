use crate::contabilidad::{anexos, daot_identidad, daot_ventas};
use std::{
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "year",
    "archive_months",
    "foreign_customer_filter",
    "annex_type",
    "customer_code",
    "ruc",
    "customer_name",
    "person_type",
    "identity_conflict",
    "identity_status",
    "PJSR",
    "PNSN",
    "PNSDOC",
    "document_count",
];

const ARCHIVE_MONTHS: usize = 12;

pub fn consistencia(
    year: &str,
    annexes_path: &Path,
    archives: &[PathBuf],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let customers = daot_ventas::customer_identity_summaries(year, archives)?;
    let identities = anexos::load_pdb_identities(&fs::read(annexes_path)?)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(year))?;
    for customer in customers {
        let identity = identities.get(&("C".to_owned(), customer.code.clone()));
        let review = daot_identidad::revisar_identidad(
            identity,
            &customer.ruc,
            &customer.name,
            customer.identity_conflict,
        );
        if review.estado == "complete" {
            continue;
        }
        writer.write_record([
            "customer".to_owned(),
            "partial".to_owned(),
            year.to_owned(),
            ARCHIVE_MONTHS.to_string(),
            "not-interpreted-atippro".to_owned(),
            "C".to_owned(),
            customer.code,
            review.ruc,
            review.nombre,
            review.tipo_persona,
            if review.conflicto { "S" } else { "N" }.to_owned(),
            review.estado.to_owned(),
            review.pjsr.to_owned(),
            review.pnsn.to_owned(),
            review.pnsdoc.to_owned(),
            customer.document_count.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn criteria_row(year: &str) -> [String; 16] {
    [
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
        String::new(),
    ]
}
