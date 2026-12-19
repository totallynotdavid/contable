use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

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

const ANNOTATION_COLUMNS: [&str; 10] = [
    "archive_record",
    "month",
    "voucher_date",
    "subjournal",
    "voucher",
    "currency",
    "provider",
    "document_type",
    "document_number",
    "manual_reintegro_amount",
];

fn workdir() -> PathBuf {
    loop {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctregc45-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&directory) {
            Ok(()) => return directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "cannot create CTREGC45 fixture directory {}: {error}",
                directory.display()
            ),
        }
    }
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn archive_row(
    voucher: &str,
    currency: &str,
    document_number: &str,
    base: &str,
    igv: &str,
    total: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); ARCHIVE_COLUMNS.len()];
    let values = [
        (0, "purchase"),
        (1, "partial"),
        (2, "2025-01"),
        (3, "sin-recalculo"),
        (4, "provision"),
        (5, "2025-01-15"),
        (6, "08"),
        (7, voucher),
        (8, "1"),
        (9, currency),
        (10, "20123456789"),
        (11, "20123456789"),
        (12, "Servicios SAC"),
        (13, "01"),
        (14, document_number),
        (15, "2025-01-14"),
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
    ];
    for (index, value) in values {
        row[index] = value.to_owned();
    }
    row
}

fn fixture() -> (PathBuf, PathBuf) {
    let directory = workdir();
    let archive = directory.join("purchases.csv");
    let mut writer = csv::Writer::from_path(&archive).unwrap();
    writer.write_record(ARCHIVE_COLUMNS).unwrap();
    writer
        .write_record(archive_row(
            "0001", "MN", "F001-001", "100.00", "18.00", "118.00",
        ))
        .unwrap();
    writer
        .write_record(archive_row(
            "0002", "MN", "F001-002", "200.00", "", "236.00",
        ))
        .unwrap();
    writer
        .write_record(archive_row(
            "0003", "US", "F001-003", "50.00", "9.00", "59.00",
        ))
        .unwrap();
    writer.flush().unwrap();
    (directory, archive)
}

fn prepare(archive: &PathBuf, month: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregc45", "preparar"])
        .arg(archive)
        .arg(month)
        .output()
        .unwrap()
}

fn emit(archive: &PathBuf, annotations: &PathBuf, currency: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregc45", "emitir"])
        .arg(archive)
        .arg(annotations)
        .args(["2025-01", currency])
        .output()
        .unwrap()
}

#[test]
fn prepares_manual_values_and_emits_partial_reintegro_workpaper() {
    let (directory, archive) = fixture();
    let prepared = prepare(&archive, "2025-01");
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let mut reader = csv::Reader::from_reader(prepared.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ANNOTATION_COLUMNS
    );
    let mut records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(records.len(), 3);

    let annotations = directory.join("reintegro.csv");
    let mut writer = csv::Writer::from_path(&annotations).unwrap();
    writer.write_record(ANNOTATION_COLUMNS).unwrap();
    for (index, row) in records.drain(..).enumerate() {
        let mut values = row.iter().map(str::to_owned).collect::<Vec<_>>();
        if index == 0 {
            values[9] = "15.25".to_owned();
        }
        writer.write_record(values).unwrap();
    }
    writer.flush().unwrap();

    let output = emit(&archive, &annotations, "MN");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = directory.join("ctregc45.csv");
    fs::write(&report, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(records.len(), 4);
    assert_eq!(records[0].get(index("record_type")), Some("criteria"));
    assert_eq!(records[0].get(index("parity")), Some("partial"));
    assert_eq!(records[1].get(index("voucher")), Some("0001"));
    assert_eq!(
        records[1].get(index("manual_reintegro_amount")),
        Some("15.25")
    );
    assert_eq!(records[1].get(index("reintegro_status")), Some("ingresado"));
    assert_eq!(records[2].get(index("voucher")), Some("0002"));
    assert_eq!(records[2].get(index("manual_reintegro_amount")), Some(""));
    assert_eq!(records[2].get(index("reintegro_status")), Some("sin-dato"));
    assert_eq!(records[3].get(index("taxable_base_total")), Some("300.00"));
    assert_eq!(records[3].get(index("igv_total")), Some(""));
    assert_eq!(
        records[3].get(index("manual_reintegro_total")),
        Some("15.25")
    );
    assert_eq!(
        records[3].get(index("reintegro_status")),
        Some("subtotal-ingresado-1")
    );

    if available("typst", &["--version"]) {
        let pdf = directory.join("ctregc45.pdf");
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctregc45.typ",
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
        assert!(fs::metadata(pdf).unwrap().len() > 0);
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_missing_annotations_for_selected_purchase_rows() {
    let (directory, archive) = fixture();
    let annotations = directory.join("reintegro.csv");
    let mut writer = csv::Writer::from_path(&annotations).unwrap();
    writer.write_record(ANNOTATION_COLUMNS).unwrap();
    writer
        .write_record([
            "1",
            "2025-01",
            "2025-01-15",
            "08",
            "9999",
            "MN",
            "20123456789",
            "01",
            "F001-999",
            "",
        ])
        .unwrap();
    writer.flush().unwrap();

    let output = emit(&archive, &annotations, "MN");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("reintegro CSV is missing"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn distinguishes_duplicate_archive_rows_and_keeps_incomplete_totals_blank() {
    let directory = workdir();
    let archive = directory.join("purchases.csv");
    let row = archive_row("0001", "MN", "F001-001", "100.00", "18.00", "118.00");
    let mut writer = csv::Writer::from_path(&archive).unwrap();
    writer.write_record(ARCHIVE_COLUMNS).unwrap();
    writer.write_record(&row).unwrap();
    writer.write_record(&row).unwrap();
    writer.flush().unwrap();

    let prepared = prepare(&archive, "2025-01");
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let mut reader = csv::Reader::from_reader(prepared.stdout.as_slice());
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(records[0].get(0), Some("1"));
    assert_eq!(records[1].get(0), Some("2"));

    let annotations = directory.join("reintegro.csv");
    let mut writer = csv::Writer::from_path(&annotations).unwrap();
    writer.write_record(ANNOTATION_COLUMNS).unwrap();
    for (index, record) in records.iter().enumerate() {
        let mut values = record.iter().map(str::to_owned).collect::<Vec<_>>();
        values[9] = if index == 0 { "10.00" } else { "20.00" }.to_owned();
        writer.write_record(values).unwrap();
    }
    writer.flush().unwrap();

    let output = emit(&archive, &annotations, "MN");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let manual_index = headers
        .iter()
        .position(|header| header == "manual_reintegro_amount")
        .unwrap();
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(records.len(), 4);
    assert_eq!(records[1].get(manual_index), Some("10.00"));
    assert_eq!(records[2].get(manual_index), Some("20.00"));
    assert_eq!(records[3].get(23), Some("30.00"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_invalid_purchase_dates_before_preparing_annotations() {
    let directory = workdir();
    let archive = directory.join("purchases.csv");
    let mut row = archive_row("0001", "MN", "F001-001", "100.00", "18.00", "118.00");
    row[5] = "2025-02-30".to_owned();
    let mut writer = csv::Writer::from_path(&archive).unwrap();
    writer.write_record(ARCHIVE_COLUMNS).unwrap();
    writer.write_record(row).unwrap();
    writer.flush().unwrap();

    let output = prepare(&archive, "2025-01");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("purchase voucher date is invalid"));
    fs::remove_dir_all(directory).unwrap();
}
