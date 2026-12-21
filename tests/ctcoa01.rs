use std::{
    fs,
    path::PathBuf,
    process::Command,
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
        "contable-ctcoa01-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn purchase(month: &str, document_type: &str, currency: &str, voucher: &str) -> Vec<String> {
    let voucher_date = format!("{month}-10");
    let due_date = format!("{month}-28");
    let mut row = vec![String::new(); PURCHASE_HEADERS.len()];
    for (index, value) in [
        (0, "purchase"),
        (1, "partial"),
        (2, month),
        (3, "sin-recalculo"),
        (4, "provision"),
        (5, voucher_date.as_str()),
        (6, "08"),
        (7, voucher),
        (8, "1"),
        (9, currency),
        (10, "P001"),
        (11, "20123456789"),
        (12, "Proveedor SAC"),
        (13, document_type),
        (14, "F001-001"),
        (15, voucher_date.as_str()),
        (16, due_date.as_str()),
        (17, "100.00"),
        (20, "18.00"),
        (23, "118.00"),
    ] {
        row[index] = value.to_owned();
    }
    row
}

fn cli(purchases: &PathBuf, table_general: &PathBuf) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcoa01"])
        .arg(purchases)
        .arg(table_general)
        .arg("2025-02")
        .output()
        .unwrap()
}

#[test]
fn public_ctcoa01_route_filters_month_and_maps_table_06_types() {
    let directory = fixture_dir();
    let purchases = directory.join("purchases.csv");
    let table_general = directory.join("CTG.csv");
    let mut purchase_writer = csv::Writer::from_path(&purchases).unwrap();
    purchase_writer.write_record(PURCHASE_HEADERS).unwrap();
    for row in [
        purchase("2025-02", "01", "MN", "0001"),
        purchase("2025-02", "07", "US", "0002"),
        purchase("2025-02", "08", "MN", "0003"),
        purchase("2025-02", "99", "MN", "0004"),
        purchase("2025-03", "01", "MN", "0005"),
    ] {
        purchase_writer.write_record(row).unwrap();
    }
    purchase_writer.flush().unwrap();

    let mut table_writer = csv::Writer::from_path(&table_general).unwrap();
    table_writer
        .write_record(["_deleted", "TCOD", "TCLAVE", "TDESCRI"])
        .unwrap();
    for (key, name, sunat_code) in [
        ("01", "Factura", "01"),
        ("07", "Nota de credito", "07"),
        ("08", "Nota de debito", "08"),
    ] {
        table_writer
            .write_record(["false", "06", key, &format!("{name:<58}{sunat_code}")])
            .unwrap();
    }
    table_writer
        .write_record(["true", "06", "99", &format!("Deleted type{:<46}09", "")])
        .unwrap();
    table_writer.flush().unwrap();

    let purchases_before = fs::read(&purchases).unwrap();
    let table_before = fs::read(&table_general).unwrap();
    let output = cli(&purchases, &table_general);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    assert_eq!(&rows[0][column("record_type")], "purchase-document");
    assert_eq!(&rows[0][column("sunat_document_type")], "01");
    assert_eq!(&rows[1][column("record_type")], "credit-note");
    assert_eq!(&rows[1][column("sunat_document_type")], "07");
    assert_eq!(&rows[1][column("currency")], "US");
    assert_eq!(&rows[2][column("record_type")], "debit-note");
    assert_eq!(&rows[2][column("sunat_document_type")], "08");
    assert_eq!(&rows[3][column("record_type")], "unclassified");
    assert_eq!(&rows[3][column("sunat_document_type")], "");
    assert!(rows.iter().all(|row| &row[column("parity")] == "partial"));
    assert_eq!(fs::read(&purchases).unwrap(), purchases_before);
    assert_eq!(fs::read(&table_general).unwrap(), table_before);

    fs::remove_dir_all(directory).unwrap();
}
