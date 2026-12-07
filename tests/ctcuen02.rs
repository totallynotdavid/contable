use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcuen02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(
        &accounts,
        concat!(
            "code,name\n",
            "10,Assets\n",
            "101,Current assets\n",
            "101001,Cash\n",
            "101002,Bank\n",
            "102001,Receivables\n",
            "200001,Liabilities\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,00,000001,MN,101001,D,100.00\n",
            "2025-01-03,92,000002,MN,101002,H,20.00\n",
            "2025-01-10,01,000003,MN,101001,D,15.00\n",
            "2025-01-20,01,000004,MN,101002,H,5.00\n",
            "2025-02-05,01,000005,MN,101001,H,10.00\n",
            "2025-03-05,01,000006,MN,102001,D,7.00\n",
            "2025-04-10,01,000007,MN,101001,D,12.00\n",
            "2025-05-10,01,000008,MN,101001,D,1000.00\n",
            "2025-02-15,01,000009,US,101001,D,30.00\n",
            "2024-12-25,01,000010,MN,101001,D,400.00\n",
            "2025-03-05,01,000011,MN,200001,D,500.00\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        journal,
        accounts,
    }
}

fn report(fixture: &Fixture, account: &str, month_start: &str, month_end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcuen02"])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args(["2025", "MN", account, month_start, month_end])
        .output()
        .unwrap()
}

fn rows(output: &Output) -> Vec<csv::StringRecord> {
    csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect()
}

fn index(output: &Output, name: &str) -> usize {
    csv::Reader::from_reader(output.stdout.as_slice())
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == name)
        .unwrap()
}

#[test]
fn aggregates_a_two_digit_account_prefix_and_carries_balances_into_the_range() {
    let fixture = fixture();
    let output = report(&fixture, "10", "02", "04");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = rows(&output);
    assert_eq!(rows.len(), 4);
    let record_type = index(&output, "record_type");
    let month = index(&output, "month");
    let account = index(&output, "account");
    let prior = index(&output, "prior_balance");
    let debit = index(&output, "debit");
    let credit = index(&output, "credit");
    let net = index(&output, "net");
    let current = index(&output, "current_balance");
    assert_eq!(&rows[0][record_type], "criteria");
    assert_eq!(&rows[0][account], "10");
    assert_eq!(&rows[1][month], "2025-02");
    assert_eq!(&rows[1][prior], "90.00");
    assert_eq!(&rows[1][debit], "0.00");
    assert_eq!(&rows[1][credit], "10.00");
    assert_eq!(&rows[1][net], "-10.00");
    assert_eq!(&rows[1][current], "80.00");
    assert_eq!(&rows[2][month], "2025-03");
    assert_eq!(&rows[2][prior], "80.00");
    assert_eq!(&rows[2][debit], "7.00");
    assert_eq!(&rows[2][current], "87.00");
    assert_eq!(&rows[3][month], "2025-04");
    assert_eq!(&rows[3][debit], "12.00");
    assert_eq!(&rows[3][current], "99.00");
}

#[test]
fn a_three_digit_account_selects_only_its_descendants() {
    let fixture = fixture();
    let output = report(&fixture, "101", "01", "03");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = rows(&output);
    assert_eq!(rows.len(), 4);
    let account = index(&output, "account");
    let name = index(&output, "account_name");
    let month = index(&output, "month");
    let debit = index(&output, "debit");
    let credit = index(&output, "credit");
    let current = index(&output, "current_balance");
    assert_eq!(&rows[0][account], "101");
    assert_eq!(&rows[0][name], "Current assets");
    assert_eq!(&rows[1][month], "2025-01");
    assert_eq!(&rows[1][debit], "15.00");
    assert_eq!(&rows[1][credit], "5.00");
    assert_eq!(&rows[1][current], "90.00");
    assert_eq!(&rows[2][month], "2025-02");
    assert_eq!(&rows[2][current], "80.00");
    assert_eq!(&rows[3][month], "2025-03");
    assert_eq!(&rows[3][debit], "0.00");
    assert_eq!(&rows[3][current], "80.00");
}

#[test]
fn rejects_accounts_that_are_not_two_or_three_digits() {
    let fixture = fixture();
    let output = report(&fixture, "1010", "01", "12");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("two or three digits"));
}

fn available(tool: &str, argument: &str) -> bool {
    Command::new(tool).arg(argument).output().is_ok()
}

fn render(csv_path: &Path, pdf_path: &Path) -> Output {
    let directory = csv_path.parent().unwrap();
    let template = directory.join("ctcuen02.typ");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctcuen02.typ"),
        &template,
    )
    .unwrap();
    Command::new("typst")
        .args(["compile", "--root", ".", "--input"])
        .arg(format!(
            "data={}",
            csv_path.file_name().unwrap().to_string_lossy()
        ))
        .arg(template.file_name().unwrap())
        .arg(pdf_path.file_name().unwrap())
        .current_dir(directory)
        .output()
        .unwrap()
}

#[test]
fn renders_the_cli_workpaper_as_pdf_when_typst_is_installed() {
    if !available("typst", "--version") {
        return;
    }
    let fixture = fixture();
    let output = report(&fixture, "10", "01", "03");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = fixture.directory.join("ctcuen02.csv");
    let pdf_path = fixture.directory.join("ctcuen02.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    let rendered = render(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));
}
