use std::{
    fs,
    path::PathBuf,
    process::Command,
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

const ANNOTATION_COLUMNS: [&str; 12] = [
    "archive_record",
    "month",
    "selected_currency",
    "source_currency",
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "usd_total",
    "exchange_rate",
];

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctregc04-{}-{}",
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
    voucher: &str,
    currency: &str,
    document_number: &str,
    voucher_date: &str,
    document_date: &str,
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
        (5, voucher_date),
        (6, "08"),
        (7, voucher),
        (8, "1"),
        (9, currency),
        (10, "20123456789"),
        (11, "20123456789"),
        (12, "Servicios SAC"),
        (13, "01"),
        (14, document_number),
        (15, document_date),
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
            "0001",
            "MN",
            "F001-001",
            "2025-01-15",
            "2025-01-10",
            "100.00",
            "18.00",
            "118.00",
        ))
        .unwrap();
    writer
        .write_record(archive_row(
            "0002",
            "US",
            "F001-002",
            "2025-01-12",
            "2025-01-11",
            "50.00",
            "9.00",
            "59.00",
        ))
        .unwrap();
    writer
        .write_record(archive_row(
            "0003",
            "MN",
            "F001-003",
            "2025-01-13",
            "2025-01-05",
            "50.00",
            "9.00",
            "59.00",
        ))
        .unwrap();
    writer.flush().unwrap();
    (directory, archive)
}

fn prepare(archive: &PathBuf, currency: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregc04", "preparar"])
        .arg(archive)
        .args(["2025-01", currency])
        .output()
        .unwrap()
}

fn emit(
    archive: &PathBuf,
    annotations: &PathBuf,
    currency: &str,
    order: &str,
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregc04", "emitir"])
        .arg(archive)
        .arg(annotations)
        .args(["2025-01", currency, order])
        .output()
        .unwrap()
}

#[test]
fn prepares_cross_currency_values_and_emits_sorted_small_bimonetary_report() {
    let (directory, archive) = fixture();
    let prepared = prepare(&archive, "US");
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
    let mut annotations = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(annotations.len(), 2);
    assert_eq!(annotations[0].get(0), Some("1"));
    assert_eq!(annotations[1].get(0), Some("3"));
    assert_eq!(annotations[0].get(10), Some(""));

    let annotation_path = directory.join("ctregc04-us.csv");
    let mut writer = csv::Writer::from_path(&annotation_path).unwrap();
    writer.write_record(ANNOTATION_COLUMNS).unwrap();
    for (record, usd_total) in annotations.iter_mut().zip(["27.03", "12.97"]) {
        let mut values = record.iter().map(str::to_owned).collect::<Vec<_>>();
        values[10] = usd_total.to_owned();
        values[11] = "3.700".to_owned();
        writer.write_record(values).unwrap();
    }
    writer.flush().unwrap();

    let output = emit(&archive, &annotation_path, "US", "1");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = directory.join("ctregc04.csv");
    fs::write(&report, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let details = rows
        .iter()
        .filter(|row| row.get(index("record_type")) == Some("purchase"))
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 3);
    assert_eq!(details[0].get(index("voucher")), Some("0001"));
    assert_eq!(details[1].get(index("voucher")), Some("0002"));
    assert_eq!(details[2].get(index("voucher")), Some("0003"));
    assert_eq!(details[0].get(index("subjournal_break")), Some("S"));
    assert_eq!(details[1].get(index("subjournal_break")), Some("N"));
    assert_eq!(details[0].get(index("usd_total")), Some("27.03"));
    assert_eq!(details[0].get(index("exchange_rate")), Some("3.700"));
    assert_eq!(details[0].get(index("usd_status")), Some("completo"));
    assert_eq!(details[1].get(index("usd_status")), Some(""));

    let native_mn = rows
        .iter()
        .find(|row| {
            row.get(index("record_type")) == Some("total")
                && row.get(index("currency")) == Some("MN")
        })
        .unwrap();
    assert_eq!(native_mn.get(index("taxable_base")), Some("150.00"));
    assert_eq!(native_mn.get(index("total_amount")), Some("177.00"));
    let cross_total = rows
        .iter()
        .find(|row| row.get(index("record_type")) == Some("cross_currency_total"))
        .unwrap();
    assert_eq!(cross_total.get(index("usd_total")), Some("40.00"));

    if available("typst", &["--version"]) {
        let pdf = directory.join("ctregc04.pdf");
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctregc04.typ",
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
            assert!(text.contains("T/C"), "{text}");
            assert!(text.contains("3.700"), "{text}");
            assert!(text.contains("completo"), "{text}");
            assert!(text.contains("Subd. 08"), "{text}");
        }
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn carries_stored_us_total_and_keeps_missing_exchange_rate_visible() {
    let (directory, archive) = fixture();
    let prepared = prepare(&archive, "MN");
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let annotation_path = directory.join("ctregc04-mn.csv");
    fs::write(&annotation_path, &prepared.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(prepared.stdout.as_slice());
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(row.get(0), Some("2"));
    assert_eq!(row.get(10), Some("59.00"));

    let output = emit(&archive, &annotation_path, "MN", "2");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let usd_status = headers
        .iter()
        .position(|header| header == "usd_status")
        .unwrap();
    let usd_total = headers
        .iter()
        .position(|header| header == "usd_total")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let us_purchase = rows
        .iter()
        .find(|row| row.get(0) == Some("purchase") && row.get(13) == Some("US"))
        .unwrap();
    assert_eq!(us_purchase.get(usd_total), Some("59.00"));
    assert_eq!(us_purchase.get(usd_status), Some("sin-tipo-cambio"));
    fs::remove_dir_all(directory).unwrap();
}
