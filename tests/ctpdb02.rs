use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const ANNEX_HEADERS: [&str; 13] = [
    "type",
    "code",
    "name",
    "reference",
    "ruc",
    "currency",
    "status",
    "person_type",
    "paternal_surname",
    "maternal_surname",
    "given_names",
    "identity_document_type",
    "identity_document_number",
];

const SUBJOURNAL_HEADERS: [&str; 5] = [
    "subjournal",
    "igv_rate",
    "register_column",
    "pdb_destination",
    "external_sale",
];

struct Fixture {
    directory: PathBuf,
    sales: PathBuf,
    annexes: PathBuf,
    table_general: PathBuf,
    subjournals: PathBuf,
    original_inputs: Vec<(PathBuf, Vec<u8>)>,
}

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctpdb02-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn fixture() -> Fixture {
    let directory = fixture_dir();
    let sales = directory.join("sales.csv");
    let annexes = directory.join("annexes.csv");
    let table_general = directory.join("CTG.csv");
    let subjournals = directory.join("sales-subjournals.csv");

    let template = run(&["ctregv12", "crear"]);
    assert_success(&template);
    let mut template_reader = csv::Reader::from_reader(template.stdout.as_slice());
    let headers = template_reader.headers().unwrap().clone();
    let mut sales_writer = csv::Writer::from_path(&sales).unwrap();
    sales_writer.write_record(&headers).unwrap();
    for row in [
        sale_row(
            &headers,
            "0001",
            "2025-01-10",
            "01",
            "C001",
            "Zeta Cliente SAC",
            "20123456789",
            "MN",
            "100.00",
            "18.00",
            "118.00",
            "0.00",
            "0.00",
            "0.00",
        ),
        sale_row(
            &headers,
            "0002",
            "2025-01-15",
            "01",
            "C001",
            "Zeta Cliente SAC",
            "20123456789",
            "MN",
            "50.00",
            "9.00",
            "59.00",
            "0.00",
            "0.00",
            "0.00",
        ),
        sale_row(
            &headers,
            "0003",
            "2025-01-20",
            "02",
            "C001",
            "Zeta Cliente SAC",
            "20123456789",
            "US",
            "0.00",
            "0.00",
            "0.00",
            "50.00",
            "9.00",
            "59.00",
        ),
        sale_row(
            &headers,
            "0004",
            "2025-01-22",
            "01",
            "C001",
            "Zeta Cliente SAC",
            "20123456789",
            "MN",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
            "0.00",
        ),
        sale_row(
            &headers,
            "0005",
            "2025-01-24",
            "01",
            "C002",
            "Alfa Cliente SAC",
            "",
            "MN",
            "20.00",
            "3.60",
            "23.60",
            "0.00",
            "0.00",
            "0.00",
        ),
        sale_row(
            &headers,
            "0006",
            "2025-02-01",
            "01",
            "C001",
            "Zeta Cliente SAC",
            "20123456789",
            "MN",
            "999.00",
            "179.82",
            "1178.82",
            "0.00",
            "0.00",
            "0.00",
        ),
    ] {
        sales_writer.write_record(row).unwrap();
    }
    sales_writer.flush().unwrap();

    let mut annex_writer = csv::Writer::from_path(&annexes).unwrap();
    annex_writer.write_record(ANNEX_HEADERS).unwrap();
    annex_writer
        .write_record([
            "C",
            "C001",
            "Zeta Cliente SAC",
            "",
            "20123456789",
            "MN",
            "V",
            "J",
            "",
            "",
            "",
            "",
            "",
        ])
        .unwrap();
    annex_writer
        .write_record([
            "C",
            "C002",
            "Alfa Cliente SAC",
            "",
            "",
            "MN",
            "V",
            "J",
            "",
            "",
            "",
            "",
            "",
        ])
        .unwrap();
    annex_writer.flush().unwrap();

    let mut table_writer = csv::Writer::from_path(&table_general).unwrap();
    table_writer
        .write_record(["_deleted", "TCOD", "TCLAVE", "TDESCRI"])
        .unwrap();
    table_writer
        .write_record(["false", "06", "01", &format!("Factura{:<51}01", "")])
        .unwrap();
    table_writer.flush().unwrap();

    let mut subjournal_writer = csv::Writer::from_path(&subjournals).unwrap();
    subjournal_writer.write_record(SUBJOURNAL_HEADERS).unwrap();
    subjournal_writer
        .write_record(["01", "18", "1", "D1", "N"])
        .unwrap();
    subjournal_writer
        .write_record(["02", "18", "1", "D2", "S"])
        .unwrap();
    subjournal_writer.flush().unwrap();

    let original_inputs = [&sales, &annexes, &table_general, &subjournals]
        .into_iter()
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    Fixture {
        directory,
        sales,
        annexes,
        table_general,
        subjournals,
        original_inputs,
    }
}

