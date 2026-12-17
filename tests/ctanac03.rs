use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static TEMP_DIR_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
}

fn temp_dir() -> PathBuf {
    for _ in 0..128 {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = TEMP_DIR_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "contable-ctanac03-{}-{timestamp}-{sequence}",
            std::process::id(),
        ));
        match fs::create_dir(&directory) {
            Ok(()) => return directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("cannot create CTANAC03 test fixture: {error}"),
        }
    }
    panic!("could not create a unique CTANAC03 test fixture directory")
}

fn fixture() -> Fixture {
    let directory = temp_dir();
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
            "2025-01-10,00,000001,P,,Invoice principal glosa\n",
            "2025-01-15,00,000002,P,,Payment principal glosa\n",
            "2025-02-14,00,000003,P,,Other annex principal glosa\n",
            "2025-02-20,00,000004,P,,Pending principal glosa\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,annex_type,reference_annex_type,",
            "requires_document_reference,requires_due_date,",
            "requires_document_reference_2,reference_currency,bank_reconciliation,requires_cost_center\n",
            "120101,Receivables,A,3,C,,S,N,N,,N,true\n",
            "120102,Other receivables,A,2,C,,N,N,N,,N,true\n",
            "130101,Payables,P,3,S,,S,N,N,,N,false\n",
            "201,Control,P,,,,N,N,N,,N,false\n",
            "401,Revenue,P,,,,N,N,N,,N,false\n",
            "101,Cash,A,,,,N,N,N,,N,false\n",
        ),
    )
    .unwrap();
    fs::write(&cost_centers, "code,name\n010,Sales\n020,Operations\n").unwrap();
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
            "date,subjournal,voucher,sequence,currency,account,side,amount,annex,document_type,document_number,document_date,cost_center,memo\n",
            "2025-01-10,00,000001,001,MN,120101,D,60.00,A1,FA,000123,2025-01-10,010,Invoice movement glosa\n",
            "2025-01-10,00,000001,002,MN,120102,D,40.00,A1,,,,010,Follow-up movement glosa\n",
            "2025-01-10,00,000001,003,MN,401,H,100.00,,,,,,Revenue movement glosa\n",
            "2025-01-15,00,000002,001,US,120101,H,50.00,A1,FA,000124,2025-01-15,020,Payment movement glosa\n",
            "2025-01-15,00,000002,002,US,401,D,50.00,,,,,,Cash movement glosa\n",
            "2025-02-14,00,000003,001,MN,120101,D,20.00,A2,FA,000456,2025-02-14,010,Other annex movement glosa\n",
            "2025-02-14,00,000003,002,MN,401,H,20.00,,,,,,Revenue movement glosa\n",
            "2025-02-20,00,000004,001,MN,120101,D,10.00,A1,FA,000789,2025-02-20,010,Pending movement glosa\n",
            "2025-02-20,00,000004,002,MN,401,H,10.00,,,,,,Revenue movement glosa\n",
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

struct Filters<'a> {
    annex_type: &'a str,
    annex_start: &'a str,
    annex_end: &'a str,
    date_start: &'a str,
    date_end: &'a str,
    glosa: &'a str,
}

fn report(fixture: &Fixture, filters: Filters<'_>) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["estado-cuenta", "anexo-bimoneda"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            filters.annex_type,
            filters.annex_start,
            filters.annex_end,
            filters.date_start,
            filters.date_end,
            filters.glosa,
        ])
        .output()
        .unwrap()
}

fn single_currency_report(fixture: &Fixture, currency: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["estado-cuenta", "anexo"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            currency,
            "C",
            "A1",
            "A1",
            "2025-01-01",
            "2025-02-28",
            "principal",
        ])
        .output()
        .unwrap()
}

