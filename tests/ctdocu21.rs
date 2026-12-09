use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
}

fn fixture() -> Fixture {
    let directory = loop {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctdocu21-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&directory) {
            Ok(()) => break directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "cannot create fixture directory {}: {error}",
                directory.display()
            ),
        }
    };
    let fixture = Fixture {
        states: directory.join("states.csv"),
        journal: directory.join("journal.csv"),
        accounts: directory.join("accounts.csv"),
        annexes: directory.join("annexes.csv"),
        directory,
    };
    fs::write(fixture.directory.join("periods.csv"), "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,description,status,finalized_hash\n",
            "2024-12-30,00,000001,Before range,P,\n",
            "2024-12-31,00,000002,USD opening,P,\n",
            "2025-01-01,00,000003,Principal credit,P,\n",
            "2025-01-02,00,000004,USD debit,P,\n",
            "2025-01-03,00,000005,Pending principal,P,\n",
            "2025-01-02,00,000006,Other annex,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.accounts,
        concat!(
            "code,name,type,balance_level,annex_type,requires_document_reference,requires_due_date,requires_cost_center\n",
            "120101,Receivables,A,3,C,S,N,false\n",
            "201,Offset,P,,,,,false\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,A1,Customer One,,20100000001,MN,V\n",
            "C,A2,Customer Two,,20100000002,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.journal,
        concat!(
            "date,subjournal,voucher,sequence,currency,account,side,amount,annex,document_type,document_number,document_date,memo\n",
            "2024-12-30,00,000001,001,MN,120101,D,100.00,A1,FA,INV-1,2024-12-30,Opening debit\n",
            "2024-12-30,00,000001,002,MN,201,H,100.00,,,,,Opening counter\n",
            "2024-12-31,00,000002,001,US,120101,D,5.00,A1,FA,INV-2,2024-12-31,USD opening\n",
            "2024-12-31,00,000002,002,US,201,H,5.00,,,,,USD counter\n",
            "2025-01-01,00,000003,001,MN,120101,H,20.00,A1,FA,INV-3,2025-01-01,Movement credit\n",
            "2025-01-01,00,000003,002,MN,201,D,20.00,,,,,Movement counter\n",
            "2025-01-02,00,000004,001,US,120101,D,10.00,A1,FA,INV-4,2025-01-02,USD debit\n",
            "2025-01-02,00,000004,002,US,201,H,10.00,,,,,USD counter\n",
            "2025-01-03,00,000005,001,MN,120101,D,99.00,A1,FA,INV-5,2025-01-03,Pending movement\n",
            "2025-01-03,00,000005,002,MN,201,H,99.00,,,,,Pending counter\n",
            "2025-01-02,00,000006,001,MN,120101,D,50.00,A2,FA,INV-6,2025-01-02,Other annex movement\n",
            "2025-01-02,00,000006,002,MN,201,H,50.00,,,,,Other annex counter\n",
        ),
    )
    .unwrap();
    fs::write(
        fixture.directory.join("document-types.csv"),
        "table,code,name,side\n06,FA,Invoice,\n",
    )
    .unwrap();
    for voucher in ["000001", "000002", "000003", "000004", "000006"] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(fixture.directory.join("periods.csv"))
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .args(["00", voucher, "-"])
            .arg(&fixture.annexes)
            .arg(fixture.directory.join("document-types.csv"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&fixture.states, output.stdout).unwrap();
    }
    fixture
}

