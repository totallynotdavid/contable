use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const PURCHASE_HEADERS: [&str; 35] = [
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
    "pdb_destination",
    "other_taxes_amount",
    "icbper_amount",
    "other_tax_amount",
];

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcoa05-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn purchase(month: &str, ruc: &str, name: &str) -> Vec<String> {
    let mut row = vec![String::new(); PURCHASE_HEADERS.len()];
    row[0] = "purchase".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[9] = "MN".to_owned();
    row[11] = ruc.to_owned();
    row[12] = name.to_owned();
    row
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn public_ctcoa05_route_filters_month_and_groups_x61_suppliers_by_ruc() {
    let directory = fixture_dir();
    let purchases = directory.join("purchases.csv");
    let mut writer = csv::Writer::from_path(&purchases).unwrap();
    writer.write_record(PURCHASE_HEADERS).unwrap();
    for row in [
        purchase("2025-02", "20678901234", "Proveedor Beta"),
        purchase("2025-02", "20123456789", "Proveedor Alpha"),
        purchase("2025-02", "20678901234", "Proveedor Beta"),
        purchase("2025-02", "", "Sin RUC"),
        purchase("2025-03", "20987654321", "Otro Mes SAC"),
    ] {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
    let purchases_before = fs::read(&purchases).unwrap();

    let output = cli(&["ctcoa05", purchases.to_str().unwrap(), "2025-02"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "X61NROREG",
            "X61NRORUC",
            "X61CINTER",
            "X61NOMBRE",
            "X61ESTADO",
        ]
    );
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][0], "1");
    assert_eq!(&rows[0][1], "20123456789");
    assert_eq!(&rows[0][2], "");
    assert_eq!(&rows[0][3], "Proveedor Alpha");
    assert_eq!(&rows[0][4], "");
    assert_eq!(&rows[1][0], "2");
    assert_eq!(&rows[1][1], "20678901234");
    assert_eq!(&rows[1][2], "");
    assert_eq!(&rows[1][3], "Proveedor Beta");
    assert_eq!(&rows[1][4], "");
    assert_eq!(fs::read(&purchases).unwrap(), purchases_before);

    fs::remove_dir_all(directory).unwrap();
}
