use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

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
    "true,011,20250104,0004,50.00,MN,Eliminado,P\n",
);

struct Fixture {
    directory: PathBuf,
    cheques: PathBuf,
    banks: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcheq10-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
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
    fs::remove_dir_all(fixture.directory).unwrap();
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
    let criteria = rows.iter().find(|row| &row[kind] == "criteria").unwrap();
    assert_eq!(&criteria[currency], "XX");
    assert_eq!(rows.iter().filter(|row| &row[kind] == "cheque").count(), 0);
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_bank_accounts_missing_from_the_catalog() {
    let fixture = fixture();
    let output = run(&fixture, "099");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bank account 099 does not exist"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn renders_the_inquiry_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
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
    fs::remove_dir_all(fixture.directory).unwrap();
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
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
