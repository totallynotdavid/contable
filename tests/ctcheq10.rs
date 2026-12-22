use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Current account,Bank One,001,XX,002,1,,10401\n",
    "012,US account,Bank Two,002,US,003,1,,10402\n",
    "013,Any-currency account,Bank Three,003,XX,004,1,,10403\n",
);

const CHEQUES: &str = concat!(
    "_deleted,CH_CNUMCTA,CH_DFECCHE,CH_CNUMCHE,CH_NIMPOCH,CH_CCODMON,CH_CNOMCHE,CH_CESTADO\n",
    "false,011,20250102,0002,125.00,MN,Proveedor Uno,E\n",
    "false,012,20250103,9999,999.00,US,Otra cuenta,P\n",
    "false,011,,0003,25.50,MN,Proveedor Dos,A\n",
    "false,013,20250104,0010,75.00,MN,Proveedor Tres,P\n",
    "true,011,20250104,0004,50.00,MN,Eliminado,P\n",
);

struct Fixture {
    directory: PathBuf,
    cheques: PathBuf,
    banks: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fixture() -> Fixture {
    let directory = loop {
        let candidate = std::env::temp_dir().join(format!(
            "contable-ctcheq10-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCHEQ10 fixture {}: {error}", candidate.display()),
        }
    };
    let fixture = Fixture {
        cheques: directory.join("PCH01.csv"),
        banks: directory.join("bank-accounts.csv"),
        directory,
    };
    fs::write(&fixture.cheques, CHEQUES).unwrap();
    fs::write(&fixture.banks, BANKS).unwrap();
    fixture
}

fn run(fixture: &Fixture, account: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcheq10"])
        .arg(&fixture.cheques)
        .arg(&fixture.banks)
        .arg(account)
        .output()
        .unwrap()
}

#[test]
fn lists_all_non_deleted_cheques_for_one_bank_account_in_source_order() {
    let fixture = fixture();
    let output = run(&fixture, "011");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    assert_eq!(
        headers.iter().collect::<Vec<_>>(),
        vec![
            "record_type",
            "parity",
            "account",
            "account_description",
            "account_currency",
            "ledger_account",
            "cheque_date",
            "cheque_number",
            "amount",
            "payee_name",
            "state",
        ]
    );
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = field("record_type");
    let parity = field("parity");
    let number = field("cheque_number");
    let date = field("cheque_date");
    let amount = field("amount");
    let state = field("state");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "cheque").collect();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][number], "0002");
    assert_eq!(&details[0][date], "2025-01-02");
    assert_eq!(&details[0][amount], "125.00");
    assert_eq!(&details[0][state], "E");
    assert_eq!(&details[1][number], "0003");
    assert_eq!(&details[1][date], "");
    assert_eq!(&details[1][amount], "25.50");
    assert_eq!(&details[1][state], "A");
    assert!(rows.iter().all(|row| &row[parity] == "partial"));
    assert_eq!(fs::read_to_string(&fixture.cheques).unwrap(), CHEQUES);
    assert_eq!(fs::read_to_string(&fixture.banks).unwrap(), BANKS);
}

#[test]
fn accepts_catalog_account_currency_without_converting_cheques() {
    let fixture = fixture();
    let output = run(&fixture, "013");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let kind = headers
        .iter()
        .position(|header| header == "record_type")
        .unwrap();
    let currency = headers
        .iter()
        .position(|header| header == "account_currency")
        .unwrap();
    let amount = headers
        .iter()
        .position(|header| header == "amount")
        .unwrap();
    let criteria = rows.iter().find(|row| &row[kind] == "criteria").unwrap();
    assert_eq!(&criteria[currency], "XX");
    let cheques: Vec<_> = rows.iter().filter(|row| &row[kind] == "cheque").collect();
    assert_eq!(cheques.len(), 1);
    assert_eq!(&cheques[0][amount], "75.00");
}

#[test]
fn rejects_bank_accounts_missing_from_the_catalog() {
    let fixture = fixture();
    let output = run(&fixture, "099");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bank account 099 does not exist"));
}

#[test]
fn renders_the_inquiry_with_typst() {
    let fixture = fixture();
    let csv = fixture.directory.join("ctcheq10.csv");
    let pdf = fixture.directory.join("ctcheq10.pdf");
    let output = run(&fixture, "011");
    assert!(output.status.success());
    fs::write(&csv, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcheq10.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "CTCHEQ10",
        "Current account",
        "XX",
        "Proveedor Uno",
        "125.00",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    let first_cheque = text.find("0002").expect("first cheque number is rendered");
    let second_cheque = text.find("0003").expect("second cheque number is rendered");
    assert!(
        first_cheque < second_cheque,
        "cheques render in the native source order"
    );
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}
