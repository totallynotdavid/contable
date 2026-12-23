use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

const CANDIDATE_HEADERS: [&str; 24] = [
    "subjournal",
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "reference_currency",
    "reference_balance",
    "other_currency",
    "current_balance",
    "rate_type",
    "closing_rate",
    "target_balance",
    "adjustment",
    "gain_account",
    "loss_account",
];

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctfasb03-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTFASB03 fixture: {error}"),
            }
        };
        Self(directory)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfasb03"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(message),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
}

fn candidate(
    account: &str,
    account_name: &str,
    annex: &str,
    document_number: &str,
    currency: &str,
    reference_balance: &str,
    current_balance: &str,
    target_balance: &str,
    adjustment: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); CANDIDATE_HEADERS.len()];
    row[0] = "56".to_owned();
    row[1] = account.to_owned();
    row[2] = account_name.to_owned();
    row[3] = "3".to_owned();
    row[4] = "C".to_owned();
    row[5] = annex.to_owned();
    row[7] = "FT".to_owned();
    row[8] = document_number.to_owned();
    row[9] = "2024-03-31".to_owned();
    row[14] = currency.to_owned();
    row[15] = reference_balance.to_owned();
    row[16] = if currency == "MN" {
        "US".to_owned()
    } else {
        "MN".to_owned()
    };
    row[17] = current_balance.to_owned();
    row[18] = "VC".to_owned();
    row[19] = "3.70".to_owned();
    row[20] = target_balance.to_owned();
    row[21] = adjustment.to_owned();
    row[22] = "779".to_owned();
    row[23] = "669".to_owned();
    row
}

fn candidate_csv(rows: Vec<Vec<String>>) -> Vec<u8> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(CANDIDATE_HEADERS).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.into_inner().unwrap()
}

fn emit(fixture: &Fixture, candidates: &Path, spacing: Option<&str>) -> Output {
    let mut args = vec![
        "preparar",
        candidates.to_str().unwrap(),
        "2024-03",
        "099",
        "201",
    ];
    if let Some(spacing) = spacing {
        args.push(spacing);
    }
    fixture.run(&args)
}

