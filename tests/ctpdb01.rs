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

const PDB_HEADERS: [&str; 30] = [
    "purchase_type",
    "voucher_type",
    "issue_date",
    "series",
    "document_number",
    "person_type",
    "identity_document_type",
    "identity_document_number",
    "legal_name",
    "paternal_surname",
    "maternal_surname",
    "given_name_1",
    "given_name_2",
    "currency_code",
    "destination_code",
    "destination_number",
    "taxable_base",
    "isc_amount",
    "igv_amount",
    "other_amount",
    "detraction_indicator",
    "detraction_rate_code",
    "detraction_certificate",
    "retention_indicator",
    "reference_voucher_type",
    "reference_series",
    "reference_document_number",
    "reference_date",
    "reference_taxable_base",
    "reference_igv_amount",
];

struct Fixture {
    directory: PathBuf,
    purchases: PathBuf,
    annexes: PathBuf,
    table_general: PathBuf,
    original_inputs: Vec<(PathBuf, Vec<u8>)>,
}

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctpdb01-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn fixture() -> Fixture {
    let directory = fixture_dir();
    let purchases = directory.join("purchases.csv");
    let annexes = directory.join("annexes.csv");
    let table_general = directory.join("CTG.csv");

    let mut purchase_writer = csv::Writer::from_path(&purchases).unwrap();
    purchase_writer.write_record(PURCHASE_HEADERS).unwrap();
    for row in [
        purchase(
            "2025-01",
            "P001",
            "20111111111",
            "Zeta SAC",
            "01",
            "F001-1",
            "MN",
            "D1",
            "N",
            "100.00",
            "0.00",
            "18.00",
            "118.00",
            "2.00",
        ),
        purchase(
            "2025-01",
            "P001",
            "20111111111",
            "Zeta SAC",
            "01",
            "F001-2",
            "MN",
            "D1",
            "N",
            "50.00",
            "0.00",
            "9.00",
            "59.00",
            "1.00",
        ),
        purchase(
            "2025-01",
            "P001",
            "20111111111",
            "Zeta SAC",
            "02",
            "RH-1",
            "MN",
            "D1",
            "N",
            "200.00",
            "0.00",
            "0.00",
            "200.00",
            "0.00",
        ),
        purchase(
            "2025-01",
            "P001",
            "20111111111",
            "Zeta SAC",
            "01",
            "F001-3",
            "US",
            "D2",
            "S",
            "50.00",
            "0.00",
            "9.00",
            "59.00",
            "0.00",
        ),
        purchase(
            "2025-01", "P002", "", "Alfa SAC", "01", "F002-1", "MN", "D3", "N", "10.00", "0.00",
            "1.80", "11.80", "0.00",
        ),
        purchase(
            "2025-02",
            "P001",
            "20111111111",
            "Zeta SAC",
            "01",
            "F001-4",
            "MN",
            "D1",
            "N",
            "999.00",
            "0.00",
            "179.82",
            "1178.82",
            "0.00",
        ),
    ] {
        purchase_writer.write_record(row).unwrap();
    }
    purchase_writer.flush().unwrap();

    let mut annex_writer = csv::Writer::from_path(&annexes).unwrap();
    annex_writer
        .write_record([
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
        ])
        .unwrap();
    annex_writer
        .write_record([
            "P",
            "P001",
            "Zeta SAC",
            "",
            "20111111111",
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
            "P", "P002", "Alfa SAC", "", "", "MN", "V", "J", "", "", "", "", "",
        ])
        .unwrap();
    annex_writer.flush().unwrap();

    let mut table_writer = csv::Writer::from_path(&table_general).unwrap();
    table_writer
        .write_record(["_deleted", "TCOD", "TCLAVE", "TDESCRI"])
        .unwrap();
    for (key, label, sunat) in [("01", "Factura", "01"), ("02", "Honorario", "02")] {
        table_writer
            .write_record(["false", "06", key, &format!("{label:<58}{sunat}")])
            .unwrap();
    }
    table_writer.flush().unwrap();

    let original_inputs = [&purchases, &annexes, &table_general]
        .into_iter()
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    Fixture {
        directory,
        purchases,
        annexes,
        table_general,
        original_inputs,
    }
}

