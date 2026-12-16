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
        "contable-ctanre03-{}-{}",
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
            "2025-01-20,00,000002,P,,Later principal\n",
            "2025-02-10,00,000003,P,,Outside date principal\n",
            "2025-01-15,00,000004,P,,Pending principal\n",
            "2025-01-25,00,000005,P,,Other annex principal\n",
            "2025-01-25,00,000006,P,,Other account principal\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,",
            "requires_cost_center,registration_mode,debit_destination,credit_destination,",
            "requires_document_reference\n",
            "120101,Receivable A,A,3,C,C,true,M,,,S\n",
            "120102,Receivable B,A,3,,C,true,M,,,N\n",
            "6001,Counter account,P,3,,,false,M,,,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,R1,Reference One,,20100000001,MN,V\n",
            "C,R2,Reference Two,,20100000002,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(&cost_centers, "code,name\n01,General\n").unwrap();
    fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,sequence,currency,account,side,amount,annex,reference_annex,document_type,document_number,document_date,due_date,cost_center,memo\n",
            "2025-01-10,00,000001,001,MN,120101,D,100.00,R1,R1,FA,INV-001,2025-01-08,,01,Reference debit\n",
            "2025-01-10,00,000001,002,MN,6001,H,100.00,,,FA,INV-001,2025-01-08,,,Counter debit\n",
            "2025-01-10,00,000001,003,US,120101,D,20.00,R1,R1,FA,INV-001,2025-01-08,,01,Reference dollar debit\n",
            "2025-01-10,00,000001,004,US,6001,H,20.00,,,FA,INV-001,2025-01-08,,,Counter dollar credit\n",
            "2025-01-20,00,000002,001,MN,120101,H,30.00,R1,R1,FA,INV-002,2025-01-18,,01,Reference credit\n",
            "2025-01-20,00,000002,002,MN,6001,D,30.00,,,FA,INV-002,2025-01-18,,,Counter debit\n",
            "2025-02-10,00,000003,001,MN,120101,D,10.00,R1,R1,FA,INV-003,2025-02-08,,01,Outside date debit\n",
            "2025-02-10,00,000003,002,MN,6001,H,10.00,,,FA,INV-003,2025-02-08,,,Counter credit\n",
            "2025-01-15,00,000004,001,MN,120101,D,5.00,R1,R1,FA,INV-004,2025-01-14,,01,Pending debit\n",
            "2025-01-15,00,000004,002,MN,6001,H,5.00,,,FA,INV-004,2025-01-14,,,Counter credit\n",
            "2025-01-25,00,000005,001,MN,120101,D,40.00,R2,R2,FA,INV-005,2025-01-24,,01,Other reference debit\n",
            "2025-01-25,00,000005,002,MN,6001,H,40.00,,,FA,INV-005,2025-01-24,,,Counter credit\n",
            "2025-01-25,00,000006,001,MN,120102,D,70.00,,R1,FA,INV-006,2025-01-25,,01,Other account debit\n",
            "2025-01-25,00,000006,002,MN,6001,H,70.00,,,FA,INV-006,2025-01-25,,,Counter credit\n",
        ),
    )
    .unwrap();

    for voucher in ["000001", "000002", "000003", "000005", "000006"] {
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
    report_with_glosa(fixture, "movimiento")
}

fn report_with_glosa(fixture: &Fixture, glosa: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctanre03"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            "C",
            "R1",
            "R1",
            "2025-01-01",
            "2025-01-31",
            "120101",
            "120101",
            glosa,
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

fn available(tool: &str, argument: &str) -> bool {
    Command::new(tool).arg(argument).output().is_ok()
}

fn render(csv_path: &Path, pdf_path: &Path) -> Output {
    let directory = csv_path.parent().unwrap();
    let template = directory.join("ctanre03.typ");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctanre03.typ"),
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
fn filters_reference_annex_account_date_and_finalized_rows() {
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
    let reference_annex = index(&output, "reference_annex");
    let annex = index(&output, "annex");
    let document_number = index(&output, "document_number");
    let document_date = index(&output, "document_date");
    let cost_center = index(&output, "cost_center");
    let glosa = index(&output, "glosa");
    let mn_debit = index(&output, "mn_debit");
    let mn_credit = index(&output, "mn_credit");
    let us_debit = index(&output, "us_debit");
    let us_credit = index(&output, "us_credit");
    assert!(
        !output
            .stdout
            .windows(b"mn_balance".len())
            .any(|window| window == b"mn_balance"),
        "the wide report shows charges and credits without net balances"
    );
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 3);
    assert_eq!(&details[0][reference_annex], "R1");
    assert_eq!(&details[0][account], "120101");
    assert_eq!(&details[0][cost_center], "01");
    assert_eq!(&details[0][glosa], "Reference debit");
    assert_eq!(&details[0][annex], "R1");
    assert_eq!(&details[0][document_number], "INV-001");
    assert_eq!(&details[0][document_date], "2025-01-08");
    assert_eq!(&details[0][mn_debit], "100.00");
    assert_eq!(&details[0][us_debit], "0.00");
    assert_eq!(&details[1][us_debit], "20.00");
    assert_eq!(&details[1][mn_debit], "0.00");
    assert_eq!(&details[2][mn_credit], "30.00");
    assert_eq!(&details[2][us_credit], "0.00");
    assert!(
        !rows.iter().any(|row| {
            [&row[account], &row[reference_annex]]
                .into_iter()
                .any(|value| matches!(value.as_ref(), "120102" | "6001" | "R2"))
        }),
        "the report must omit other accounts, other references, and pending or out-of-range rows"
    );
    let subtotal = rows
        .iter()
        .find(|row| &row[kind] == "subtotal" && &row[account] == "120101")
        .unwrap();
    assert_eq!(&subtotal[mn_debit], "100.00");
    assert_eq!(&subtotal[mn_credit], "30.00");
    assert_eq!(&subtotal[us_debit], "20.00");
    assert_eq!(&subtotal[us_credit], "0.00");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn selects_principal_glosa_from_voucher_state() {
    let fixture = fixture();
    let output = report_with_glosa(&fixture, "principal");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let glosa = index(&output, "glosa");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(&details[0][glosa], "January principal");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_reversed_account_ranges() {
    let fixture = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctanre03"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            "C",
            "R1",
            "R1",
            "2025-01-01",
            "2025-01-31",
            "120102",
            "120101",
            "movimiento",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("account range start"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn renders_the_reference_annex_statement_pdf() {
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
    let csv_path = fixture.directory.join("ctanre03.csv");
    let pdf_path = fixture.directory.join("ctanre03.pdf");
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
    assert!(text.contains("CTANRE03"));
    assert!(text.contains("Reference debit"));
    assert!(text.contains("01"));
    assert!(text.contains("MN Debe") && text.contains("MN Haber"));
    assert!(text.contains("US Debe") && text.contains("US Haber"));
    assert!(text.contains("100.00") && text.contains("20.00"));
    let info = Command::new("pdfinfo").arg(&pdf_path).output().unwrap();
    let info = String::from_utf8_lossy(&info.stdout);
    assert!(info.lines().any(|line| {
        line.starts_with("Pages:") && line.split_once(':').unwrap().1.trim() == "1"
    }));
    fs::remove_dir_all(fixture.directory).unwrap();
}
