use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Current account,Bank One,001,MN,002,1,,10401\n",
    "012,Savings account,Bank Two,002,MN,003,1,,10402\n",
);
const ACCOUNTS: &str =
    "code,name,type\n10401,Bank ledger,A\n10402,Second bank ledger,A\n201,Payable,P\n";
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,document_date,document_type,document_number,memo\n",
    "2025-01-05,01,000002,MN,10401,D,15.00,011,2025-01-03,CH,1002,Deposit\n",
    "2025-01-01,01,000001,US,10401,H,3.50,011,2025-01-04,CH,0001,Check\n",
    "2025-01-04,01,000003,MN,10401,H,2.00,011,2025-01-02,TR,1003,Fee\n",
    "2025-01-04,01,000004,MN,10401,D,0.00,011,2025-01-02,CH,0003,Zero\n",
    "2025-01-02,01,000005,MN,10402,D,90.00,011,2025-01-02,CH,0004,Other ledger\n",
    "2025-01-02,01,000006,MN,10401,D,80.00,012,2025-01-02,CH,0005,Other bank\n",
    "2024-12-31,01,000007,MN,10401,D,100.00,011,2024-12-31,CH,0006,Outside range\n",
);

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    banks: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctbanc02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let result = Fixture {
        journal: directory.join("journal.csv"),
        accounts: directory.join("accounts.csv"),
        banks: directory.join("bank-accounts.csv"),
        directory,
    };
    fs::write(&result.journal, JOURNAL).unwrap();
    fs::write(&result.accounts, ACCOUNTS).unwrap();
    fs::write(&result.banks, BANKS).unwrap();
    result
}

fn command(fixture: &Fixture, order: &str, show_zero: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbanc02"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.banks)
        .args(["2025-01-01", "2025-01-05", "011", "011", order, show_zero])
        .output()
        .unwrap()
}

fn records(output: &Output) -> Vec<csv::StringRecord> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn values(records: &[csv::StringRecord], kind: &str, field: &str) -> Vec<String> {
    let header = [
        "record_type",
        "bank",
        "bank_description",
        "ledger_account",
        "account_name",
        "voucher_date",
        "document_date",
        "document_type",
        "document_number",
        "subjournal",
        "voucher",
        "memo",
        "currency",
        "side",
        "income",
        "expense",
        "filter_date_start",
        "filter_date_end",
        "filter_bank_start",
        "filter_bank_end",
        "filter_order",
        "filter_show_zero",
    ];
    let kind_column = header
        .iter()
        .position(|value| *value == "record_type")
        .unwrap();
    let field_column = header.iter().position(|value| *value == field).unwrap();
    records
        .iter()
        .filter(|record| &record[kind_column] == kind)
        .map(|record| record[field_column].to_owned())
        .collect()
}

#[test]
fn report_filters_bank_annex_and_voucher_date_then_applies_legacy_sort_orders() {
    let fixture = fixture();

    let document_date = records(&command(&fixture, "document-date", "N"));
    assert_eq!(
        values(&document_date, "movement", "voucher"),
        ["000003", "000002", "000001"]
    );
    assert_eq!(
        values(&document_date, "bank_total", "currency"),
        ["MN", "US"]
    );
    assert_eq!(
        values(&document_date, "bank_total", "income"),
        ["15.00", "0.00"]
    );
    assert_eq!(
        values(&document_date, "bank_total", "expense"),
        ["2.00", "3.50"]
    );
    assert_eq!(
        values(&document_date, "grand_total", "currency"),
        ["MN", "US"]
    );

    let document_type = records(&command(&fixture, "document-type", "N"));
    assert_eq!(
        values(&document_type, "movement", "voucher"),
        ["000001", "000002", "000003"]
    );

    let voucher_date = records(&command(&fixture, "voucher-date", "N"));
    assert_eq!(
        values(&voucher_date, "movement", "voucher"),
        ["000001", "000003", "000002"]
    );
}

#[test]
fn report_can_show_zero_rows_and_rejects_invalid_ranges() {
    let fixture = fixture();
    let with_zero = records(&command(&fixture, "document-date", "S"));
    assert_eq!(values(&with_zero, "movement", "voucher").len(), 4);
    assert_eq!(
        values(&with_zero, "movement", "voucher"),
        ["000004", "000003", "000002", "000001"]
    );

    let reversed_date = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbanc02"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.banks)
        .args([
            "2025-01-06",
            "2025-01-01",
            "011",
            "011",
            "document-date",
            "N",
        ])
        .output()
        .unwrap();
    assert!(!reversed_date.status.success());
    assert!(
        String::from_utf8_lossy(&reversed_date.stderr).contains("date start must not be after")
    );

    let reversed_bank = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbanc02"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.banks)
        .args([
            "2025-01-01",
            "2025-01-05",
            "012",
            "011",
            "document-date",
            "N",
        ])
        .output()
        .unwrap();
    assert!(!reversed_bank.status.success());
    assert!(
        String::from_utf8_lossy(&reversed_bank.stderr).contains("bank start must not be after")
    );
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

#[test]
fn report_csv_renders_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let csv = fixture.directory.join("ctbanc02.csv");
    let pdf = fixture.directory.join("ctbanc02.pdf");
    let output = command(&fixture, "document-date", "N");
    assert!(output.status.success());
    fs::write(&csv, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctbanc02.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "CTBANC02",
        "Current account",
        "Bank ledger",
        "2025-01-01",
        "011 to 011",
        "15.00",
        "3.50",
    ] {
        assert!(
            text.contains(expected),
            "missing {expected:?} in PDF text: {text}"
        );
    }
}
