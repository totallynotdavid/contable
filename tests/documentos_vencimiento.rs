use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const TABLE94: &str = concat!(
    "table,code,name\n",
    "94,COB01,120101\n",
    "94,COB02,120102\n",
    "94,PAG01,421101\n",
);
const ACCOUNTS: &str = concat!(
    "code,name,type,balance_level,annex_type,reference_annex_type,",
    "requires_document_reference,requires_due_date,",
    "requires_document_reference_2,reference_currency,bank_reconciliation\n",
    "120101,Receivables,A,3,C,,S,S,N,,N\n",
    "120102,Other receivables,A,3,C,,S,N,N,,N\n",
    "120103,Unconfigured receivables,A,3,C,,S,S,N,,N\n",
    "421101,Payables,P,3,P,,S,S,N,,N\n",
    "201,Offset,P,,,,N,N,N,,N\n",
);
const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "C,A1,Zulu Customer,,20100000001,MN,V\n",
    "C,A2,Alpha Customer,,20100000002,MN,V\n",
    "P,P1,Vendor One,,20100000003,MN,V\n",
);
const DOCUMENT_TYPES: &str = "table,code,name,side\n06,FA,Factura,\n";
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,document_type,",
    "document_number,document_date,due_date\n",
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,FA,INV-1,2024-01-10,2024-02-01\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,\n",
    "2024-01-10,00,000002,MN,120101,D,50.00,A2,FA,INV-2,2024-01-10,2024-02-15\n",
    "2024-01-10,00,000002,MN,201,H,50.00,,,,,\n",
    "2024-01-10,00,000003,MN,120101,D,40.00,A1,FA,INV-3,2024-01-10,2024-03-01\n",
    "2024-01-10,00,000003,MN,201,H,40.00,,,,,\n",
    "2024-01-10,00,000004,MN,120102,D,30.00,A1,FA,INV-4,2024-01-10,\n",
    "2024-01-10,00,000004,MN,201,H,30.00,,,,,\n",
    "2024-01-10,00,000005,US,120101,D,25.00,A1,FA,INV-5,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000005,US,201,H,25.00,,,,,\n",
    "2024-01-10,00,000006,MN,421101,H,60.00,P1,FA,BILL-1,2024-01-10,2024-02-20\n",
    "2024-01-10,00,000006,MN,201,D,60.00,,,,,\n",
    "2024-01-10,00,000007,MN,120103,D,70.00,A1,FA,OUT-1,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000007,MN,201,H,70.00,,,,,\n",
);

struct Fixture {
    directory: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    accounts: std::path::PathBuf,
    table94: std::path::PathBuf,
    annexes: std::path::PathBuf,
    document_types: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-documentos-vencimiento-{}-{}",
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
        table94: directory.join("table-94.csv"),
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
            "2024-01-10,00,000005,P,\n",
            "2024-01-10,00,000006,P,\n",
            "2024-01-10,00,000007,P,\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.table94, TABLE94).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(&fixture.document_types, DOCUMENT_TYPES).unwrap();
    for voucher in [
        "000001", "000002", "000003", "000004", "000005", "000006", "000007",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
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
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        fs::write(&fixture.states, result.stdout).unwrap();
    }
    fixture
}

fn run(
    fixture: &Fixture,
    portfolio: &str,
    annex_type: &str,
    annex_start: &str,
    annex_end: &str,
    start: &str,
    end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["documentos", "por-vencimiento"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.table94)
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .args([
            "2024-03-31",
            portfolio,
            annex_type,
            annex_start,
            annex_end,
            start,
            end,
        ])
        .output()
        .unwrap()
}

#[test]
fn filters_due_date_annex_type_and_range_inclusively() {
    let fixture = fixture();
    let output = run(
        &fixture,
        "cobrar",
        "C",
        "A1",
        "A2",
        "2024-02-01",
        "2024-02-15",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let kind = field("record_type");
    let document = field("document_number");
    let due_date = field("due_date");
    let currency = field("currency");
    let details: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(details.len(), 3);
    assert!(
        details
            .iter()
            .any(|row| &row[document] == "INV-1" && &row[due_date] == "2024-02-01")
    );
    assert!(
        details
            .iter()
            .any(|row| &row[document] == "INV-2" && &row[due_date] == "2024-02-15")
    );
    assert!(
        details
            .iter()
            .any(|row| &row[document] == "INV-5" && &row[currency] == "US")
    );
    assert!(!csv.contains("INV-3"));
    assert!(!csv.contains("INV-4"));
    assert!(!csv.contains("BILL-1"));
    assert!(!csv.contains("OUT-1"));
    assert!(csv.contains("criteria,partial,2024-03-31,cobrar,C,A1,A2,2024-02-01,2024-02-15"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn selects_the_configured_payable_portfolio_and_rejects_reversed_ranges() {
    let fixture = fixture();
    let output = run(
        &fixture,
        "pagar",
        "P",
        "P1",
        "P1",
        "2024-02-20",
        "2024-02-20",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert!(csv.contains("BILL-1"));
    assert!(!csv.contains("INV-1"));

    let output = run(
        &fixture,
        "cobrar",
        "C",
        "A1",
        "A2",
        "2024-02-21",
        "2024-02-20",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("must not be after end"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_the_typst_due_date_report() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(
        &fixture,
        "cobrar",
        "C",
        "A1",
        "A2",
        "2024-02-01",
        "2024-02-15",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = fixture.directory.join("due-dates.csv");
    let pdf = fixture.directory.join("due-dates.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/documentos-vencimiento.typ",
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
        "Pendientes por vencimiento",
        "Cuentas por cobrar",
        "Zulu Customer",
        "INV-1",
        "2024-02-15",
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
    let result = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap()
}
