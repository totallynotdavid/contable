use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctdocu18-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,description\n",
            "2024-12-31,00,000001,Opening principal\n",
            "2025-01-01,00,000002,Level two principal\n",
            "2025-01-02,00,000003,Level three principal\n",
            "2025-01-03,00,000004,Second level two principal\n",
            "2025-02-01,00,000005,Outside date principal\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,requires_cost_center\n",
            "100,Level two one,A,2,false\n",
            "101,Level three,A,3,false\n",
            "102,Level one,A,1,false\n",
            "103,Level two two,A,2,false\n",
            "400,Control,P,,false\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,sequence,currency,account,side,amount,document_type,document_number,document_date,due_date,memo\n",
            "2024-12-31,00,000001,001,MN,100,D,100.00,FA,000001,2024-12-31,2025-01-31,Opening movement\n",
            "2024-12-31,00,000001,002,MN,400,H,100.00,,,,,Opening counter\n",
            "2025-01-01,00,000002,001,MN,100,H,25.00,FA,000002,2025-01-01,2025-02-01,Level two movement\n",
            "2025-01-01,00,000002,002,MN,400,D,25.00,,,,,Level two counter\n",
            "2025-01-02,00,000003,001,US,101,D,50.00,FA,000003,2025-01-02,2025-02-02,Level three movement\n",
            "2025-01-02,00,000003,002,US,400,H,50.00,,,,,Level three counter\n",
            "2025-01-03,00,000004,001,MN,103,D,10.00,FA,000004,2025-01-03,2025-02-03,Second level two movement\n",
            "2025-01-03,00,000004,002,MN,400,H,10.00,,,,,Second level two counter\n",
            "2025-01-03,00,000004,003,MN,102,D,5.00,FA,000004,2025-01-03,2025-02-03,Level one movement\n",
            "2025-01-03,00,000004,004,MN,400,H,5.00,,,,,Level one counter\n",
            "2025-02-01,00,000005,001,MN,100,D,10.00,FA,000005,2025-02-01,2025-03-03,Outside date movement\n",
            "2025-02-01,00,000005,002,MN,400,H,10.00,,,,,Outside date counter\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        states,
        journal,
        accounts,
    }
}

fn report(
    fixture: &Fixture,
    states: &str,
    level: &str,
    date_start: &str,
    date_end: &str,
    glosa: &str,
    form: &str,
    page_by_account: &str,
    print_datetime: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu18", states])
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg("-")
        .args([
            level,
            "100",
            "103",
            date_start,
            date_end,
            glosa,
            form,
            page_by_account,
            print_datetime,
        ])
        .output()
        .unwrap()
}

fn records(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    reader.records().map(Result::unwrap).collect()
}

fn index(output: &Output, name: &str) -> usize {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    reader
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == name)
        .unwrap()
}

#[test]
fn filters_balance_level_and_voucher_date_and_reports_currency_balances() {
    let fixture = fixture();
    let output = report(
        &fixture,
        fixture.states.to_str().unwrap(),
        "2",
        "2025-01-01",
        "2025-01-31",
        "principal",
        "chico",
        "N",
        "N",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let account = index(&output, "account");
    let glosa = index(&output, "glosa");
    let mn_credit = index(&output, "mn_credit");
    let mn_balance = index(&output, "mn_balance");
    let us_debit = index(&output, "us_debit");
    let detail_rows: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(detail_rows.len(), 2);
    assert_eq!(&detail_rows[0][account], "100");
    assert_eq!(&detail_rows[0][glosa], "Level two principal");
    assert_eq!(&detail_rows[0][mn_credit], "25.00");
    assert_eq!(&detail_rows[0][mn_balance], "75.00");
    assert_eq!(&detail_rows[0][us_debit], "0.00");
    assert_eq!(&detail_rows[1][account], "103");
    assert_eq!(&detail_rows[1][glosa], "Second level two principal");
    assert!(
        !rows
            .iter()
            .any(|row| &row[account] == "101" || &row[account] == "102")
    );
    assert!(
        !rows
            .iter()
            .any(|row| &row[glosa] == "Outside date principal")
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn selects_movement_glosa_and_rejects_invalid_options() {
    let fixture = fixture();
    let output = report(
        &fixture,
        "-",
        "3",
        "2025-01-02",
        "2025-01-02",
        "movimiento",
        "grande",
        "S",
        "S",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let glosa = index(&output, "glosa");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][glosa], "Level three movement");
    let output = report(
        &fixture,
        "-",
        "1",
        "2025-01-02",
        "2025-01-02",
        "movimiento",
        "grande",
        "S",
        "N",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("balance level"));
    let output = report(
        &fixture,
        "-",
        "3",
        "2025-01-03",
        "2025-01-02",
        "movimiento",
        "grande",
        "S",
        "N",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("date range"));
    let output = report(
        &fixture,
        "-",
        "3",
        "2025-01-02",
        "2025-01-02",
        "principal",
        "grande",
        "S",
        "N",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("states CSV"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn renders_both_form_sizes_and_pages_selected_accounts() {
    if Command::new("typst").arg("--version").output().is_err()
        || Command::new("pdftotext").arg("-v").output().is_err()
    {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = report(
        &fixture,
        "-",
        "2",
        "2025-01-01",
        "2025-01-31",
        "movimiento",
        "grande",
        "S",
        "S",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = fixture.directory.join("report.csv");
    let pdf_path = fixture.directory.join("report.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg("reports/ctdocu18.typ")
        .arg(&pdf_path)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = Command::new("pdftotext")
        .arg(&pdf_path)
        .arg("-")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("Estado de cuenta por nivel"));
    assert!(text.contains("100 · Level two one"));
    assert!(text.contains("103 · Level two two"));
    assert_eq!(text.matches('\u{000c}').count(), 2, "{text}");

    let output = report(
        &fixture,
        "-",
        "2",
        "2025-01-01",
        "2025-01-31",
        "movimiento",
        "chico",
        "N",
        "N",
    );
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg("reports/ctdocu18.typ")
        .arg(fixture.directory.join("small.pdf"))
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_movement_glosa_without_a_journal_description_column() {
    let fixture = fixture();
    let journal = fs::read_to_string(&fixture.journal).unwrap();
    let journal = journal.lines().map(|line| {
        line.rsplit_once(',')
            .map(|(left, _)| left.to_owned())
            .unwrap_or_else(|| line.to_owned())
    });
    fs::write(&fixture.journal, journal.collect::<Vec<_>>().join("\n")).unwrap();
    let output = report(
        &fixture,
        "-",
        "2",
        "2025-01-01",
        "2025-01-31",
        "movimiento",
        "chico",
        "N",
        "N",
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("memo or glosa"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}
