use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const ARCHIVE_HEADERS: [&str; 31] = [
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

fn fixture() -> (PathBuf, PathBuf, Vec<PathBuf>) {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctpdt01-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    let annexes = directory.join("annexes.csv");
    fs::write(&annexes, "type,code,name,reference,ruc,currency,status\n").unwrap();

    let archives = (1..=12)
        .map(|month| directory.join(format!("purchases-2025-{month:02}.csv")))
        .collect::<Vec<_>>();
    for (index, path) in archives.iter().enumerate() {
        let month = format!("2025-{:02}", index + 1);
        let mut writer = csv::Writer::from_path(path).unwrap();
        writer.write_record(ARCHIVE_HEADERS).unwrap();
        if index == 0 {
            let mut row = vec![String::new(); ARCHIVE_HEADERS.len()];
            for (field, value) in [
                (0, "purchase"),
                (1, "partial"),
                (2, month.as_str()),
                (3, "sin-recalculo"),
                (4, "provision"),
                (5, "2025-01-10"),
                (6, "08"),
                (7, "0001"),
                (8, "1"),
                (9, "MN"),
                (10, "P001"),
                (11, "20123456789"),
                (12, "Servicios SAC"),
                (13, "01"),
                (14, "F001-001"),
                (15, "2025-01-10"),
                (16, "2025-12-31"),
                (17, "100.00"),
                (18, "20.00"),
                (19, "18.00"),
                (20, "18.00"),
                (21, "0.00"),
                (22, "0.00"),
                (23, "138.00"),
                (27, "0.00"),
                (29, "N"),
            ] {
                row[field] = value.to_owned();
            }
            writer.write_record(row).unwrap();
        }
        writer.flush().unwrap();
    }
    (directory, annexes, archives)
}

#[test]
fn public_ctpdt01_route_checks_supplier_identity_and_preserves_inputs() {
    let (directory, annexes, archives) = fixture();
    let annexes_before = fs::read(&annexes).unwrap();
    let archives_before = archives
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctpdt01", "consistencia", "2025"])
        .arg(&annexes)
        .args(&archives)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][index("record_type")], "criteria");
    assert_eq!(&rows[0][index("parity")], "partial");
    assert_eq!(&rows[1][index("record_type")], "supplier");
    assert_eq!(&rows[1][index("provider")], "P001");
    assert_eq!(&rows[1][index("identity_status")], "missing-person-data");
    assert_eq!(fs::read(&annexes).unwrap(), annexes_before);
    for (path, original) in archives.iter().zip(archives_before) {
        assert_eq!(fs::read(path).unwrap(), original);
    }

    fs::remove_dir_all(directory).unwrap();
}
