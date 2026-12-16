use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture() -> (PathBuf, Vec<PathBuf>) {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "contable-daot-ventas-{}-{}-{id}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();

    let header = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregv12", "crear"])
        .output()
        .unwrap();
    assert!(
        header.status.success(),
        "{}",
        String::from_utf8_lossy(&header.stderr)
    );
    let mut source = csv::Reader::from_reader(header.stdout.as_slice());
    let headers = source.headers().unwrap().clone();
    let archives = (1..=12)
        .map(|month| directory.join(format!("sales-2025-{month:02}.csv")))
        .collect::<Vec<_>>();

    for (index, path) in archives.iter().enumerate() {
        let month = format!("2025-{:02}", index + 1);
        let mut writer = csv::Writer::from_path(path).unwrap();
        writer.write_record(&headers).unwrap();
        match index {
            0 => writer
                .write_record(record(
                    &headers,
                    &month,
                    "001",
                    "Cliente Uno",
                    "20123456789",
                    "MN",
                    "01",
                    "F001",
                    "0001",
                    "2025-01-10",
                    "100.00",
                    "20.00",
                    "18.00",
                    "138.00",
                    None,
                ))
                .unwrap(),
            1 => {
                writer
                    .write_record(record(
                        &headers,
                        &month,
                        "001",
                        "Cliente Uno",
                        "20123456789",
                        "MN",
                        "01",
                        "F001",
                        "0002",
                        "2025-02-10",
                        "25.00",
                        "5.00",
                        "5.40",
                        "35.40",
                        None,
                    ))
                    .unwrap();
                writer
                    .write_record(record(
                        &headers,
                        &month,
                        "001",
                        "Cliente Uno",
                        "20123456789",
                        "US",
                        "01",
                        "F001",
                        "0003",
                        "2025-02-11",
                        "50.00",
                        "0.00",
                        "9.00",
                        "59.00",
                        Some(["175.00", "0.00", "31.50", "206.50"]),
                    ))
                    .unwrap();
            }
            2 => writer
                .write_record(record(
                    &headers,
                    &month,
                    "001",
                    "Cliente Uno",
                    "20123456789",
                    "MN",
                    "01",
                    "F001",
                    "0004",
                    "2024-12-31",
                    "999.00",
                    "0.00",
                    "0.00",
                    "999.00",
                    None,
                ))
                .unwrap(),
            _ => {}
        }
        writer.flush().unwrap();
    }
    (directory, archives)
}

#[allow(clippy::too_many_arguments)]
fn record(
    headers: &csv::StringRecord,
    accounting_month: &str,
    customer_code: &str,
    customer_name: &str,
    ruc: &str,
    currency: &str,
    document_type: &str,
    series: &str,
    number: &str,
    document_date: &str,
    taxable_base: &str,
    unaffected_base: &str,
    igv: &str,
    total: &str,
    soles_amounts: Option<[&str; 4]>,
) -> Vec<String> {
    let mut row = vec![String::new(); headers.len()];
    let accounting_date = format!("{accounting_month}-15");
    for (name, value) in [
        ("VT_SUBDIA", "08"),
        ("VT_COMPRO", "000001"),
        ("VT_FECDOC", document_date),
        ("VT_TIPDOC", document_type),
        ("VT_SERDOC", series),
        ("VT_NUMDOC", number),
        ("VT_CODMON", currency),
        ("VT_NOMBRE", customer_name),
        ("VT_RUC", ruc),
        ("VT_CODANE", customer_code),
        ("VT_VANEXO", "C"),
    ] {
        let index = headers.iter().position(|header| header == name).unwrap();
        row[index] = value.to_owned();
    }
    let index = headers
        .iter()
        .position(|header| header == "VT_FECCOM")
        .unwrap();
    row[index] = accounting_date;
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    for (suffix, value) in [
        ("AFEC", taxable_base),
        ("INAF", unaffected_base),
        ("IGV", igv),
        ("TOTAL", total),
    ] {
        let name = format!("{prefix}{suffix}");
        let index = headers.iter().position(|header| header == &name).unwrap();
        row[index] = value.to_owned();
    }
    if let Some(amounts) = soles_amounts {
        for (suffix, value) in ["AFEC", "INAF", "IGV", "TOTAL"].into_iter().zip(amounts) {
            let name = format!("VT_MN{suffix}");
            let index = headers.iter().position(|header| header == &name).unwrap();
            row[index] = value.to_owned();
        }
    }
    row
}

fn report(archives: &[PathBuf], mode: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["daot-ventas", "2025", mode])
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
fn summarizes_documents_issued_in_the_year_by_customer_in_soles() {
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
    let foreign_filter = index(&headers, "foreign_customer_filter");
    let currency = index(&headers, "currency");
    let count = index(&headers, "document_count");
    let base = index(&headers, "taxable_base");
    let unaffected = index(&headers, "unaffected_base");
    let igv = index(&headers, "igv");
    let total = index(&headers, "total_amount");
    let document_number = index(&headers, "document_number");

    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][kind], "criteria");
    assert_eq!(&rows[0][months], "12");
    assert_eq!(&rows[0][foreign_filter], "unavailable-in-monthly-archive");
    assert_eq!(&rows[1][kind], "customer_total");
    assert_eq!(&rows[1][currency], "MN");
    assert_eq!(&rows[1][count], "3");
    assert_eq!(&rows[1][base], "300.00");
    assert_eq!(&rows[1][unaffected], "25.00");
    assert_eq!(&rows[1][igv], "54.90");
    assert_eq!(&rows[1][total], "379.90");
    assert!(rows.iter().all(|row| row[document_number].is_empty()));
}

#[test]
fn detail_mode_lists_in_year_documents_and_omits_other_issue_years() {
    let (_directory, archives) = fixture();
    let output = report(&archives, "D");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let number = index(&headers, "document_number");
    let source_currency = index(&headers, "document_currency");
    let details = rows
        .iter()
        .filter(|row| row.get(kind) == Some("detail"))
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 3);
    assert!(details.iter().any(|row| row.get(number) == Some("0001")));
    assert!(details.iter().any(|row| row.get(number) == Some("0003")));
    assert!(details.iter().all(|row| row.get(number) != Some("0004")));
    assert!(
        details
            .iter()
            .any(|row| row.get(source_currency) == Some("US"))
    );
}

#[test]
fn rejects_an_archive_supplied_for_the_wrong_accounting_month() {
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
    let csv_path = directory.join("daot-ventas.csv");
    let template = directory.join("daot-ventas.typ");
    let pdf_path = directory.join("daot-ventas.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/daot-ventas.typ"),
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
