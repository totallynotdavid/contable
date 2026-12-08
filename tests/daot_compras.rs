use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const ARCHIVE_COLUMNS: [&str; 31] = [
    "record_type",
    "parity",
    "month",
    "recalculation",
    "source",
    "voucher_date",
    "subjournal",
    "voucher",
    "purchase_column",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "taxable_base",
    "unaffected_base",
    "igv_rate",
    "igv_amount",
    "isc_amount",
    "perception_amount",
    "total_amount",
    "reference_annex",
    "deduction_number",
    "deduction_date",
    "deduction_amount",
    "payment_method",
    "external_purchase",
    "external_service_document_number",
];

fn fixture() -> (PathBuf, Vec<PathBuf>) {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "contable-daot-compras-{}-{}-{id}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let archives = (1..=12)
        .map(|month| directory.join(format!("purchases-2025-{month:02}.csv")))
        .collect::<Vec<_>>();

    for (index, path) in archives.iter().enumerate() {
        let month = format!("2025-{:02}", index + 1);
        let mut writer = csv::Writer::from_path(path).unwrap();
        writer.write_record(ARCHIVE_COLUMNS).unwrap();
        if index == 0 {
            writer
                .write_record(archive_row(
                    &month,
                    "P001",
                    "Servicios SAC",
                    "MN",
                    "01",
                    "F001-001",
                    "2025-01-10",
                    "100.00",
                    "20.00",
                    "18.00",
                    "138.00",
                ))
                .unwrap();
            writer
                .write_record(archive_row(
                    &month,
                    "P001",
                    "Servicios SAC",
                    "MN",
                    "RL",
                    "RL-001",
                    "2025-01-11",
                    "900.00",
                    "0.00",
                    "162.00",
                    "1062.00",
                ))
                .unwrap();
            writer
                .write_record(archive_row(
                    &month,
                    "P001",
                    "Servicios SAC",
                    "MN",
                    "RH",
                    "RH-001",
                    "2025-01-12",
                    "700.00",
                    "0.00",
                    "0.00",
                    "700.00",
                ))
                .unwrap();
        } else if index == 1 {
            writer
                .write_record(archive_row(
                    &month,
                    "P001",
                    "Servicios SAC",
                    "MN",
                    "01",
                    "F001-002",
                    "2025-02-10",
                    "25.00",
                    "5.00",
                    "5.40",
                    "35.40",
                ))
                .unwrap();
            writer
                .write_record(archive_row(
                    &month,
                    "P001",
                    "Servicios SAC",
                    "US",
                    "01",
                    "F001-003",
                    "2025-02-11",
                    "50.00",
                    "0.00",
                    "9.00",
                    "59.00",
                ))
                .unwrap();
        }
        writer.flush().unwrap();
    }
    (directory, archives)
}

#[allow(clippy::too_many_arguments)]
fn archive_row(
    month: &str,
    provider: &str,
    name: &str,
    currency: &str,
    document_type: &str,
    document_number: &str,
    document_date: &str,
    taxable_base: &str,
    unaffected_base: &str,
    igv: &str,
    total: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); ARCHIVE_COLUMNS.len()];
    for (index, value) in [
        (0, "purchase"),
        (1, "partial"),
        (2, month),
        (3, "sin-recalculo"),
        (4, "provision"),
        (5, document_date),
        (6, "08"),
        (7, "0001"),
        (8, "1"),
        (9, currency),
        (10, provider),
        (11, "20123456789"),
        (12, name),
        (13, document_type),
        (14, document_number),
        (15, document_date),
        (16, "2025-12-31"),
        (17, taxable_base),
        (18, unaffected_base),
        (19, "18"),
        (20, igv),
        (21, "0.00"),
        (22, "0.00"),
        (23, total),
        (27, "0.00"),
        (29, "N"),
    ] {
        row[index] = value.to_owned();
    }
    row
}

fn report(archives: &[PathBuf], mode: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["daot-compras", "2025", mode])
        .args(archives)
        .output()
        .unwrap()
}

fn rows(output: &Output) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    (headers, reader.records().map(Result::unwrap).collect())
}

fn index(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

#[test]
fn summarizes_twelve_months_by_provider_and_keeps_currencies_separate() {
    let (_directory, archives) = fixture();
    let output = report(&archives, "R");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let months = index(&headers, "archive_months");
    let currency = index(&headers, "currency");
    let count = index(&headers, "purchase_count");
    let base = index(&headers, "taxable_base");
    let unaffected = index(&headers, "unaffected_base");
    let igv = index(&headers, "igv");
    let total = index(&headers, "total_amount");
    let document_number = index(&headers, "document_number");

    assert_eq!(rows.len(), 3);
    assert_eq!(&rows[0][kind], "criteria");
    assert_eq!(&rows[0][months], "12");
    assert_eq!(&rows[1][kind], "supplier_total");
    assert_eq!(&rows[1][currency], "MN");
    assert_eq!(&rows[1][count], "2");
    assert_eq!(&rows[1][base], "125.00");
    assert_eq!(&rows[1][unaffected], "25.00");
    assert_eq!(&rows[1][igv], "23.40");
    assert_eq!(&rows[1][total], "173.40");
    assert_eq!(&rows[2][kind], "supplier_total");
    assert_eq!(&rows[2][currency], "US");
    assert_eq!(&rows[2][count], "1");
    assert_eq!(&rows[2][base], "50.00");
    assert_eq!(&rows[2][total], "59.00");
    assert!(rows.iter().all(|row| row[document_number].is_empty()));
}

#[test]
fn detailed_mode_lists_included_documents_and_omits_rl_and_rh() {
    let (_directory, archives) = fixture();
    let output = report(&archives, "D");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let document_type = index(&headers, "document_type");
    let number = index(&headers, "document_number");
    let details = rows
        .iter()
        .filter(|row| row.get(kind) == Some("detail"))
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 3);
    assert!(
        details
            .iter()
            .all(|row| !matches!(row.get(document_type), Some("RL" | "RH")))
    );
    assert!(
        details
            .iter()
            .any(|row| row.get(number) == Some("F001-001"))
    );
    assert!(
        details
            .iter()
            .any(|row| row.get(number) == Some("F001-003"))
    );
}

#[test]
fn rejects_an_archive_supplied_for_the_wrong_month() {
    let (_directory, mut archives) = fixture();
    archives.swap(0, 1);
    let output = report(&archives, "R");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expected 2025-01"));
}

#[test]
fn renders_a_pdf_when_typst_is_installed() {
    if Command::new("typst").arg("--version").output().is_err() {
        return;
    }
    let (directory, archives) = fixture();
    let output = report(&archives, "R");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = directory.join("daot-compras.csv");
    let template = directory.join("daot-compras.typ");
    let pdf_path = directory.join("daot-compras.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/daot-compras.typ"),
        &template,
    )
    .unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", ".", "--input"])
        .arg(format!(
            "data={}",
            csv_path.file_name().unwrap().to_string_lossy()
        ))
        .arg(template.file_name().unwrap())
        .arg(pdf_path.file_name().unwrap())
        .current_dir(directory)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(fs::read(pdf_path).unwrap().starts_with(b"%PDF-"));
}
