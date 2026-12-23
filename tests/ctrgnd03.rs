use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const INPUT_COLUMNS: [&str; 37] = [
    "generation_month",
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "document_type",
    "document_series",
    "document_number",
    "acquisition_value",
    "other_concepts",
    "total_amount",
    "credit_document_type",
    "credit_document_series",
    "credit_document_year",
    "credit_document_number",
    "igv_withholding",
    "currency",
    "exchange_rate",
    "provider_country",
    "provider_name",
    "provider_address",
    "provider_identity",
    "beneficiary_identity",
    "beneficiary_name",
    "beneficiary_country",
    "relationship_code",
    "gross_income",
    "deduction",
    "net_income",
    "withholding_rate",
    "withholding_tax",
    "tax_treaty_code",
    "exemption_code",
    "income_type",
    "service_modality",
    "income_tax_rule_indicator",
    "state",
];

struct Fixture {
    directory: PathBuf,
    input: PathBuf,
    output: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = loop {
            let candidate = std::env::temp_dir().join(format!(
                "contable-ctrgnd03-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&candidate) {
                Ok(()) => break candidate,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture directory: {error}"),
            }
        };
        let output = directory.join("output");
        fs::create_dir(&output).unwrap();
        let fixture = Self {
            input: directory.join("PLE82.csv"),
            directory,
            output,
        };
        fixture.write_input();
        fixture
    }

    fn write_input(&self) {
        let mut row = vec![String::new(); INPUT_COLUMNS.len()];
        for (field, value) in [
            ("generation_month", "2025-02"),
            ("period", "20250200"),
            ("cuo", "CUO-0001"),
            ("entry_number", "A000001"),
            ("document_date", "08/02/2025"),
            ("document_type", "91"),
            ("document_series", "F001"),
            ("document_number", "15"),
            ("acquisition_value", "100.00"),
            ("total_amount", "100.00"),
            ("currency", "PEN"),
            ("provider_country", "US01"),
            ("provider_name", "Foreign Provider"),
            ("provider_address", "1 Main Street"),
            ("provider_identity", "FOREIGN01"),
            ("relationship_code", "01"),
            ("tax_treaty_code", "01"),
            ("income_type", "01"),
            ("state", "0"),
        ] {
            let index = INPUT_COLUMNS
                .iter()
                .position(|name| *name == field)
                .unwrap();
            row[index] = value.to_owned();
        }
        let mut writer = csv::Writer::from_path(&self.input).unwrap();
        writer.write_record(INPUT_COLUMNS).unwrap();
        writer.write_record(row).unwrap();
        writer.flush().unwrap();
    }

    fn emit(&self, month: &str, output_dir: &std::path::Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctrgnd03", "emitir"])
            .arg(&self.input)
            .arg(month)
            .arg("20123456789")
            .arg(output_dir)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn emits_selected_ple_82_text_and_partial_review_through_ctrgnd03() {
    let fixture = Fixture::new();
    let source_before = fs::read(&fixture.input).unwrap();

    let emitted = fixture.emit("2025-02", &fixture.output);
    assert_success(&emitted);
    assert_eq!(fs::read(&fixture.input).unwrap(), source_before);

    let paths = String::from_utf8(emitted.stdout).unwrap();
    let mut paths = paths.lines();
    let text_path = PathBuf::from(paths.next().unwrap());
    let review_path = PathBuf::from(paths.next().unwrap());
    assert!(paths.next().is_none());

    let text = fs::read_to_string(text_path).unwrap();
    let row = text.trim_end_matches("|\r\n");
    let fields = row.split('|').collect::<Vec<_>>();
    assert_eq!(fields.len(), 36);
    assert_eq!(fields[0], "20250200");
    assert_eq!(fields[1], "CUO-0001");
    assert_eq!(fields[5], "F001");
    assert_eq!(fields[18], "Foreign Provider");

    let review = fs::read_to_string(review_path).unwrap();
    assert!(review.contains("legacy_parity"));
    assert!(review.contains("partial: CTGND and CTLIBC82 prefill"));
}

#[test]
fn rejects_invalid_generation_month_without_writing_output() {
    let fixture = Fixture::new();
    let output_dir = fixture.directory.join("invalid-output");
    fs::create_dir(&output_dir).unwrap();

    let rejected = fixture.emit("2025-13", &output_dir);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("valid YYYY-MM month"));
    assert_eq!(fs::read_dir(output_dir).unwrap().count(), 0);
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "status: {}\nstdout: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
