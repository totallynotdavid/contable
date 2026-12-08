use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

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

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctlist14-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn archive_row(
    month: &str,
    currency: &str,
    voucher: &str,
    provider: &str,
    ruc: &str,
    provider_name: &str,
    base: &str,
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
        (5, "2025-01-15"),
        (6, "08"),
        (7, voucher),
        (8, "1"),
        (9, currency),
        (10, provider),
        (11, ruc),
        (12, provider_name),
        (13, "01"),
        (14, voucher),
        (15, "2025-01-15"),
        (16, "2025-02-14"),
        (17, base),
        (18, "0.00"),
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

fn fixture() -> (PathBuf, PathBuf) {
    let directory = workdir();
    let archive = directory.join("purchases.csv");
    let mut writer = csv::Writer::from_path(&archive).unwrap();
    writer.write_record(ARCHIVE_COLUMNS).unwrap();
    for row in [
        archive_row(
            "2025-01",
            "MN",
            "0001",
            "P001",
            "20111111111",
            "Proveedor Uno SAC",
            "100.00",
            "18.00",
            "118.00",
        ),
        archive_row(
            "2025-02",
            "MN",
            "0002",
            "P001",
            "20111111111",
            "Proveedor Uno SAC",
            "50.00",
            "9.00",
            "59.00",
        ),
        archive_row(
            "2025-02",
            "MN",
            "0003",
            "P002",
            "20222222222",
            "Proveedor Dos SRL",
            "200.00",
            "36.00",
            "236.00",
        ),
        archive_row(
            "2025-02",
            "US",
            "0004",
            "P001",
            "20111111111",
            "Proveedor Uno SAC",
            "10.00",
            "1.80",
            "11.80",
        ),
        archive_row(
            "2025-03",
            "MN",
            "0005",
            "P003",
            "20333333333",
            "Proveedor Tres SA",
            "25.00",
            "4.50",
            "29.50",
        ),
    ] {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
    (directory, archive)
}

fn emit(archive: &Path, start: &str, end: &str, currency: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctlist14"])
        .arg(archive)
        .args([start, end, currency])
        .output()
        .unwrap()
}

#[test]
fn compares_provider_month_totals_and_renders_the_typst_report() {
    let (directory, archive) = fixture();
    let output = emit(&archive, "2025-01", "2025-02", "MN");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(headers.get(index("amount_2025-01")), Some("amount_2025-01"));
    assert_eq!(headers.get(index("amount_2025-02")), Some("amount_2025-02"));

    let providers = rows
        .iter()
        .filter(|row| row.get(index("record_type")) == Some("provider"))
        .collect::<Vec<_>>();
    assert_eq!(providers.len(), 2);
    assert_eq!(providers[0].get(index("provider_code")), Some("P001"));
    assert_eq!(providers[0].get(index("period_total")), Some("177.00"));
    assert_eq!(providers[0].get(index("amount_2025-01")), Some("118.00"));
    assert_eq!(providers[0].get(index("amount_2025-02")), Some("59.00"));
    assert_eq!(providers[1].get(index("provider_code")), Some("P002"));
    assert_eq!(providers[1].get(index("period_total")), Some("236.00"));
    assert_eq!(providers[1].get(index("amount_2025-01")), Some("0.00"));

    let total = rows
        .iter()
        .find(|row| row.get(index("record_type")) == Some("total"))
        .unwrap();
    assert_eq!(total.get(index("source_rows")), Some("3"));
    assert_eq!(total.get(index("period_total")), Some("413.00"));
    assert_eq!(total.get(index("amount_2025-02")), Some("295.00"));

    let report = directory.join("ctlist14.csv");
    fs::write(&report, &output.stdout).unwrap();
    if available("typst", &["--version"]) {
        let pdf = directory.join("ctlist14.pdf");
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctlist14.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(&pdf)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        assert!(fs::metadata(&pdf).unwrap().len() > 0);
        if available("pdftotext", &["-v"]) {
            let extracted = Command::new("pdftotext")
                .args(["-layout"])
                .arg(&pdf)
                .arg("-")
                .output()
                .unwrap();
            assert!(
                extracted.status.success(),
                "{}",
                String::from_utf8_lossy(&extracted.stderr)
            );
            let text = String::from_utf8_lossy(&extracted.stdout);
            assert!(
                text.contains("Comparativo de compras por proveedor"),
                "{text}"
            );
            assert!(text.contains("Proveedor Uno SAC"), "{text}");
            assert!(text.contains("413.00"), "{text}");
        }
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_invalid_or_overwide_month_ranges() {
    let (directory, archive) = fixture();
    for (start, end, expected) in [
        (
            "2025-02",
            "2025-01",
            "start month must be on or before end month",
        ),
        (
            "2025-01",
            "2026-01",
            "month range must contain at most 12 months",
        ),
        ("2025-00", "2025-01", "month must be YYYY-MM"),
    ] {
        let output = emit(&archive, start, end, "MN");
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let output = emit(&archive, "2025-01", "2025-02", "EUR");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("currency must be MN or US"));
    fs::remove_dir_all(directory).unwrap();
}