fn report(
    fixture: &Fixture,
    annex_selected: &str,
    annex_start: &str,
    annex_end: &str,
    date_start: &str,
    date_end: &str,
    glosa_mode: &str,
    print_datetime: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu21"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.annexes)
        .args([
            "120101",
            annex_selected,
            annex_start,
            annex_end,
            date_start,
            date_end,
            glosa_mode,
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
fn reports_annex_openings_running_currency_balances_and_glosa_modes() {
    let fixture = fixture();
    let output = report(
        &fixture,
        "S",
        "A1",
        "A1",
        "2025-01-01",
        "2025-01-03",
        "ambas",
        "N",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = records(&output);
    let kind = index(&output, "record_type");
    let annex = index(&output, "annex");
    let voucher = index(&output, "voucher");
    let glosa = index(&output, "glosa");
    let mn_credit = index(&output, "mn_credit");
    let mn_balance = index(&output, "mn_balance");
    let us_debit = index(&output, "us_debit");
    let us_balance = index(&output, "us_balance");
    let opening: Vec<_> = rows.iter().filter(|row| &row[kind] == "opening").collect();
    assert_eq!(opening.len(), 1);
    assert_eq!(&opening[0][annex], "A1");
    assert_eq!(&opening[0][mn_balance], "100.00");
    assert_eq!(&opening[0][us_balance], "5.00");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][voucher], "000003");
    assert_eq!(&details[0][glosa], "Principal credit / Movement credit");
    assert_eq!(&details[0][mn_credit], "20.00");
    assert_eq!(&details[0][mn_balance], "80.00");
    assert_eq!(&details[1][voucher], "000004");
    assert_eq!(&details[1][us_debit], "10.00");
    assert_eq!(&details[1][us_balance], "15.00");
    let grand_total = rows.iter().find(|row| &row[kind] == "grand_total").unwrap();
    assert_eq!(&grand_total[mn_balance], "80.00");
    assert_eq!(&grand_total[us_balance], "15.00");
    assert!(
        !rows.iter().any(|row| {
            &row[kind] == "detail" && (&row[voucher] == "000005" || &row[annex] == "A2")
        }),
        "pending and out-of-range annex movements must not appear"
    );
    let mut state_reader = csv::Reader::from_path(&fixture.states).unwrap();
    let state_headers = state_reader.headers().unwrap().clone();
    let mut state_writer = csv::Writer::from_writer(Vec::new());
    state_writer.write_record(&state_headers).unwrap();
    for row in state_reader.records() {
        let row = row.unwrap();
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if fields[2] == "000001" {
            fields[5] = "corrupt".to_owned();
        }
        state_writer.write_record(fields).unwrap();
    }
    fs::write(&fixture.states, state_writer.into_inner().unwrap()).unwrap();
    let corrupt = report(
        &fixture,
        "S",
        "A1",
        "A1",
        "2025-01-01",
        "2025-01-03",
        "ambas",
        "N",
    );
    assert!(!corrupt.status.success());
    assert!(
        String::from_utf8_lossy(&corrupt.stderr).contains("voucher changed since finalization")
    );
    fs::remove_dir_all(&fixture.directory).unwrap();
}

#[test]
fn includes_all_annexes_when_selection_is_disabled_and_rejects_invalid_ranges() {
    let fixture = fixture();
    let output = report(
        &fixture,
        "N",
        "-",
        "-",
        "2025-01-01",
        "2025-01-03",
        "movimiento",
        "N",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        records(&output)
            .iter()
            .any(|row| &row[index(&output, "annex")] == "A2")
    );
    let invalid = report(
        &fixture,
        "S",
        "A2",
        "A1",
        "2025-01-01",
        "2025-01-03",
        "movimiento",
        "N",
    );
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("annex range"));
    fs::remove_dir_all(&fixture.directory).unwrap();
}

#[test]
fn uses_principal_glosa_and_includes_the_utc_print_timestamp() {
    let fixture = fixture();
    let output = report(
        &fixture,
        "S",
        "A1",
        "A1",
        "2025-01-01",
        "2025-01-03",
        "principal",
        "S",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let kind = index(&output, "record_type");
    let rows = records(&output);
    let criteria = rows.iter().find(|row| &row[kind] == "criteria").unwrap();
    let printed_at = &criteria[index(&output, "printed_at")];
    assert_eq!(printed_at.len(), 23);
    assert!(printed_at.ends_with(" UTC"));
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(&details[0][index(&output, "glosa")], "Principal credit");
    fs::remove_dir_all(&fixture.directory).unwrap();
}

#[test]
fn renders_the_daily_balance_report_to_pdf() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = report(
        &fixture,
        "S",
        "A1",
        "A1",
        "2025-01-01",
        "2025-01-03",
        "ambas",
        "N",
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
        .arg("reports/ctdocu21.typ")
        .arg(&pdf_path)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    assert!(text.contains("Estado de cuenta con saldo diario"));
    assert!(text.contains("Anexo A1 · Customer One"));
    assert!(text.contains("Saldo anterior"));
    assert!(text.contains("Principal credit / Movement credit"));
    let all_annexes = report(
        &fixture,
        "N",
        "-",
        "-",
        "2025-01-01",
        "2025-01-03",
        "movimiento",
        "N",
    );
    assert!(all_annexes.status.success());
    fs::write(&csv_path, &all_annexes.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg("reports/ctdocu21.typ")
        .arg(fixture.directory.join("all-annexes.pdf"))
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(pdf_text(&fixture.directory.join("all-annexes.pdf")).contains("Todos los anexos"));
    fs::remove_dir_all(&fixture.directory).unwrap();
}

fn available(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
