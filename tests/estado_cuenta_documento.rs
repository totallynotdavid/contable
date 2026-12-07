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
    document_types: PathBuf,
}

fn temp_dir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-estado-cuenta-documento-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn fixture() -> Fixture {
    let directory = temp_dir();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let annexes = directory.join("annexes.csv");
    let document_types = directory.join("document-types.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description\n",
            "2025-01-10,00,000001,P,,Invoice principal glosa\n",
            "2025-02-10,00,000002,P,,Payment principal glosa\n",
            "2025-02-14,00,000003,P,,Other invoice glosa\n",
            "2025-02-20,00,000004,P,,Pending invoice glosa\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,",
            "requires_document_reference,requires_due_date,",
            "requires_document_reference_2,reference_currency,bank_reconciliation\n",
            "120101,Receivables,A,3,C,,S,N,N,,N\n",
            "130101,Payables,P,3,S,,S,N,N,,N\n",
            "201,Control,P,,,,N,N,N,,N\n",
            "401,Revenue,P,,,,N,N,N,,N\n",
            "101,Cash,A,,,,N,N,N,,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Customer Alpha,,20100000001,MN,V\n",
            "C,A2,Customer Beta,,20100000002,US,V\n",
            "S,B1,Provider One,,20100000003,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        "table,code,name,side\n06,FA,Invoice,\n06,NC,Credit note,\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,sequence,currency,account,side,amount,annex,document_type,document_number,document_date,memo\n",
            "2025-01-10,00,000001,001,MN,120101,D,100.00,A1,FA,000123,2025-01-10,Invoice movement glosa\n",
            "2025-01-10,00,000001,002,MN,401,H,100.00,,,,,Revenue movement glosa\n",
            "2025-02-10,00,000002,001,MN,120101,H,10.00,A1,FA,000123,2025-01-10,Payment movement glosa\n",
            "2025-02-10,00,000002,002,MN,101,D,10.00,,,,,Cash movement glosa\n",
            "2025-02-14,00,000003,001,US,120101,D,50.00,A2,FA,000456,2025-02-14,Other invoice movement\n",
            "2025-02-14,00,000003,002,US,401,H,50.00,,,,,Revenue movement glosa\n",
            "2025-02-20,00,000004,001,MN,120101,D,12.00,A1,FA,000123,2025-02-20,Pending movement glosa\n",
            "2025-02-20,00,000004,002,MN,401,H,12.00,,,,,Revenue movement glosa\n",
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
            .args(["00", voucher, "-"])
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
        document_types,
    }
}

struct Filters<'a> {
    document_start: (&'a str, &'a str),
    document_end: (&'a str, &'a str),
    account_start: &'a str,
    account_end: &'a str,
    annex_start: &'a str,
    annex_end: &'a str,
    date_start: &'a str,
    date_end: &'a str,
    glosa: &'a str,
    print_annex: &'a str,
    print_totals: &'a str,
}

fn report(fixture: &Fixture, filters: Filters<'_>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["estado-cuenta", "documento"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .args([
            filters.document_start.0,
            filters.document_start.1,
            filters.document_end.0,
            filters.document_end.1,
            filters.account_start,
            filters.account_end,
            filters.annex_start,
            filters.annex_end,
            filters.date_start,
            filters.date_end,
            filters.glosa,
            filters.print_annex,
            filters.print_totals,
        ])
        .output()
        .unwrap()
}

fn default_filters() -> Filters<'static> {
    Filters {
        document_start: ("FA", "000123"),
        document_end: ("FA", "000123"),
        account_start: "120101",
        account_end: "120101",
        annex_start: "A1",
        annex_end: "A1",
        date_start: "2025-01-01",
        date_end: "2025-02-28",
        glosa: "principal",
        print_annex: "S",
        print_totals: "S",
    }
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

