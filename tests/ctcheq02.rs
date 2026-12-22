use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

const CHEQUES: &str = concat!(
    "_deleted,CH_CNUMCTA,CH_CNUMCHE,CH_CNOMCHE,CH_CSUBDIA,CH_CNUMCOM,CH_NIMPOCH,CH_CCODMON,CH_CESTADO,CH_CCONCEP,CH_DFECCHE\n",
    "false,011,0001,Ana,01,000001,10.00,MN,E,Estado E,20250101\n",
    "false,011,0002,Beto,01,000002,20.00,MN,A,Estado A,20250102\n",
    "false,011,0004,Antes,01,000004,99.99,MN,P,Fuera fecha inicial,20241231\n",
    "false,099,0005,Otro banco,01,000005,88.00,US,P,Fuera banco,20250115\n",
    "false,011,0003,Cora,01,000003,30.00,MN,P,Visible,20250131\n",
    "false,011,0006,Después,01,000006,77.77,MN,P,Fuera fecha final,20250201\n",
);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Current account,Bank One,001,MN,002,1,,10401\n",
    "099,Savings account,Bank Two,002,US,002,1,,10402\n",
);

const REPORT_HEADERS: [&str; 19] = [
    "record_type",
    "bank",
    "bank_description",
    "cheque_date",
    "cheque_number",
    "payee",
    "subjournal",
    "voucher",
    "bank_currency",
    "source_currency",
    "amount_us",
    "amount_mn",
    "state",
    "concept",
    "filter_date_start",
    "filter_date_end",
    "filter_bank_start",
    "filter_bank_end",
    "filter_include_concept",
];

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let directory = std::env::temp_dir().join(format!(
                "contable-ctcheq02-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&directory) {
                Ok(()) => {
                    fs::write(directory.join("PCH01.csv"), CHEQUES).unwrap();
                    fs::write(directory.join("bank-accounts.csv"), BANKS).unwrap();
                    return Self(directory);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", directory.display()),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(fixture: &Fixture) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctcheq02")
        .arg(fixture.path("PCH01.csv"))
        .arg(fixture.path("bank-accounts.csv"))
        .args(["2025-01-01", "2025-01-31", "011", "011", "S"])
        .output()
        .expect("run issued-cheque report")
}

fn records(output: &[u8]) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output);
    assert!(
        reader
            .headers()
            .expect("report header")
            .iter()
            .eq(REPORT_HEADERS.iter().copied()),
        "unexpected report header"
    );
    reader
        .records()
        .collect::<Result<_, _>>()
        .expect("read report CSV")
}

fn value(record: &csv::StringRecord, header: &str) -> String {
    record
        .get(
            REPORT_HEADERS
                .iter()
                .position(|name| *name == header)
                .expect("report field exists"),
        )
        .expect("report value exists")
        .to_owned()
}

#[test]
fn suppresses_concept_for_e_and_a_states_and_emits_totals() {
    let fixture = Fixture::new();
    let cheques_path = fixture.path("PCH01.csv");
    let banks_path = fixture.path("bank-accounts.csv");
    let original_cheques = fs::read(&cheques_path).expect("read source cheques");
    let original_banks = fs::read(&banks_path).expect("read source banks");
    let output = run(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output.stdout);
    let cheques = rows
        .iter()
        .filter(|row| value(row, "record_type") == "cheque")
        .map(|row| {
            (
                value(row, "cheque_number"),
                value(row, "state"),
                value(row, "concept"),
                value(row, "amount_mn"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        cheques,
        [
            (
                "0001".to_owned(),
                "E".to_owned(),
                String::new(),
                "10.00".to_owned()
            ),
            (
                "0002".to_owned(),
                "A".to_owned(),
                String::new(),
                "20.00".to_owned()
            ),
            (
                "0003".to_owned(),
                "P".to_owned(),
                "Visible".to_owned(),
                "30.00".to_owned(),
            ),
        ]
    );
    let bank_total = rows
        .iter()
        .find(|row| value(row, "record_type") == "bank_total")
        .expect("bank total row");
    assert_eq!(value(bank_total, "amount_mn"), "60.00");
    let grand_total = rows
        .iter()
        .find(|row| value(row, "record_type") == "grand_total")
        .expect("grand total row");
    assert_eq!(value(grand_total, "amount_mn"), "60.00");
    assert_eq!(
        fs::read(cheques_path).expect("read source cheques after report"),
        original_cheques
    );
    assert_eq!(
        fs::read(banks_path).expect("read source banks after report"),
        original_banks
    );
}

fn available(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn report_text(pdf: &std::path::Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .expect("run pdftotext");
    assert!(output.status.success());
    String::from_utf8(output.stdout).expect("decode rendered report")
}

#[test]
fn renders_selected_cheques_and_visible_partial_parity_notice() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping CTCHEQ02 Typst check: typst and pdftotext are required");
        return;
    }
    let fixture = Fixture::new();
    let output = run(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = fixture.path("ctcheq02.csv");
    let pdf = fixture.path("ctcheq02.pdf");
    fs::write(&csv, output.stdout).expect("write report CSV");
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcheq02.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .expect("run Typst");
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = report_text(&pdf).replace('\n', " ");
    for expected in [
        "CTCHEQ02",
        "2025-01-01",
        "2025-01-31",
        "Ana",
        "Beto",
        "Cora",
        "Visible",
        "60.00",
        "Paridad con CONCAR no verificada",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    for omitted in [
        "Estado E",
        "Estado A",
        "Fuera fecha inicial",
        "Fuera banco",
        "Fuera fecha final",
    ] {
        assert!(!text.contains(omitted), "unexpected {omitted:?}: {text}");
    }
    let first = text.find("0001").expect("first cheque number");
    let second = text.find("0002").expect("second cheque number");
    let third = text.find("0003").expect("third cheque number");
    assert!(first < second && second < third, "cheque order: {text}");
}
