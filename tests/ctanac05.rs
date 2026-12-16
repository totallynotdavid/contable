use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctanac05-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let annexes = directory.join("annexes.csv");
    let cost_centers = directory.join("cost-centers.csv");
    let document_types = directory.join("document-types.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description\n",
            "2025-01-10,00,000001,P,,January principal\n",
            "2025-02-10,00,000002,P,,Outside date principal\n",
            "2025-01-15,00,000003,P,,Other annex principal\n",
            "2025-01-20,00,000004,P,,Pending principal\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,requires_cost_center,",
            "registration_mode,debit_destination,credit_destination\n",
            "6001,Source expense,A,3,C,false,M,120101,120102\n",
            "6002,Source supplier,P,3,S,false,M,,130101\n",
            "120101,Automatic debit,A,3,C,false,M,,\n",
            "120102,Automatic credit,P,3,C,false,M,,\n",
            "120103,Unmapped account,A,3,C,false,M,,\n",
            "130101,Supplier destination,P,3,S,false,M,,\n",
            "401,Revenue,P,,,false,M,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Customer One,,20100000001,MN,V\n",
            "C,A2,Customer Two,,20100000002,MN,V\n",
            "S,S1,Supplier One,,20100000003,US,V\n",
        ),
    )
    .unwrap();
    fs::write(&cost_centers, "code,name\n").unwrap();
    fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,sequence,currency,account,side,amount,annex,document_type,document_number,document_date,cost_center,memo\n",
            "2025-01-10,00,000001,001,MN,120101,D,60.00,A1,FA,INV-001,2025-01-10,,Automatic debit movement\n",
            "2025-01-10,00,000001,002,MN,401,H,60.00,,,,,,Revenue movement\n",
            "2025-01-10,00,000001,003,US,120102,H,20.00,A1,FA,INV-002,2025-01-10,,Automatic credit movement\n",
            "2025-01-10,00,000001,004,US,401,D,20.00,,,,,,Revenue movement\n",
            "2025-02-10,00,000002,001,MN,120101,D,10.00,A1,FA,INV-003,2025-02-10,,Outside date movement\n",
            "2025-02-10,00,000002,002,MN,401,H,10.00,,,,,,Revenue movement\n",
            "2025-01-15,00,000003,001,MN,120101,D,30.00,A2,FA,INV-004,2025-01-15,,Other annex movement\n",
            "2025-01-15,00,000003,002,MN,401,H,30.00,,,,,,Revenue movement\n",
            "2025-01-20,00,000004,001,MN,120101,D,5.00,A1,FA,INV-005,2025-01-20,,Pending movement\n",
            "2025-01-20,00,000004,002,MN,401,H,5.00,,,,,,Revenue movement\n",
        ),
    )
    .unwrap();

    for voucher in ["000001", "000002", "000003"] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .args(["00", voucher])
            .arg(&cost_centers)
            .arg(&annexes)
            .arg(&document_types)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&states, output.stdout).unwrap();
    }

    Fixture {
        directory,
        states,
        journal,
        accounts,
        annexes,
    }
}

fn report(fixture: &Fixture) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctanac05"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args(["C", "A1", "A1", "2025-01-01", "2025-01-31", "movimiento"])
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

fn available(tool: &str, argument: &str) -> bool {
    Command::new(tool).arg(argument).output().is_ok()
}

fn render(csv_path: &Path, pdf_path: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(format!(
            "{}/reports/ctanac05.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf_path)
        .output()
        .unwrap()
}

#[test]
fn reports_fixed_destination_accounts_with_running_balances_by_annex() {
    let fixture = fixture();
    let output = report(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let account = index(&output, "account");
    let annex = index(&output, "annex");
    let glosa = index(&output, "glosa");
    let mn_debit = index(&output, "mn_debit");
    let us_credit = index(&output, "us_credit");
    let mn_balance = index(&output, "mn_balance");
    let us_balance = index(&output, "us_balance");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][account], "120101");
    assert_eq!(&details[0][annex], "A1");
    assert_eq!(&details[0][mn_debit], "60.00");
    assert_eq!(&details[0][mn_balance], "60.00");
    assert_eq!(&details[0][glosa], "Automatic debit movement");
    assert_eq!(&details[1][account], "120102");
    assert_eq!(&details[1][us_credit], "20.00");
    assert_eq!(&details[1][us_balance], "-20.00");
    assert_eq!(&details[1][glosa], "Automatic credit movement");
    assert!(
        !rows.iter().any(|row| {
            [&row[account], &row[annex]]
                .into_iter()
                .any(|value| matches!(value.as_ref(), "6001" | "120103" | "130101" | "A2"))
        }),
        "the report must omit source, unmapped, other-type, and out-of-range annex rows"
    );
    let account_total = rows
        .iter()
        .find(|row| &row[kind] == "account_total" && &row[account] == "120102")
        .unwrap();
    assert_eq!(&account_total[us_balance], "-20.00");
    let annex_total = rows.iter().find(|row| &row[kind] == "annex_total").unwrap();
    assert_eq!(&annex_total[mn_balance], "60.00");
    assert_eq!(&annex_total[us_balance], "-20.00");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_fixed_destinations_with_a_different_annex_type() {
    let fixture = fixture();
    let accounts = fs::read_to_string(&fixture.accounts).unwrap();
    fs::write(
        &fixture.accounts,
        accounts.replace(
            "6001,Source expense,A,3,C,false,M,120101,120102",
            "6001,Source expense,A,3,C,false,M,120101,130101",
        ),
    )
    .unwrap();
    let output = report(&fixture);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("must use annex type C"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn renders_the_bimonetary_account_statement_pdf() {
    if !available("typst", "--version")
        || !available("pdftotext", "-v")
        || !available("pdfinfo", "-v")
    {
        eprintln!("skipping PDF check: typst, pdftotext, and pdfinfo are required");
        return;
    }
    let fixture = fixture();
    let output = report(&fixture);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = fixture.directory.join("ctanac05.csv");
    let pdf_path = fixture.directory.join("ctanac05.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let compiled = render(&csv_path, &pdf_path);
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf_path)
        .arg("-")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("CTANAC05"));
    assert!(text.contains("Automatic debit movement"));
    assert!(text.contains("Automatic credit movement"));
    assert!(text.contains("MN balance") && text.contains("US balance"));
    assert!(text.contains("-20.00"));
    let info = Command::new("pdfinfo").arg(&pdf_path).output().unwrap();
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(info.lines().any(|line| line.starts_with("Pages:") && line.split_once(':').unwrap().1.trim() == "1"));
    fs::remove_dir_all(fixture.directory).unwrap();
}
