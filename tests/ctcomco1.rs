use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
}

fn fixture(inconsistent_duplicate: bool, conflicting_snapshot: bool) -> Fixture {
    let directory = loop {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctcomco1-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&directory) {
            Ok(()) => break directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "cannot create fixture directory {}: {error}",
                directory.display()
            ),
        }
    };
    let journal = directory.join("journal.csv");

    let mut writer = csv::Writer::from_path(&journal).unwrap();
    writer
        .write_record([
            "date",
            "subjournal",
            "voucher",
            "currency",
            "account",
            "side",
            "amount",
            "annex",
            "document_type",
            "document_number",
            "document_date",
            "sequence",
            "cash_purchase_register_column",
            "cash_purchase_taxable_base",
            "cash_purchase_unaffected_base",
            "cash_purchase_subtotal",
            "cash_purchase_perception",
            "cash_purchase_total_paid",
            "cash_purchase_cost_center",
            "cash_purchase_area",
            "purchase_provider_name",
            "purchase_ruc",
            "purchase_due_date",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "08",
            "000003",
            "MN",
            "632101",
            "D",
            "1000.00",
            "P001",
            "01",
            "A001",
            "2025-01-10",
            "001",
            "1",
            "1000.00",
            "400.00",
            "1668.00",
            "100.00",
            "1768.00",
            "200",
            "03",
            if conflicting_snapshot {
                "Proveedor distinto"
            } else {
                "Proveedor Uno"
            },
            "20111111111",
            if conflicting_snapshot {
                "2025-02-11"
            } else {
                "2025-02-10"
            },
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "08",
            "000003",
            "MN",
            "639101",
            "D",
            "400.00",
            "P001",
            "01",
            "A001",
            "2025-01-10",
            "002",
            "1",
            "1000.00",
            "400.00",
            if inconsistent_duplicate {
                "1669.00"
            } else {
                "1668.00"
            },
            "100.00",
            if inconsistent_duplicate {
                "1769.00"
            } else {
                "1768.00"
            },
            "200",
            "03",
            "Proveedor Uno",
            "20111111111",
            "2025-02-10",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "08",
            "000003",
            "MN",
            "401101",
            "D",
            "268.00",
            "P001",
            "01",
            "A001",
            "2025-01-10",
            "003",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "Proveedor Uno",
            "20111111111",
            "2025-02-10",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "08",
            "000003",
            "MN",
            "101101",
            "H",
            "1768.00",
            "P001",
            "01",
            "A001",
            "2025-01-10",
            "004",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "Proveedor Uno",
            "20111111111",
            "2025-02-10",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "09",
            "000001",
            "US",
            "632102",
            "D",
            "5000.00",
            "P002",
            "02",
            "B001",
            "2025-01-12",
            "001",
            "2",
            "5000.00",
            "0.00",
            "5900.00",
            "0.00",
            "5900.00",
            "300",
            "04",
            "Proveedor Dos",
            "20222222222",
            "2025-02-12",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-01-15",
            "07",
            "000002",
            "MN",
            "632101",
            "D",
            "200.00",
            "P001",
            "02",
            "C001",
            "2025-01-11",
            "001",
            "3",
            "200.00",
            "0.00",
            "236.00",
            "0.00",
            "236.00",
            "200",
            "03",
            "Proveedor Uno",
            "20111111111",
            "",
        ])
        .unwrap();
    writer
        .write_record([
            "2025-02-01",
            "09",
            "000002",
            "MN",
            "632101",
            "D",
            "300.00",
            "P002",
            "01",
            "FEB001",
            "2025-02-01",
            "001",
            "1",
            "300.00",
            "0.00",
            "354.00",
            "0.00",
            "354.00",
            "300",
            "04",
            "Proveedor Dos",
            "20222222222",
            "2025-03-01",
        ])
        .unwrap();
    writer.flush().unwrap();
    Fixture { directory, journal }
}

fn emitir(fixture: &Fixture, month: &str, order: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcomco1"])
        .arg(&fixture.journal)
        .args([month, order])
        .output()
        .unwrap()
}