#[allow(clippy::too_many_arguments)]
fn purchase(
    month: &str,
    provider: &str,
    ruc: &str,
    name: &str,
    document_type: &str,
    document_number: &str,
    currency: &str,
    destination: &str,
    external_purchase: &str,
    taxable: &str,
    unaffected: &str,
    igv: &str,
    total: &str,
    other_taxes: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); PURCHASE_HEADERS.len()];
    for (name, value) in [
        ("record_type", "purchase"),
        ("parity", "partial"),
        ("month", month),
        ("recalculation", "sin-recalculo"),
        ("source", "provision"),
        ("voucher_date", month),
        ("subjournal", "08"),
        ("voucher", "000001"),
        ("currency", currency),
        ("provider", provider),
        ("ruc", ruc),
        ("provider_name", name),
        ("document_type", document_type),
        ("document_number", document_number),
        ("document_date", month),
        ("due_date", month),
        ("taxable_base", taxable),
        ("unaffected_base", unaffected),
        ("igv_rate", "18"),
        ("igv_amount", igv),
        ("isc_amount", "0.00"),
        ("perception_amount", "0.00"),
        ("total_amount", total),
        ("deduction_amount", "0.00"),
        ("external_purchase", external_purchase),
        ("pdb_destination", destination),
        ("other_taxes_amount", other_taxes),
        ("icbper_amount", "0.00"),
        ("other_tax_amount", "0.00"),
    ] {
        let index = PURCHASE_HEADERS
            .iter()
            .position(|header| *header == name)
            .unwrap();
        row[index] = value.to_owned();
    }
    row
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

fn report_args(fixture: &Fixture, command: Option<&str>) -> Vec<String> {
    let mut args = vec!["ctpdb01".to_owned()];
    if let Some(command) = command {
        args.push(command.to_owned());
    }
    args.extend([
        fixture.purchases.display().to_string(),
        fixture.annexes.display().to_string(),
        fixture.table_general.display().to_string(),
        "2025-01".to_owned(),
        "20100017491".to_owned(),
    ]);
    args
}

fn cell(row: &csv::StringRecord, index: usize) -> &str {
    row.get(index).unwrap()
}

