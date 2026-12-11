use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Current account,Bank One,001,MN,002,1,,10401\n",
    "012,Foreign account,Bank Two,002,US,003,1,,10402\n",
    "013,Unused account,Bank Three,003,MN,004,1,,10403\n",
);
const ACCOUNTS: &str = "code,name,type\n10401,Sol account,A\n10402,Dollar account,A\n10403,Empty account,A\n201,Payable,P\n";
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex\n",
    "2025-01-01,01,000001,MN,10401,D,40.00,011\n",
    "2025-01-03,01,000002,MN,10401,H,10.00,011\n",
    "2025-01-05,01,000003,MN,10401,D,20.00,011\n",
    "2025-01-05,01,000004,MN,10401,H,2.00,011\n",
    "2025-01-06,01,000005,MN,10401,D,999.00,011\n",
    "2025-01-03,01,000006,US,10402,D,100.00,012\n",
    "2025-01-04,01,000007,US,10402,H,25.00,012\n",
    "2025-01-05,01,000008,US,10402,H,10.00,012\n",
    "2025-01-05,01,000009,MN,10402,D,500.00,011\n",
    "2025-01-05,01,000010,MN,10401,D,500.00,012\n",
);

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    banks: PathBuf,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "contable-ctbanc01-{}-{}-{sequence}",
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

fn command(fixture: &Fixture, currency: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbanc01"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.banks)
        .args(["2025-01-05", currency])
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

fn value<'a>(record: &'a csv::StringRecord, name: &str) -> &'a str {
    const HEADERS: [&str; 16] = [
        "record_type",
        "bank",
        "bank_description",
        "ledger_account",
        "account_name",
        "currency",
        "balance_date",
        "previous_balance_us",
        "income_us",
        "expense_us",
        "current_balance_us",
        "previous_balance_mn",
        "income_mn",
        "expense_mn",
        "current_balance_mn",
        "filter_currency",
    ];
    &record[HEADERS.iter().position(|header| *header == name).unwrap()]
}

fn balance<'a>(records: &'a [csv::StringRecord], code: &str) -> &'a csv::StringRecord {
    records
        .iter()
        .find(|record| value(record, "record_type") == "balance" && value(record, "bank") == code)
        .unwrap()
}

#[test]
fn report_calculates_prior_balance_and_selected_day_movements_by_bank_currency() {
    let fixture = fixture();
    let rows = records(&command(&fixture, "XX"));

    let sol = balance(&rows, "011");
    assert_eq!(value(sol, "currency"), "MN");
    assert_eq!(value(sol, "previous_balance_mn"), "30.00");
    assert_eq!(value(sol, "income_mn"), "20.00");
    assert_eq!(value(sol, "expense_mn"), "2.00");
    assert_eq!(value(sol, "current_balance_mn"), "48.00");
    assert_eq!(value(sol, "current_balance_us"), "0.00");

    let dollars = balance(&rows, "012");
    assert_eq!(value(dollars, "currency"), "US");
    assert_eq!(value(dollars, "previous_balance_us"), "75.00");
    assert_eq!(value(dollars, "income_us"), "0.00");
    assert_eq!(value(dollars, "expense_us"), "10.00");
    assert_eq!(value(dollars, "current_balance_us"), "65.00");
    assert_eq!(value(dollars, "current_balance_mn"), "0.00");

    let empty = balance(&rows, "013");
    assert_eq!(value(empty, "previous_balance_mn"), "0.00");
    assert_eq!(value(empty, "current_balance_mn"), "0.00");
    assert_eq!(value(empty, "current_balance_us"), "0.00");
}

#[test]
fn report_uses_stored_dual_currency_amounts_and_falls_back_for_unconverted_rows() {
    let fixture = fixture();
    fs::write(
        &fixture.journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,mn_amount,us_amount\n",
            "2025-01-02,01,000001,MN,10401,D,40.00,011,,\n",
            "2025-01-03,01,000002,US,10401,H,6.00,011,90.00,6.00\n",
            "2025-01-05,01,000003,US,10401,D,1.00,011,15.00,1.00\n",
            "2025-01-06,01,000004,MN,10401,D,999.00,011,999.00,999.00\n",
        ),
    )
    .unwrap();
    let rows = records(&command(&fixture, "XX"));
    let sol = balance(&rows, "011");

    assert_eq!(value(sol, "previous_balance_mn"), "-50.00");
    assert_eq!(value(sol, "income_mn"), "15.00");
    assert_eq!(value(sol, "current_balance_mn"), "-35.00");
    assert_eq!(value(sol, "previous_balance_us"), "-6.00");
    assert_eq!(value(sol, "income_us"), "1.00");
    assert_eq!(value(sol, "current_balance_us"), "-5.00");
}

#[test]
fn rejects_a_journal_with_only_one_dual_currency_amount_column() {
    let fixture = fixture();
    fs::write(
        &fixture.journal,
        "date,currency,account,side,amount,annex,mn_amount\n2025-01-05,MN,10401,D,10.00,011,10.00\n",
    )
    .unwrap();
    let output = command(&fixture, "XX");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("journal must include both mn_amount and us_amount columns")
    );
}

#[test]
fn currency_selection_filters_bank_accounts_and_invalid_filters_fail() {
    let fixture = fixture();
    let sol_accounts = records(&command(&fixture, "MN"));
    assert_eq!(
        sol_accounts
            .iter()
            .filter(|row| value(row, "record_type") == "balance")
            .map(|row| value(row, "bank"))
            .collect::<Vec<_>>(),
        ["011", "013"]
    );
    let dollar_accounts = records(&command(&fixture, "US"));
    assert_eq!(
        dollar_accounts
            .iter()
            .filter(|row| value(row, "record_type") == "balance")
            .map(|row| value(row, "bank"))
            .collect::<Vec<_>>(),
        ["012"]
    );

    for (date, currency, message) in [
        ("2025-02-30", "XX", "valid YYYY-MM-DD"),
        ("2025-01-05", "PEN", "currency must be MN, US, or XX"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbanc01"])
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .arg(&fixture.banks)
            .args([date, currency])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
    }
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
fn bank_balances_render_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let csv = fixture.directory.join("ctbanc01.csv");
    let pdf = fixture.directory.join("ctbanc01.pdf");
    let output = command(&fixture, "XX");
    assert!(output.status.success());
    fs::write(&csv, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctbanc01.typ",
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
        "CTBANC01",
        "2025-01-05",
        "All currencies",
        "48.00",
        "65.00",
        "USD",
        "MN",
        "paridad de cálculo y presentación con CONCAR no está verificada",
    ] {
        assert!(
            text.contains(expected),
            "missing {expected:?} in PDF text: {text}"
        );
    }
}
