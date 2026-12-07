use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const ACCOUNTS: &str = concat!(
    "code,name,type,balance_level,annex_type,reference_annex_type,",
    "requires_document_reference,requires_due_date,requires_document_reference_2,",
    "reference_currency,bank_reconciliation\n",
    "120101,Receivables,A,3,C,C,S,S,N,,N\n",
    "201,Offset,P,,,,N,N,N,,N\n",
);

const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,reference_annex,",
    "document_type,document_number,document_date,due_date\n",
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,A2,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,,\n",
    "2024-01-10,00,000002,MN,120101,D,50.00,A1,A2,FA,INV-2,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000002,MN,201,H,50.00,,,,,,\n",
    "2024-01-10,00,000003,MN,120101,D,30.00,A1,A2,FA,INV-3,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000003,MN,201,H,30.00,,,,,,\n",
    "2024-01-10,00,000004,US,120101,D,10.00,A1,A2,FA,INV-4,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000004,US,201,H,10.00,,,,,,\n",
    "2024-01-20,00,000005,MN,120101,H,100.00,A1,A2,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-20,00,000005,MN,201,D,100.00,,,,,,\n",
    "2024-01-10,00,000006,MN,120101,H,50.00,A1,A2,FA,INV-2,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000006,MN,201,D,50.00,,,,,,\n",
);

const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "C,A1,Customer One,,20100000001,MN,V\n",
    "C,A2,Reference Customer,,20100000002,MN,V\n",
);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctdocu02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture {
        states: directory.join("states.csv"),
        journal: directory.join("journal.csv"),
        accounts: directory.join("accounts.csv"),
        annexes: directory.join("annexes.csv"),
        document_types: directory.join("document-types.csv"),
        directory,
    };
    fs::write(fixture.directory.join("periods.csv"), "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-10,00,000001,P,\n",
            "2024-01-10,00,000002,P,\n",
            "2024-01-10,00,000003,P,\n",
            "2024-01-10,00,000004,P,\n",
            "2024-01-20,00,000005,P,\n",
            "2024-01-10,00,000006,P,\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(
        &fixture.document_types,
        "table,code,name,side\n06,FA,Invoice,\n",
    )
    .unwrap();
    for voucher in ["000001", "000002", "000003", "000004", "000005", "000006"] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(fixture.directory.join("periods.csv"))
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .args(["00", voucher, "-"])
            .arg(&fixture.annexes)
            .arg(&fixture.document_types)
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

fn run(fixture: &Fixture, selection: &str, reference_annex: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdocu02"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args([
            "2024-01-31",
            "120101",
            "120101",
            selection,
            reference_annex,
            "-",
        ])
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .output()
        .unwrap()
}

fn records(output: &Output) -> (StringRecordSet, Vec<csv::StringRecord>) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let headers = StringRecordSet(reader.headers().unwrap().clone());
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    (headers, rows)
}

struct StringRecordSet(csv::StringRecord);

impl StringRecordSet {
    fn column(&self, name: &str) -> usize {
        self.0.iter().position(|value| value == name).unwrap()
    }
}

#[test]
fn selects_pending_regularized_and_cancelled_documents_and_reports_bimonetary_totals() {
    let fixture = fixture();

    let output = run(&fixture, "pendientes-contable", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 2);
    assert_eq!(&details[0][number], "INV-3");
    assert_eq!(&details[1][number], "INV-4");
    assert!(
        details
            .iter()
            .all(|row| row[headers.column("reference_annex")].is_empty())
    );

    let output = run(&fixture, "pendientes-regularizar", "S");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][number], "INV-1");
    assert_eq!(&details[0][headers.column("reference_annex")], "A2");
    assert_eq!(&details[0][headers.column("provision_date")], "2024-01-10");
    assert_eq!(
        &details[0][headers.column("cancellation_date")],
        "2024-01-20"
    );

    let output = run(&fixture, "pendientes", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(
        details.iter().map(|row| &row[number]).collect::<Vec<_>>(),
        ["INV-1", "INV-3", "INV-4"]
    );

    let output = run(&fixture, "pendientes-y-cancelados", "N");
    let (headers, rows) = records(&output);
    let kind = headers.column("record_type");
    let status = headers.column("status");
    let number = headers.column("document_number");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 4);
    assert!(
        details
            .iter()
            .any(|row| &row[number] == "INV-2" && &row[status] == "cancelled")
    );
    let totals: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "grand_total")
        .collect();
    assert_eq!(totals.len(), 2);
    assert!(
        totals
            .iter()
            .any(|row| &row[headers.column("currency")] == "MN"
                && &row[headers.column("debit")] == "180.00"
                && &row[headers.column("credit")] == "150.00"
                && &row[headers.column("balance")] == "30.00")
    );
    assert!(
        totals
            .iter()
            .any(|row| &row[headers.column("currency")] == "US"
                && &row[headers.column("debit")] == "10.00"
                && &row[headers.column("balance")] == "10.00")
    );
    assert_eq!(
        rows.iter()
            .filter(|row| &row[kind] == "annex_total")
            .count(),
        2
    );
    assert_eq!(
        rows.iter()
            .filter(|row| &row[kind] == "account_total")
            .count(),
        2
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_analytical_documents_typst_report() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture, "pendientes-y-cancelados", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = fixture.directory.join("ctdocu02.csv");
    let pdf = fixture.directory.join("ctdocu02.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctdocu02.typ",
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
        "Reporte Documentos Analítico · CTDOCU02",
        "Pendientes y cancelados",
        "INV-1",
        "A2",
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
