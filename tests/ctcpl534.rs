use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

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

const METADATA_HEADERS: [&str; 19] = [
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
    "dua_year",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_customs_office",
    "reference_number",
    "goods_service_type",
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
    fn new(document_type: &str) -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctcpl534-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTCPL534 fixture directory: {error}"),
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
        let document_number = match document_type {
            "87" => "NC01-1",
            "50" | "52" => "118-123456",
            _ => "F001-1",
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
        let reference = if document_type == "87" {
            ["2025-02-10", "01", "F001", "", "9"]
        } else {
            ["", "", "", "", ""]
        };
        let mut metadata = csv::Writer::from_path(&fixture.metadata).unwrap();
        metadata.write_record(METADATA_HEADERS).unwrap();
        metadata
            .write_record([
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
                "",
                reference[0],
                reference[1],
                reference[2],
                reference[3],
                reference[4],
                "1",
            ])
            .unwrap();
        metadata.flush().unwrap();
        fs::create_dir(&fixture.output).unwrap();
        fixture
    }

    fn write_purchase(&self, document_type: &str, document_number: &str) {
        let mut row = vec![String::new(); PURCHASE_HEADERS.len()];
        let (base, igv, total, other_taxes, icbper, other_tax) = if document_type == "87" {
            ("-100.00", "-18.00", "-121.00", "-3.00", "-1.00", "-2.00")
        } else {
            ("100.00", "18.00", "121.00", "3.00", "1.00", "2.00")
        };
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
            ("taxable_base", base),
            ("igv_rate", "18"),
            ("igv_amount", igv),
            ("isc_amount", "0.00"),
            ("perception_amount", "0.00"),
            ("total_amount", total),
            ("other_taxes_amount", other_taxes),
            ("icbper_amount", icbper),
            ("other_tax_amount", other_tax),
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

    fn emit(&self, format: &str, regime: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctcpl534"])
            .arg(&self.purchase_register)
            .arg(&self.additions)
            .arg(&self.voucher_map)
            .arg(&self.metadata)
            .args(["2025-02", "MN", format, regime, "20123456789"])
            .arg(&self.output)
            .output()
            .unwrap()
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

#[test]
fn emits_ple_83_with_separate_icbper_and_other_tax_fields() {
    let fixture = Fixture::new("01");
    let result = fixture.emit("8.3", "GENERAL");
    assert_success(&result);

    let path = String::from_utf8_lossy(&result.stdout)
        .lines()
        .next()
        .expect("CTCPL534 prints the PLE path")
        .to_owned();
    let text = fs::read_to_string(path).unwrap();
    let record = text.trim_end().strip_suffix('|').unwrap();
    let fields = record.split('|').collect::<Vec<_>>();
    assert_eq!(fields.len(), 32);
    assert_eq!(fields[14], "1.00");
    assert_eq!(fields[15], "2.00");
    assert_eq!(fields[16], "121.00");
}

#[test]
fn emits_supported_ple_83_credit_note_with_reference_fields() {
    let fixture = Fixture::new("87");
    let result = fixture.emit("8.3", "GENERAL");
    assert_success(&result);

    let path = String::from_utf8_lossy(&result.stdout)
        .lines()
        .next()
        .expect("CTCPL534 prints the PLE path")
        .to_owned();
    let text = fs::read_to_string(path).unwrap();
    let record = text.trim_end().strip_suffix('|').unwrap();
    let fields = record.split('|').collect::<Vec<_>>();
    assert_eq!(fields.len(), 32);
    assert_eq!(fields[5], "87");
    assert_eq!(fields[14], "-1.00");
    assert_eq!(fields[15], "-2.00");
    assert_eq!(fields[16], "-121.00");
    assert_eq!(fields[19], "10/02/2025");
    assert_eq!(fields[20], "01");
    assert_eq!(fields[21], "F001");
    assert_eq!(fields[22], "9");
}

#[test]
fn emits_ple_83_dua_and_dsi_with_customs_office_and_number() {
    for document_type in ["50", "52"] {
        let fixture = Fixture::new(document_type);
        let result = fixture.emit("8.3", "GENERAL");
        assert_success(&result);

        let path = String::from_utf8_lossy(&result.stdout)
            .lines()
            .next()
            .expect("CTCPL534 prints the PLE path")
            .to_owned();
        let text = fs::read_to_string(path).unwrap();
        let record = text.trim_end().strip_suffix('|').unwrap();
        let fields = record.split('|').collect::<Vec<_>>();
        assert_eq!(fields.len(), 32);
        assert_eq!(fields[5], document_type);
        assert_eq!(fields[6], "118");
        assert_eq!(fields[7], "123456");
    }
}