fn default_filters() -> Filters<'static> {
    Filters {
        annex_type: "C",
        annex_start: "A1",
        annex_end: "A1",
        date_start: "2025-01-01",
        date_end: "2025-02-28",
        glosa: "principal",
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

fn available(tool: &str, argument: &str) -> bool {
    Command::new(tool).arg(argument).output().is_ok()
}

fn compile(csv_path: &Path, pdf_path: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(format!(
            "{}/reports/ctanac03.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf_path)
        .output()
        .unwrap()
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
fn groups_finalized_annex_movements_with_native_currency_totals_and_renders_pdf() {
    let fixture = fixture();
    let output = report(&fixture, default_filters());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let header_count = csv::Reader::from_reader(output.stdout.as_slice())
        .headers()
        .unwrap()
        .len();
    assert_eq!(header_count, 23);
    let kind = index(&output, "record_type");
    let voucher = index(&output, "voucher");
    let annex = index(&output, "annex");
    let annex_type = index(&output, "annex_type");
    let account = index(&output, "account");
    let glosa = index(&output, "glosa");
    let mn_debit = index(&output, "mn_debit");
    let us_credit = index(&output, "us_credit");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    let account_totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "account_total")
        .collect();
    let annex_totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "annex_total")
        .collect();
    assert_eq!(details.len(), 3);
    assert_eq!(&details[0][voucher], "000001");
    assert_eq!(&details[0][annex], "A1");
    assert_eq!(&details[0][mn_debit], "60.00");
    assert_eq!(&details[0][glosa], "Invoice principal glosa");
    assert_eq!(&details[1][voucher], "000002");
    assert_eq!(&details[1][us_credit], "50.00");
    assert_eq!(&details[1][glosa], "Payment principal glosa");
    assert_eq!(&details[2][account], "120102");
    assert_eq!(&details[2][mn_debit], "40.00");
    assert_eq!(&details[2][glosa], "Invoice principal glosa");
    assert_eq!(account_totals.len(), 2);
    assert_eq!(&account_totals[0][account], "120101");
    assert_eq!(&account_totals[0][mn_debit], "60.00");
    assert_eq!(&account_totals[0][us_credit], "50.00");
    assert_eq!(&account_totals[1][account], "120102");
    assert_eq!(&account_totals[1][mn_debit], "40.00");
    assert_eq!(annex_totals.len(), 1);
    assert_eq!(&annex_totals[0][annex], "A1");
    assert_eq!(&annex_totals[0][annex_type], "C");
    assert_eq!(&annex_totals[0][mn_debit], "100.00");
    assert_eq!(&annex_totals[0][us_credit], "50.00");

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
    assert!(
        text.contains("Account statement by annex and account"),
        "{text}"
    );
    assert!(text.contains("A1 · Customer Alpha"), "{text}");
    assert!(text.contains("00-000001"), "{text}");
    assert!(text.contains("Account totals"), "{text}");
    assert!(text.contains("Annex totals"), "{text}");
    assert!(text.contains("100.00") && text.contains("50.00"), "{text}");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn filters_annex_and_date_ranges_and_uses_movement_glosa() {
    let fixture = fixture();
    let output = report(
        &fixture,
        Filters {
            annex_start: "-",
            annex_end: "-",
            date_end: "2025-01-31",
            glosa: "movimiento",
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
    let voucher = index(&output, "voucher");
    let glosa = index(&output, "glosa");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 3);
    assert_eq!(&details[0][voucher], "000001");
    assert_eq!(&details[0][glosa], "Invoice movement glosa");
    assert_eq!(&details[1][voucher], "000002");
    assert_eq!(&details[1][glosa], "Payment movement glosa");
    assert_eq!(&details[2][voucher], "000001");
    assert_eq!(&details[2][glosa], "Follow-up movement glosa");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_unknown_annexes_invalid_dates_and_glosa_modes() {
    let fixture = fixture();
    let unknown_annex = report(
        &fixture,
        Filters {
            annex_start: "UNKNOWN",
            annex_end: "-",
            ..default_filters()
        },
    );
    assert!(!unknown_annex.status.success());
    assert!(String::from_utf8_lossy(&unknown_annex.stderr).contains("unknown start annex"));

    let invalid_dates = report(
        &fixture,
        Filters {
            date_start: "2025-03-01",
            date_end: "2025-02-01",
            ..default_filters()
        },
    );
    assert!(!invalid_dates.status.success());
    assert!(String::from_utf8_lossy(&invalid_dates.stderr).contains("date range start"));

    let invalid_glosa = report(
        &fixture,
        Filters {
            glosa: "ambas",
            ..default_filters()
        },
    );
    assert!(!invalid_glosa.status.success());
    assert!(String::from_utf8_lossy(&invalid_glosa.stderr).contains("glosa mode"));

    let invalid_currency = single_currency_report(&fixture, "EUR");
    assert!(!invalid_currency.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_currency.stderr).contains("currency must be MN or US")
    );

    let journal = fs::read_to_string(&fixture.journal).unwrap();
    let unsupported_currency = journal.replace(
        "2025-02-20,00,000004,001,MN,120101",
        "2025-02-20,00,000004,001,EUR,120101",
    );
    fs::write(&fixture.journal, unsupported_currency).unwrap();
    let unsupported_currency = single_currency_report(&fixture, "US");
    assert!(!unsupported_currency.status.success());
    let error = String::from_utf8_lossy(&unsupported_currency.stderr);
    assert!(
        error.contains("unsupported currency") || error.contains("invalid currency"),
        "{error}"
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn filters_one_currency_and_renders_the_selected_currency_only() {
    let fixture = fixture();
    let output = single_currency_report(&fixture, "US");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let currency = index(&output, "filter_currency");
    let mn_debit = index(&output, "mn_debit");
    let mn_credit = index(&output, "mn_credit");
    let us_debit = index(&output, "us_debit");
    let us_credit = index(&output, "us_credit");
    assert_eq!(rows[0].len(), 24);
    assert_eq!(&rows[0][currency], "US");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    let account_totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "account_total")
        .collect();
    let annex_totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "annex_total")
        .collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][us_credit], "50.00");
    assert_eq!(&details[0][mn_debit], "");
    assert_eq!(&details[0][mn_credit], "");
    assert_eq!(account_totals.len(), 1);
    assert_eq!(&account_totals[0][us_credit], "50.00");
    assert_eq!(&account_totals[0][mn_debit], "");
    assert_eq!(&account_totals[0][mn_credit], "");
    assert_eq!(annex_totals.len(), 1);
    assert_eq!(&annex_totals[0][us_credit], "50.00");
    assert_eq!(&annex_totals[0][us_debit], "0.00");
    assert_eq!(&annex_totals[0][mn_debit], "");
    assert_eq!(&annex_totals[0][mn_credit], "");

    let mn_output = single_currency_report(&fixture, "MN");
    assert!(
        mn_output.status.success(),
        "{}",
        String::from_utf8_lossy(&mn_output.stderr)
    );
    let mn_rows = records(&mn_output);
    let mn_kind = index(&mn_output, "record_type");
    let mn_currency = index(&mn_output, "filter_currency");
    let mn_details: Vec<_> = mn_rows
        .iter()
        .filter(|row| &row[mn_kind] == "detail")
        .collect();
    assert_eq!(&mn_rows[0][mn_currency], "MN");
    assert_eq!(mn_details.len(), 2);
    assert!(
        mn_details
            .iter()
            .all(|row| &row[us_debit] == "" && &row[us_credit] == "")
    );
    let mn_account_total = mn_rows
        .iter()
        .find(|row| &row[mn_kind] == "account_total")
        .unwrap();
    assert_eq!(&mn_account_total[us_debit], "");
    assert_eq!(&mn_account_total[us_credit], "");

    if !available("typst", "--version") || !available("pdftotext", "-v") {
        eprintln!("skipping PDF text check: typst and pdftotext are required");
        fs::remove_dir_all(fixture.directory).unwrap();
        return;
    }
    let csv_path = fixture.directory.join("unimoneda.csv");
    let pdf_path = fixture.directory.join("unimoneda.pdf");
    fs::write(&csv_path, &output.stdout).unwrap();
    let rendered = compile(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    assert!(text.contains("Single-currency account statement"), "{text}");
    assert!(
        text.contains("US debit") && text.contains("US credit"),
        "{text}"
    );
    assert!(
        !text.contains("MN debit") && !text.contains("MN credit"),
        "{text}"
    );
    assert!(text.contains("50.00"), "{text}");
    fs::remove_dir_all(fixture.directory).unwrap();
}
