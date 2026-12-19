use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

const PURCHASE_HEADERS: [&str; 33] = [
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
];

const LEGACY_METADATA_HEADERS: [&str; 12] = [
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "currency",
    "entry_number",
    "base_field",
    "state",
    "exchange_rate",
    "payment_method_indicator",
];

struct Fixture {
    directory: PathBuf,
    purchase_register: PathBuf,
    additions: PathBuf,
    voucher_map: PathBuf,
    metadata: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new(document_type: &str, document_number: &str) -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctcpl533-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTCPL533 fixture directory: {error}"),
            }
        };
        let fixture = Self {
            purchase_register: directory.join("purchases.csv"),
            additions: directory.join("additions.csv"),
            voucher_map: directory.join("voucher-map.csv"),
            metadata: directory.join("metadata.csv"),
            output: directory.join("ple"),
            directory,
        };
        fixture.write_purchase(document_type, document_number);
        fixture.write_empty_additions();
        fs::write(
            &fixture.voucher_map,
            concat!(
                "subjournal,voucher,cuo,entry_number,sales_reference,purchase_reference,consignment_reference\n",
                "03,000145,202502-PE1,M001,,,\n",
            ),
        )
        .unwrap();
        fs::create_dir(&fixture.output).unwrap();
        fixture
    }

    fn write_purchase(&self, document_type: &str, document_number: &str) {
        let mut row = vec![String::new(); PURCHASE_HEADERS.len()];
        for (field, value) in [
            ("record_type", "purchase"),
            ("parity", "partial"),
            ("month", "2025-02"),
            ("recalculation", "sin-recalculo"),
            ("source", "native"),
            ("voucher_date", "2025-02-20"),
            ("subjournal", "03"),
            ("voucher", "000145"),
            ("purchase_column", "01"),
            ("currency", "MN"),
            ("provider", "P0001"),
            ("ruc", "20123456789"),
            ("provider_name", "Proveedor Demo"),
            ("document_type", document_type),
            ("document_number", document_number),
            ("document_date", "2025-02-15"),
            ("taxable_base", "100.00"),
            ("igv_rate", "18"),
            ("igv_amount", "18.00"),
            ("isc_amount", "0.00"),
            ("perception_amount", "0.00"),
            ("total_amount", "118.00"),
            ("other_taxes_amount", "0.00"),
        ] {
            let index = PURCHASE_HEADERS
                .iter()
                .position(|header| *header == field)
                .unwrap();
            row[index] = value.to_owned();
        }
        let mut writer = csv::Writer::from_path(&self.purchase_register).unwrap();
        writer.write_record(PURCHASE_HEADERS).unwrap();
        writer.write_record(row).unwrap();
        writer.flush().unwrap();
    }

    fn write_empty_additions(&self) {
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl530", "crear"])
            .output()
            .unwrap();
        assert_success(&result);
        fs::write(&self.additions, result.stdout).unwrap();
    }

    fn write_legacy_empty_additions(&self) {
        let mut reader = csv::Reader::from_path(&self.additions).unwrap();
        let headers = reader.headers().unwrap().clone();
        drop(reader);
        let mut writer = csv::Writer::from_path(&self.additions).unwrap();
        writer
            .write_record(headers.iter().take(headers.len() - 1))
            .unwrap();
        writer.flush().unwrap();
    }

    fn add_purchase_note(&self) {
        let mut reader = csv::Reader::from_path(&self.additions).unwrap();
        let headers = reader.headers().unwrap().clone();
        let mut row = vec![String::new(); headers.len()];
        for (field, value) in [
            ("declaration_period", "2025-02"),
            ("original_subjournal", "03"),
            ("original_voucher", "000145"),
            ("sequence_type", "M"),
            ("sequence", "001"),
            ("document_type", "07"),
            ("series", "F002"),
            ("document_number", "987"),
            ("document_date", "2025-01-15"),
            ("identity_type", "6"),
            ("identity_number", "20123456789"),
            ("supplier_name", "Proveedor Demo"),
            ("purchase_column", "1"),
            ("currency", "MN"),
            ("taxable_base_1", "100.00"),
            ("igv_1", "18.00"),
            ("reference_date", "2025-01-10"),
            ("reference_type", "50"),
            ("reference_series", "118"),
            ("reference_number", "123456"),
            ("reference_customs_office", "118"),
        ] {
            let index = headers.iter().position(|header| header == field).unwrap();
            row[index] = value.to_owned();
        }
        let entry = self.directory.join("addition-entry.csv");
        let mut writer = csv::Writer::from_path(&entry).unwrap();
        writer.write_record(&headers).unwrap();
        writer.write_record(row).unwrap();
        writer.flush().unwrap();

        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl530", "agregar"])
            .arg(&self.additions)
            .arg(entry)
            .output()
            .unwrap();
        assert_success(&result);
        fs::write(&self.additions, result.stdout).unwrap();
    }

    fn write_metadata(&self, headers: &[&str], values: &[String]) {
        let mut writer = csv::Writer::from_path(&self.metadata).unwrap();
        writer.write_record(headers).unwrap();
        writer.write_record(values).unwrap();
        writer.flush().unwrap();
    }

    fn emit(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl533"])
            .arg(&self.purchase_register)
            .arg(&self.additions)
            .arg(&self.voucher_map)
            .arg(&self.metadata)
            .args(["2025-02", "MN", "20123456789"])
            .arg(&self.output)
            .output()
            .unwrap()
    }

    fn ple_text(&self, result: &Output) -> String {
        let stdout = String::from_utf8_lossy(&result.stdout);
        let path = stdout.lines().next().expect("CTCPL533 prints the PLE path");
        fs::read_to_string(path).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn metadata_values(document_type: &str, document_number: &str) -> Vec<String> {
    [
        "2025-02-20",
        "03",
        "000145",
        "P0001",
        document_type,
        document_number,
        "MN",
        "M001",
        "14",
        "1",
        "",
        "",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

#[test]
fn emits_dua_with_explicit_issue_year_from_metadata() {
    let fixture = Fixture::new("50", "118-123456");
    let legacy_values = metadata_values("50", "118-123456");
    fixture.write_metadata(&LEGACY_METADATA_HEADERS, &legacy_values);
    let missing_year = fixture.emit();
    assert!(!missing_year.status.success());
    assert!(String::from_utf8_lossy(&missing_year.stderr).contains("four-digit issue year"));

    let mut headers = LEGACY_METADATA_HEADERS.to_vec();
    headers.push("dua_year");
    let mut values = legacy_values.to_vec();
    values.push("2024".to_owned());
    fixture.write_metadata(&headers, &values);
    let result = fixture.emit();
    assert_success(&result);

    let line = fixture.ple_text(&result);
    let fields = line
        .trim_end_matches("|\r\n")
        .split('|')
        .collect::<Vec<_>>();
    assert_eq!(fields.len(), 42);
    assert_eq!(fields[5], "50");
    assert_eq!(fields[6], "118");
    assert_eq!(fields[7], "2024");
    assert_eq!(fields[8], "123456");
}

#[test]
fn accepts_legacy_metadata_for_regular_purchase_documents() {
    let fixture = Fixture::new("01", "F001-987");
    fixture.write_legacy_empty_additions();
    let values = metadata_values("01", "F001-987");
    fixture.write_metadata(&LEGACY_METADATA_HEADERS, &values);
    let result = fixture.emit();
    assert_success(&result);
    let fields = fixture
        .ple_text(&result)
        .trim_end_matches("|\r\n")
        .split('|')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(fields[5], "01");
    assert_eq!(fields[6], "F001");
    assert_eq!(fields[8], "987");
}

#[test]
fn emits_purchase_note_reference_fields_from_metadata() {
    let fixture = Fixture::new("07", "F001-987");
    let mut headers = LEGACY_METADATA_HEADERS.to_vec();
    headers.extend([
        "dua_year",
        "reference_date",
        "reference_type",
        "reference_series",
        "reference_customs_office",
        "reference_number",
    ]);
    let mut values = metadata_values("07", "F001-987");
    values.extend(
        ["", "2025-01-15", "50", "118", "118", "321"]
            .into_iter()
            .map(str::to_owned),
    );
    fixture.write_metadata(&headers, &values);
    let result = fixture.emit();
    assert_success(&result);

    let fields = fixture
        .ple_text(&result)
        .trim_end_matches("|\r\n")
        .split('|')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(fields[5], "07");
    assert_eq!(fields[26], "15/01/2025");
    assert_eq!(fields[27], "50");
    assert_eq!(fields[28], "118");
    assert_eq!(fields[29], "118");
    assert_eq!(fields[30], "321");
}

#[test]
fn emits_customs_office_for_purchase_addition_note_reference() {
    let fixture = Fixture::new("01", "F001-987");
    fixture.add_purchase_note();
    let values = metadata_values("01", "F001-987");
    fixture.write_metadata(&LEGACY_METADATA_HEADERS, &values);
    let result = fixture.emit();
    assert_success(&result);

    let ple_text = fixture.ple_text(&result);
    let note = ple_text
        .lines()
        .map(|line| line.split('|').collect::<Vec<_>>())
        .find(|fields| fields[5] == "07")
        .expect("the purchase note appears in PLE output");
    assert_eq!(note[26], "10/01/2025");
    assert_eq!(note[27], "50");
    assert_eq!(note[28], "118");
    assert_eq!(note[29], "118");
    assert_eq!(note[30], "123456");
}