#[allow(clippy::too_many_arguments)]
fn sale_row(
    headers: &csv::StringRecord,
    number: &str,
    date: &str,
    subjournal: &str,
    customer: &str,
    name: &str,
    ruc: &str,
    currency: &str,
    mn_taxable: &str,
    mn_igv: &str,
    mn_total: &str,
    us_taxable: &str,
    us_igv: &str,
    us_total: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); headers.len()];
    for field in [
        "VT_MNAFEC",
        "VT_MNINAF",
        "VT_MNEXPO",
        "VT_MNIGV",
        "VT_MNISC",
        "VT_MNOTR",
        "VT_MDESCT",
        "VT_MNICBPER",
        "VT_MNTOTAL",
        "VT_USAFEC",
        "VT_USINAF",
        "VT_USEXPO",
        "VT_USIGV",
        "VT_USISC",
        "VT_USOTR",
        "VT_UDESCT",
        "VT_USICBPER",
        "VT_USTOTAL",
    ] {
        set(&mut row, headers, field, "0.00");
    }
    for (field, value) in [
        ("VT_TIPDOC", "01"),
        ("VT_SERDOC", "F001"),
        ("VT_NUMDOC", number),
        ("VT_FECCOM", date),
        ("VT_FECDOC", date),
        ("VT_SUBDIA", subjournal),
        ("VT_COMPRO", number),
        ("VT_CODMON", currency),
        ("VT_CODANE", customer),
        ("VT_VANEXO", "C"),
        ("VT_NOMBRE", name),
        ("VT_RUC", ruc),
        ("VT_MNAFEC", mn_taxable),
        ("VT_MNIGV", mn_igv),
        ("VT_MNTOTAL", mn_total),
        ("VT_USAFEC", us_taxable),
        ("VT_USIGV", us_igv),
        ("VT_USTOTAL", us_total),
    ] {
        set(&mut row, headers, field, value);
    }
    row
}

fn set(row: &mut [String], headers: &csv::StringRecord, name: &str, value: &str) {
    let index = headers.iter().position(|header| header == name).unwrap();
    row[index] = value.to_owned();
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn records(output: &Output) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    (headers, reader.records().map(Result::unwrap).collect())
}