#[test]
fn public_ctpdb01_routes_filter_accumulate_sort_search_and_check_suppliers() {
    let fixture = fixture();
    let report = run(&report_args(&fixture, None)
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>());
    assert_success(&report);
    let (headers, rows) = records(&report);
    let kind = index(&headers, "record_type");
    let provider = index(&headers, "provider");
    let currency = index(&headers, "currency");
    let destination = index(&headers, "pdb_destination");
    let sunat_type = index(&headers, "sunat_document_type");
    let total = index(&headers, "total_amount");
    let other_taxes = index(&headers, "other_taxes_amount");
    let document_count = index(&headers, "document_count");

    assert_eq!(cell(&rows[0], kind), "criteria");
    assert_eq!(cell(&rows[0], 1), "partial");
    assert_eq!(
        rows.iter()
            .filter(|row| cell(row, kind) == "supplier_summary")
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
            .filter(|row| cell(row, kind) == "excluded_detail")
            .count(),
        1
    );
    assert!(
        !rows
            .iter()
            .any(|row| cell(row, kind) == "unclassified_detail")
    );
    assert!(
        !rows
            .iter()
            .any(|row| cell(row, index(&headers, "document_number")) == "F001-4")
    );

    let mn_summary = rows
        .iter()
        .find(|row| {
            cell(row, kind) == "supplier_summary"
                && cell(row, provider) == "P001"
                && cell(row, currency) == "MN"
        })
        .unwrap_or_else(|| panic!("missing MN supplier summary: {rows:?}"));
    assert_eq!(cell(mn_summary, destination), "D1");
    assert_eq!(cell(mn_summary, currency), "MN");
    assert_eq!(cell(mn_summary, total), "177.00");
    assert_eq!(cell(mn_summary, other_taxes), "3.00");
    assert_eq!(cell(mn_summary, document_count), "2");

    let usd_summary = rows
        .iter()
        .find(|row| {
            cell(row, kind) == "supplier_summary"
                && cell(row, provider) == "P001"
                && cell(row, currency) == "US"
        })
        .unwrap();
    assert_eq!(cell(usd_summary, destination), "D2");
    assert_eq!(cell(usd_summary, total), "59.00");
    assert_eq!(cell(usd_summary, index(&headers, "external_purchase")), "S");

    let honorario = rows
        .iter()
        .find(|row| cell(row, kind) == "excluded_detail")
        .unwrap();
    assert_eq!(cell(honorario, sunat_type), "02");

    let ordered_args = report_args(&fixture, Some("ordenar"));
    let ordered = run(&ordered_args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_success(&ordered);
    let (ordered_headers, ordered_rows) = records(&ordered);
    let ordered_kind = index(&ordered_headers, "record_type");
    let ordered_provider = index(&ordered_headers, "provider");
    let ordered_summaries = ordered_rows
        .iter()
        .filter(|row| cell(row, ordered_kind) == "supplier_summary")
        .collect::<Vec<_>>();
    assert_eq!(cell(ordered_summaries[0], ordered_provider), "P002");
    assert_eq!(
        cell(
            ordered_summaries[0],
            index(&ordered_headers, "provider_name")
        ),
        "Alfa SAC"
    );

    let mut search_args = report_args(&fixture, Some("buscar"));
    search_args.push("20111111111".to_owned());
    let searched = run(&search_args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_success(&searched);
    let (search_headers, search_rows) = records(&searched);
    let search_kind = index(&search_headers, "record_type");
    let search_provider = index(&search_headers, "provider");
    assert!(
        search_rows
            .iter()
            .any(|row| cell(row, search_kind) == "supplier_summary")
    );
    assert!(search_rows.iter().all(|row| {
        cell(row, search_provider) == "P001" || cell(row, search_kind) == "criteria"
    }));

    let consistency_args = report_args(&fixture, Some("consistencia"));
    let consistency = run(&consistency_args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>());
    assert_success(&consistency);
    let (consistency_headers, consistency_rows) = records(&consistency);
    let consistency_kind = index(&consistency_headers, "record_type");
    let consistency_provider = index(&consistency_headers, "provider");
    let gaps = consistency_rows
        .iter()
        .filter(|row| cell(row, consistency_kind) == "consistency")
        .collect::<Vec<_>>();
    assert_eq!(gaps.len(), 1);
    assert_eq!(cell(gaps[0], consistency_provider), "P002");
    assert_eq!(cell(gaps[0], index(&consistency_headers, "PJSR")), "S");
    assert!(
        !consistency_rows
            .iter()
            .any(|row| cell(row, consistency_kind) == "detail")
    );

    for (path, contents) in &fixture.original_inputs {
        assert_eq!(fs::read(path).unwrap(), *contents);
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn public_ctpdb01_export_route_writes_the_documented_partial_interchange_file() {
    let directory = fixture_dir();
    let output_dir = directory.join("output");
    fs::create_dir(&output_dir).unwrap();
    let input = directory.join("pdb-import.csv");

    let template = run(&["ctpdb01", "plantilla-pdb"]);
    assert_success(&template);
    let mut template_reader = csv::Reader::from_reader(template.stdout.as_slice());
    assert_eq!(
        template_reader
            .headers()
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        PDB_HEADERS
    );

    let values = (0..PDB_HEADERS.len())
        .map(|index| format!("valor{index}"))
        .collect::<Vec<_>>();
    let mut writer = csv::Writer::from_path(&input).unwrap();
    writer.write_record(PDB_HEADERS).unwrap();
    writer.write_record(&values).unwrap();
    writer.flush().unwrap();

    let exported = run(&[
        "ctpdb01",
        "exportar-pdb",
        input.to_str().unwrap(),
        "2025-01",
        "20100017491",
        output_dir.to_str().unwrap(),
    ]);
    assert_success(&exported);
    let output_path = output_dir.join("C20100017491202501.txt");
    let expected = format!("{}|\r\n", values.join("|"));
    assert_eq!(fs::read(&output_path).unwrap(), expected.as_bytes());
    assert!(String::from_utf8_lossy(&exported.stdout).contains(output_path.to_str().unwrap()));

    let input_before = fs::read(&input).unwrap();
    let duplicate = run(&[
        "ctpdb01",
        "exportar-pdb",
        input.to_str().unwrap(),
        "2025-01",
        "20100017491",
        output_dir.to_str().unwrap(),
    ]);
    assert!(!duplicate.status.success());
    assert_eq!(fs::read(&output_path).unwrap(), expected.as_bytes());
    assert_eq!(fs::read(&input).unwrap(), input_before);

    fs::remove_dir_all(directory).unwrap();
}