fn compile_pdf(data: &Path, pdf: &Path) -> String {
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctfasb03.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .expect("Typst is required by the CTFASB03 report test");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let extracted = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .expect("pdftotext is required by the CTFASB03 report test");
    assert!(
        extracted.status.success(),
        "{}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    String::from_utf8(extracted.stdout).unwrap()
}

#[test]
fn ctfasb03_filters_groups_and_renders_the_legacy_report_route() {
    let fixture = Fixture::new();
    let candidates = fixture.path("fasb52-candidates.csv");
    let source = candidate_csv(vec![
        candidate(
            "100", "Cash", "A001", "D-01", "MN", "100.00", "370.00", "102.00", "2.00",
        ),
        candidate(
            "101",
            "Receivable",
            "A001",
            "D-02",
            "MN",
            "50.00",
            "185.00",
            "51.00",
            "1.00",
        ),
        candidate(
            "101",
            "Receivable",
            "A001",
            "D-03",
            "US",
            "20.00",
            "74.00",
            "19.00",
            "-1.00",
        ),
        candidate(
            "200", "Payable", "A002", "D-04", "US", "10.00", "37.00", "9.00", "-1.00",
        ),
        candidate(
            "300",
            "Outside Range",
            "A003",
            "D-05",
            "MN",
            "99.00",
            "400.00",
            "100.00",
            "1.00",
        ),
    ]);
    fs::write(&candidates, &source).unwrap();

    let csv_path = fixture.path("fasb52-report.csv");
    let pdf_path = fixture.path("fasb52-report.pdf");
    let emitted = emit(&fixture, &candidates, None);
    assert_success(&emitted);
    fs::write(&csv_path, &emitted.stdout).unwrap();

    let mut reader = csv::Reader::from_reader(emitted.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(rows.len(), 9);
    assert_eq!(&rows[0][column("record_type")], "criteria");
    assert_eq!(&rows[0][column("month")], "2024-03");
    assert_eq!(&rows[0][column("account_start")], "099");
    assert_eq!(&rows[0][column("account_end")], "201");
    assert_eq!(&rows[0][column("spacing")], "1");
    assert_eq!(&rows[1][column("account")], "100");
    assert_eq!(&rows[1][column("us_balance")], "370.00");
    assert_eq!(&rows[1][column("mn_balance")], "100.00");
    assert_eq!(&rows[2][column("record_type")], "subtotal");
    assert_eq!(&rows[2][column("us_adjusted_balance")], "102.00");
    assert_eq!(&rows[3][column("account")], "101");
    assert_eq!(&rows[3][column("document_number")], "D-02");
    assert_eq!(&rows[4][column("document_number")], "D-03");
    assert_eq!(&rows[5][column("record_type")], "subtotal");
    assert_eq!(&rows[5][column("us_balance")], "205.00");
    assert_eq!(&rows[5][column("mn_balance")], "124.00");
    assert_eq!(&rows[5][column("mn_adjusted_balance")], "19.00");
    assert_eq!(&rows[6][column("account")], "200");
    assert_eq!(&rows[7][column("record_type")], "subtotal");
    assert_eq!(&rows[8][column("record_type")], "grand_total");
    assert_eq!(&rows[8][column("us_balance")], "585.00");
    assert_eq!(&rows[8][column("mn_balance")], "261.00");
    assert_eq!(&rows[8][column("us_adjusted_balance")], "153.00");
    assert_eq!(&rows[8][column("us_adjustment")], "3.00");
    assert_eq!(&rows[8][column("mn_adjusted_balance")], "28.00");
    assert_eq!(&rows[8][column("mn_adjustment")], "-2.00");
    assert!(!String::from_utf8_lossy(&emitted.stdout).contains("Outside Range"));

    let text = compile_pdf(&csv_path, &pdf_path);
    assert!(text.contains("TOTAL GENERAL"));
    assert!(text.contains("D-02"));
    assert!(text.contains("585.00"));
    assert!(text.contains("261.00"));
    assert!(
        text.contains("Aviso: la paridad de cálculo y presentación con CONCAR no está verificada.")
    );

    let second_spacing = emit(&fixture, &candidates, Some("2"));
    assert_success(&second_spacing);
    let second_csv = fixture.path("fasb52-report-spacing-2.csv");
    let second_pdf = fixture.path("fasb52-report-spacing-2.pdf");
    fs::write(&second_csv, &second_spacing.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(second_spacing.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let criteria = reader.records().next().unwrap().unwrap();
    assert_eq!(
        &criteria[headers
            .iter()
            .position(|header| header == "spacing")
            .unwrap()],
        "2"
    );
    let second_text = compile_pdf(&second_csv, &second_pdf);
    assert!(second_text.contains("TOTAL GENERAL"));
    assert!(
        second_text
            .contains("Aviso: la paridad de cálculo y presentación con CONCAR no está verificada.")
    );
    assert_eq!(fs::read(&candidates).unwrap(), source);
}

#[test]
fn ctfasb03_rejects_invalid_account_ranges_and_spacing_without_output() {
    let fixture = Fixture::new();
    let candidates = fixture.path("fasb52-candidates.csv");
    fs::write(
        &candidates,
        candidate_csv(vec![candidate(
            "100", "Cash", "A001", "D-01", "MN", "100.00", "370.00", "102.00", "2.00",
        )]),
    )
    .unwrap();

    let reversed = fixture.run(&[
        "preparar",
        candidates.to_str().unwrap(),
        "2024-03",
        "201",
        "099",
        "1",
    ]);
    assert_failure(
        &reversed,
        "account start must not be greater than account end",
    );

    let invalid_spacing = fixture.run(&[
        "preparar",
        candidates.to_str().unwrap(),
        "2024-03",
        "099",
        "201",
        "3",
    ]);
    assert_failure(&invalid_spacing, "spacing must be 1 or 2");
}