fn index(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

fn cell(row: &csv::StringRecord, index: usize) -> &str {
    row.get(index).unwrap()
}

fn args(fixture: &Fixture, command: Option<&str>) -> Vec<String> {
    let mut result = vec!["ctpdb02".to_owned()];
    if let Some(command) = command {
        result.push(command.to_owned());
    }
    result.extend([
        fixture.sales.display().to_string(),
        fixture.annexes.display().to_string(),
        fixture.table_general.display().to_string(),
        fixture.subjournals.display().to_string(),
        "2025-01".to_owned(),
        "20100017491".to_owned(),
    ]);
    result
}

#[test]
fn public_ctpdb02_routes_filter_summarize_search_and_check_customers() {
    let fixture = fixture();
    let report_args = args(&fixture, None);
    let report = run(&report_args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_success(&report);
    let (headers, rows) = records(&report);
    let kind = index(&headers, "record_type");
    let customer = index(&headers, "customer");
    let destination = index(&headers, "pdb_destination");
    let external_sale = index(&headers, "external_sale");
    let total_mn = index(&headers, "total_mn");
    let total_us = index(&headers, "total_us");
    let document_count = index(&headers, "document_count");

    assert_eq!(cell(&rows[0], kind), "criteria");
    assert_eq!(cell(&rows[0], 1), "partial");
    assert_eq!(
        rows.iter()
            .filter(|row| cell(row, kind) == "customer_summary")
            .count(),
        3
    );
    assert_eq!(
        rows.iter()
            .filter(|row| cell(row, kind) == "detail")
            .count(),
        4
    );
    assert_eq!(
        rows.iter()
            .filter(|row| cell(row, kind) == "excluded_zero_total")
            .count(),
        1
    );
    assert!(
        !rows
            .iter()
            .any(|row| { cell(row, index(&headers, "document_number")) == "0006" })
    );

    let mn_summary = rows
        .iter()
        .find(|row| {
            cell(row, kind) == "customer_summary"
                && cell(row, customer) == "C001"
                && cell(row, destination) == "D1"
        })
        .unwrap();
    assert_eq!(cell(mn_summary, total_mn), "177.00");
    assert_eq!(cell(mn_summary, total_us), "0.00");
    assert_eq!(cell(mn_summary, document_count), "2");
    assert_eq!(cell(mn_summary, external_sale), "N");

    let us_summary = rows
        .iter()
        .find(|row| {
            cell(row, kind) == "customer_summary"
                && cell(row, customer) == "C001"
                && cell(row, destination) == "D2"
        })
        .unwrap();
    assert_eq!(cell(us_summary, total_mn), "0.00");
    assert_eq!(cell(us_summary, total_us), "59.00");
    assert_eq!(cell(us_summary, document_count), "1");
    assert_eq!(cell(us_summary, external_sale), "S");

    let zero = rows
        .iter()
        .find(|row| cell(row, kind) == "excluded_zero_total")
        .unwrap();
    assert_eq!(cell(zero, index(&headers, "document_number")), "0004");

    let ordered_args = args(&fixture, Some("ordenar"));
    let ordered = run(&ordered_args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_success(&ordered);
    let (ordered_headers, ordered_rows) = records(&ordered);
    let ordered_kind = index(&ordered_headers, "record_type");
    let ordered_summaries = ordered_rows
        .iter()
        .filter(|row| cell(row, ordered_kind) == "customer_summary")
        .collect::<Vec<_>>();
    assert_eq!(
        cell(ordered_summaries[0], index(&ordered_headers, "customer")),
        "C002"
    );
    assert_eq!(
        cell(
            ordered_summaries[0],
            index(&ordered_headers, "customer_name")
        ),
        "Alfa Cliente SAC"
    );

    let mut search_args = args(&fixture, Some("buscar"));
    search_args.push("20123456789".to_owned());
    let searched = run(&search_args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_success(&searched);
    let (search_headers, search_rows) = records(&searched);
    let search_kind = index(&search_headers, "record_type");
    let search_customer = index(&search_headers, "customer");
    assert!(
        search_rows
            .iter()
            .any(|row| cell(row, search_kind) == "customer_summary")
    );
    assert!(search_rows
        .iter()
        .all(|row| cell(row, search_customer) == "C001" || cell(row, search_kind) == "criteria"));

    let consistency_args = args(&fixture, Some("consistencia"));
    let consistency = run(&consistency_args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>());
    assert_success(&consistency);
    let (consistency_headers, consistency_rows) = records(&consistency);
    let consistency_kind = index(&consistency_headers, "record_type");
    let gaps = consistency_rows
        .iter()
        .filter(|row| cell(row, consistency_kind) == "consistency")
        .collect::<Vec<_>>();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        cell(gaps[0], index(&consistency_headers, "customer")),
        "C002"
    );
    assert_eq!(cell(gaps[0], index(&consistency_headers, "PJSR")), "S");
    assert!(
        !consistency_rows
            .iter()
            .any(|row| cell(row, consistency_kind) == "detail")
    );

    let review_path = fixture.directory.join("review.csv");
    fs::write(&review_path, &report.stdout).unwrap();
    let soles = run(&["ctpdb02", "soles", review_path.to_str().unwrap()]);
    assert_success(&soles);
    let (soles_headers, soles_rows) = records(&soles);
    let soles_kind = index(&soles_headers, "record_type");
    let soles_group = soles_rows
        .iter()
        .find(|row| {
            cell(row, soles_kind) == "customer_summary"
                && cell(row, index(&soles_headers, "customer")) == "C001"
                && cell(row, index(&soles_headers, "pdb_destination")) == "D1"
        })
        .unwrap();
    assert_eq!(
        cell(soles_group, index(&soles_headers, "currency_basis")),
        "MN"
    );
    assert_eq!(cell(soles_group, index(&soles_headers, "total")), "177.00");

    if Command::new("typst").arg("--version").output().is_ok() {
        let report_csv = fixture.directory.join("ctpdb02.csv");
        let template = fixture.directory.join("ctpdb02.typ");
        let pdf_path = fixture.directory.join("ctpdb02.pdf");
        fs::write(&report_csv, &report.stdout).unwrap();
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ctpdb02.typ"),
            &template,
        )
        .unwrap();
        let rendered = Command::new("typst")
            .args(["compile", "--root", ".", "--input"])
            .arg("data=ctpdb02.csv")
            .arg("ctpdb02.typ")
            .arg("ctpdb02.pdf")
            .current_dir(&fixture.directory)
            .output()
            .unwrap();
        assert_success(&rendered);
        assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));
        let extracted = Command::new("pdftotext")
            .arg("-layout")
            .arg(&pdf_path)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&extracted);
        let text = String::from_utf8_lossy(&extracted.stdout);
        assert!(text.contains("Zeta Cliente SAC"));
        assert!(text.contains("177.00"));
        assert!(text.contains("Reporte parcial"));

        let consistency_csv = fixture.directory.join("ctpdb02-consistency.csv");
        let consistency_pdf = fixture.directory.join("ctpdb02-consistency.pdf");
        fs::write(&consistency_csv, &consistency.stdout).unwrap();
        let rendered_consistency = Command::new("typst")
            .args(["compile", "--root", ".", "--input"])
            .arg("data=ctpdb02-consistency.csv")
            .arg("ctpdb02.typ")
            .arg("ctpdb02-consistency.pdf")
            .current_dir(&fixture.directory)
            .output()
            .unwrap();
        assert_success(&rendered_consistency);
        assert!(fs::read(&consistency_pdf).unwrap().starts_with(b"%PDF-"));
        let extracted_consistency = Command::new("pdftotext")
            .arg("-layout")
            .arg(&consistency_pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&extracted_consistency);
        let consistency_text = String::from_utf8_lossy(&extracted_consistency.stdout);
        assert!(consistency_text.contains("Reporte parcial de consistencia de anexos"));
        assert!(consistency_text.contains("Alfa Cliente SAC"));
    }

    for (path, contents) in &fixture.original_inputs {
        assert_eq!(fs::read(path).unwrap(), *contents);
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}