fn compile(csv_path: &Path, pdf_path: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(format!(
            "{}/reports/estado-cuenta-documento.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf_path)
        .output()
        .unwrap()
}

fn available(tool: &str, argument: &str) -> bool {
    Command::new(tool).arg(argument).output().is_ok()
}

fn pdf_text(path: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(path)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn filters_finalized_document_movements_and_renders_totals_and_annexes() {
    let fixture = fixture();
    let output = report(&fixture, default_filters());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let voucher = index(&output, "voucher");
    let debit = index(&output, "debit");
    let credit = index(&output, "credit");
    let glosa = index(&output, "glosa");
    let annex_name = index(&output, "annex_name");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    let totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "document_total")
        .collect();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][voucher], "000001");
    assert_eq!(&details[0][debit], "100.00");
    assert_eq!(&details[0][glosa], "Invoice principal glosa");
    assert_eq!(&details[0][annex_name], "Customer Alpha");
    assert_eq!(&details[1][voucher], "000002");
    assert_eq!(&details[1][credit], "10.00");
    assert_eq!(&details[1][glosa], "Payment principal glosa");
    assert_eq!(totals.len(), 1);
    assert_eq!(&totals[0][debit], "100.00");
    assert_eq!(&totals[0][credit], "10.00");

    if !available("typst", "--version") || !available("pdftotext", "-v") {
        eprintln!("skipping PDF text check: typst and pdftotext are required");
        fs::remove_dir_all(fixture.directory).unwrap();
        return;
    }
    let csv_path = fixture.directory.join("statement.csv");
    let pdf_path = fixture.directory.join("statement.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = compile(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    assert!(text.contains("Account statement by document"), "{text}");
    assert!(text.contains("FA · 000123 · Invoice"), "{text}");
    assert!(text.contains("Customer Alpha"), "{text}");
    assert!(text.contains("Invoice principal glosa"), "{text}");
    assert!(text.contains("Document totals"), "{text}");
    assert!(text.contains("100.00") && text.contains("10.00"), "{text}");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn movement_glosa_omits_annex_and_document_totals_when_disabled() {
    let fixture = fixture();
    let output = report(
        &fixture,
        Filters {
            glosa: "movimiento",
            print_annex: "N",
            print_totals: "N",
            ..default_filters()
        },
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
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][glosa], "Invoice movement glosa");
    assert_eq!(&details[1][glosa], "Payment movement glosa");
    assert!(rows.iter().all(|row| &row[kind] != "document_total"));

    if !available("typst", "--version") || !available("pdftotext", "-v") {
        eprintln!("skipping PDF text check: typst and pdftotext are required");
        fs::remove_dir_all(fixture.directory).unwrap();
        return;
    }
    let csv_path = fixture.directory.join("statement-no-annex.csv");
    let pdf_path = fixture.directory.join("statement-no-annex.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = compile(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    assert!(text.contains("Invoice movement glosa"), "{text}");
    assert!(!text.contains("Customer Alpha"), "{text}");
    assert!(!text.contains("Document totals"), "{text}");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_invalid_document_date_annex_and_account_ranges() {
    let fixture = fixture();
    let mut filters = default_filters();
    filters.document_start = ("FA", "000124");
    assert!(!report(&fixture, filters).status.success());

    let mut filters = default_filters();
    filters.date_start = "2025-03-01";
    assert!(!report(&fixture, filters).status.success());

    let mut filters = default_filters();
    filters.account_end = "130101";
    let mixed_types = report(&fixture, filters);
    assert!(!mixed_types.status.success());
    assert!(String::from_utf8_lossy(&mixed_types.stderr).contains("one annex type"));

    let mut filters = default_filters();
    filters.annex_start = "UNKNOWN";
    filters.annex_end = "-";
    let unknown_annex = report(&fixture, filters);
    assert!(!unknown_annex.status.success());
    assert!(
        String::from_utf8_lossy(&unknown_annex.stderr).contains("unknown start annex"),
        "{}",
        String::from_utf8_lossy(&unknown_annex.stderr)
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}
