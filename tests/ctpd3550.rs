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
        "contable-ctpd3550-{}-{}-{id}",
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
        let mut writer = csv::Writer::from_path(path).unwrap();
        writer.write_record(&headers).unwrap();
        match index {
            0 => writer
                .write_record(record(
                    &headers,
                    "01",
                    "F001",
                    "0001",
                    "2025-01-10",
                    "Cliente Uno",
                    "20123456789",
                    "118.00",
                    "100.00",
                    "0.00",
                    "0.00",
                    "18.00",
                ))
                .unwrap(),
            1 => writer
                .write_record(record(
                    &headers,
                    "01",
                    "F001",
                    "OLD-01",
                    "2024-12-31",
                    "Cliente Uno",
                    "20123456789",
                    "59.00",
                    "50.00",
                    "0.00",
                    "0.00",
                    "9.00",
                ))
                .unwrap(),
            2 => writer
                .write_record(record(
                    &headers,
                    "07",
                    "F001",
                    "0002",
                    "2025-03-12",
                    "Cliente Dos",
                    "20987654321",
                    "-59.00",
                    "-50.00",
                    "0.00",
                    "0.00",
                    "-9.00",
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
    document_type: &str,
    series: &str,
    number: &str,
    date: &str,
    customer: &str,
    ruc: &str,
    total: &str,
    taxable: &str,
    exports: &str,
    unaffected: &str,
    igv: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); headers.len()];
    for (name, value) in [
        ("VT_SUBDIA", "01"),
        ("VT_COMPRO", "000001"),
        ("VT_FECCOM", date),
        ("VT_FECDOC", date),
        ("VT_TIPDOC", document_type),
        ("VT_SERDOC", series),
        ("VT_NUMDOC", number),
        ("VT_CODMON", "MN"),
        ("VT_NOMBRE", customer),
        ("VT_RUC", ruc),
        ("VT_MNTOTAL", total),
        ("VT_MNAFEC", taxable),
        ("VT_MNEXPO", exports),
        ("VT_MNINAF", unaffected),
        ("VT_MNIGV", igv),
    ] {
        let index = headers.iter().position(|header| header == name).unwrap();
        row[index] = value.to_owned();
    }
    row
}

fn report(archives: &[PathBuf]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctpd3550", "2025", "20123456789"])
        .args(archives);
    command.output().unwrap()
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
fn summarizes_year_documents_and_marks_months_without_sales() {
    let (directory, archives) = fixture();
    let inputs = archives
        .iter()
        .enumerate()
        .map(|(index, path)| {
            if index == 1 {
                // This document is outside the selected exercise year.
                path.clone()
            } else if index == 0 || index == 2 {
                path.clone()
            } else {
                PathBuf::from("-")
            }
        })
        .collect::<Vec<_>>();
    let output = report(&inputs);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (headers, rows) = rows(&output);
    let kind = index(&headers, "record_type");
    let month = index(&headers, "month");
    let document_type = index(&headers, "document_type");
    let series = index(&headers, "series");
    let number = index(&headers, "document_number");
    let total = index(&headers, "total_sales_mn");
    let taxable = index(&headers, "taxable_sales_mn");
    let export = index(&headers, "export_sales_mn");
    let customer = index(&headers, "customer_name");

    assert_eq!(rows[0].get(kind), Some("criteria"));
    let missing = rows
        .iter()
        .filter(|row| row.get(kind) == Some("missing_month"));
    let missing = missing.map(|row| row[month].to_owned()).collect::<Vec<_>>();
    assert_eq!(
        missing,
        ["02", "04", "05", "06", "07", "08", "09", "10", "11", "12"]
    );

    let details = rows
        .iter()
        .filter(|row| row.get(kind) == Some("detail"))
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][number], "0001");
    assert_eq!(&details[0][month], "01");
    assert_eq!(&details[0][customer], "Cliente Uno");
    assert_eq!(&details[0][export], "0.00");
    assert_eq!(&details[1][number], "0002");
    assert_eq!(&details[1][month], "03");
    assert_eq!(&details[1][total], "-59.00");

    let summaries = rows
        .iter()
        .filter(|row| row.get(kind) == Some("monthly_summary"))
        .collect::<Vec<_>>();
    assert_eq!(summaries.len(), 2);
    assert_eq!(&summaries[0][document_type], "01");
    assert_eq!(&summaries[0][series], "F001");
    assert_eq!(&summaries[0][month], "01");
    assert_eq!(&summaries[0][total], "118.00");
    assert_eq!(&summaries[0][taxable], "100.00");

    let annual = rows
        .iter()
        .find(|row| row.get(kind) == Some("annual_total"))
        .unwrap();
    assert_eq!(&annual[total], "59.00");
    assert_eq!(&annual[taxable], "50.00");
    assert!(!rows.iter().any(|row| row.get(number) == Some("OLD-01")));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_invalid_ruc_and_incomplete_month_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctpd3550", "2025", "123", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-", "-",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("company RUC must contain eleven digits")
    );

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpd3550", "2025", "20123456789"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ctpd3550 YYYY RUC SALES_01.csv"));
}

#[test]
fn renders_a_pdf_when_typst_is_installed() {
    if Command::new("typst").arg("--version").output().is_err() {
        return;
    }
    let (directory, archives) = fixture();
    let inputs = archives
        .iter()
        .enumerate()
        .map(|(index, path)| {
            if index == 0 || index == 2 {
                path.clone()
            } else {
                PathBuf::from("-")
            }
        })
        .collect::<Vec<_>>();
    let output = report(&inputs);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = directory.join("ctpd3550.csv");
    let template = directory.join("ctpd3550.typ");
    let pdf_path = directory.join("ctpd3550.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctpd3550.typ"),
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
        .current_dir(&directory)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(fs::read(pdf_path).unwrap().starts_with(b"%PDF-"));
    fs::remove_dir_all(directory).unwrap();
}