fn pdf(csv: &std::path::Path, pdf: &std::path::Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcomco1.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn purchase_numbers(output: &[u8]) -> Vec<String> {
    let mut reader = csv::Reader::from_reader(output);
    let headers = reader.headers().unwrap().clone();
    let record_type = headers
        .iter()
        .position(|field| field == "record_type")
        .unwrap();
    let document_number = headers
        .iter()
        .position(|field| field == "document_number")
        .unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .filter(|row| &row[record_type] == "purchase")
        .map(|row| row[document_number].to_owned())
        .collect()
}

#[test]
fn selects_cash_purchases_deduplicates_base_lines_and_supports_manual_orders() {
    let fixture = fixture(false, false);
    let orders = [
        ("proveedor", ["A001", "C001", "B001"]),
        ("documento", ["A001", "B001", "C001"]),
        ("fecha", ["A001", "C001", "B001"]),
        ("subdiario", ["C001", "A001", "B001"]),
    ];
    let mut report_csv = Vec::new();
    for (order, expected) in orders {
        let output = emitir(&fixture, "2025-01", order);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(purchase_numbers(&output.stdout), expected);
        if order == "proveedor" {
            report_csv = output.stdout;
        }
    }

    let mut reader = csv::Reader::from_reader(report_csv.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|field| field == name).unwrap();
    let record_type = index("record_type");
    let provider_name = index("provider_name");
    let ruc = index("ruc");
    let due_date = index("due_date");
    let taxable = index("taxable_base");
    let unaffected = index("unaffected_base");
    let igv = index("igv");
    let perception = index("perception");
    let total_paid = index("total_paid");
    let currency = index("currency");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let first = rows
        .iter()
        .find(|row| &row[record_type] == "purchase")
        .unwrap();
    assert_eq!(&first[provider_name], "Proveedor Uno");
    assert_eq!(&first[ruc], "20111111111");
    assert_eq!(&first[due_date], "2025-02-10");
    assert_eq!(&first[taxable], "1000.00");
    assert_eq!(&first[unaffected], "400.00");
    assert_eq!(&first[igv], "268.00");
    assert_eq!(&first[perception], "100.00");
    assert_eq!(&first[total_paid], "1768.00");
    let totals = rows
        .iter()
        .filter(|row| &row[record_type] == "total")
        .collect::<Vec<_>>();
    assert_eq!(totals.len(), 2);
    assert_eq!(
        totals.iter().map(|row| &row[currency]).collect::<Vec<_>>(),
        vec!["MN", "US"]
    );

    let csv = fixture.directory.join("purchases.csv");
    fs::write(&csv, report_csv).unwrap();
    let output_pdf = fixture.directory.join("purchases.pdf");
    let compiled = pdf(&csv, &output_pdf);
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    assert!(fs::metadata(output_pdf).unwrap().len() > 0);
}

#[test]
fn reports_empty_months_and_rejects_bad_options_or_conflicting_duplicate_rows() {
    let base_fixture = fixture(false, false);
    let empty = emitir(&base_fixture, "2025-03", "fecha");
    assert!(empty.status.success());
    assert!(purchase_numbers(&empty.stdout).is_empty());
    let csv = base_fixture.directory.join("empty.csv");
    fs::write(&csv, &empty.stdout).unwrap();
    let output_pdf = base_fixture.directory.join("empty.pdf");
    let compiled = pdf(&csv, &output_pdf);
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let invalid_month = emitir(&base_fixture, "2025-13", "fecha");
    assert!(!invalid_month.status.success());
    assert!(invalid_month.stdout.is_empty());
    let invalid_order = emitir(&base_fixture, "2025-01", "other");
    assert!(!invalid_order.status.success());
    assert!(invalid_order.stdout.is_empty());

    let inconsistent_fixture = fixture(true, false);
    let inconsistent = emitir(&inconsistent_fixture, "2025-01", "proveedor");
    assert!(!inconsistent.status.success());
    assert!(inconsistent.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&inconsistent.stderr)
            .contains("duplicate purchase document has inconsistent register values")
    );

    let conflicting_snapshot_fixture = fixture(false, true);
    let conflicting_snapshot = emitir(&conflicting_snapshot_fixture, "2025-01", "proveedor");
    assert!(!conflicting_snapshot.status.success());
    assert!(conflicting_snapshot.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&conflicting_snapshot.stderr).contains(
            "duplicate purchase document has inconsistent register values or identity snapshots"
        )
    );
}
