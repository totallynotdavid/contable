use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const ACCOUNTS: &str = concat!(
    "code,name,type,balance_level,annex_type,reference_annex_type,",
    "requires_document_reference,requires_due_date,",
    "requires_document_reference_2,reference_currency,bank_reconciliation\n",
    "120101,Receivables,A,3,C,,S,S,N,,N\n",
    "201,Offset,P,,,,N,N,N,,N\n",
);
const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "C,A1,Alpha Customer,,20100000001,MN,V\n",
    "C,A2,Beta Customer,,20100000002,MN,V\n",
);
const AREAS: &str = "code,name\n001,Apertura\n002,Ventas\n";
const DOCUMENT_TYPES: &str = "table,code,name,side\n06,FA,Factura,\n";
const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,document_type,",
    "document_number,document_date,due_date,area,memo\n",
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,FA,INV-1,2024-01-10,2024-02-05,001,Invoice memo\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,,,\n",
    "2024-02-20,00,000002,MN,120101,H,30.00,A1,FA,INV-1,2024-01-10,2024-02-05,001,Payment memo\n",
    "2024-02-20,00,000002,MN,201,D,30.00,,,,,,,\n",
    "2024-02-15,00,000003,MN,120101,D,50.00,A2,FA,INV-2,2024-02-15,2024-03-01,002,Area two memo\n",
    "2024-02-15,00,000003,MN,201,H,50.00,,,,,,,\n",
    "2024-01-05,00,000004,MN,120101,D,20.00,A1,FA,INV-3,2024-01-05,2024-02-10,001,Settled invoice\n",
    "2024-01-05,00,000004,MN,201,H,20.00,,,,,,,\n",
    "2024-02-21,00,000005,MN,120101,H,20.00,A1,FA,INV-3,2024-01-05,2024-02-10,001,Settled payment\n",
    "2024-02-21,00,000005,MN,201,D,20.00,,,,,,,\n",
    "2024-02-16,00,000006,US,120101,D,25.00,A1,FA,INV-US,2024-02-16,2024-03-01,001,US memo\n",
    "2024-02-16,00,000006,US,201,H,25.00,,,,,,,\n",
);

struct Fixture {
    directory: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    accounts: std::path::PathBuf,
    areas: std::path::PathBuf,
    annexes: std::path::PathBuf,
    document_types: std::path::PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctarea07-{}-{}",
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
        areas: directory.join("areas.csv"),
        annexes: directory.join("annexes.csv"),
        document_types: directory.join("document-types.csv"),
        directory,
    };
    fs::write(fixture.directory.join("periods.csv"), "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description\n",
            "2024-01-10,00,000001,P,,Original invoice\n",
            "2024-02-20,00,000002,P,,Partial payment\n",
            "2024-02-15,00,000003,P,,Second area invoice\n",
            "2024-01-05,00,000004,P,,Settled invoice\n",
            "2024-02-21,00,000005,P,,Settled payment\n",
            "2024-02-16,00,000006,P,,US invoice\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.areas, AREAS).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(&fixture.document_types, DOCUMENT_TYPES).unwrap();
    for voucher in ["000001", "000002", "000003", "000004", "000005", "000006"] {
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
    areas: [&str; 2],
    subtotal: &str,
    glosa: &str,
    date_start: &str,
    date_end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea07"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.areas)
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .args([
            date_start, date_end, "MN", areas[0], areas[1], subtotal, glosa, "-",
        ])
        .output()
        .unwrap()
}

#[test]
fn carries_opening_balances_and_reports_only_open_documents_in_area_range() {
    let fixture = fixture();
    let output = run(
        &fixture,
        ["001", "001"],
        "area-cuenta-anexo",
        "ambas",
        "2024-02-01",
        "2024-02-28",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout.clone()).unwrap();
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let kind = field("record_type");
    let number = field("document_number");
    let debit = field("debit");
    let credit = field("credit");
    let balance = field("open_balance");
    let principal = field("principal_glosa");
    let movement = field("movement_glosa");
    let details: Vec<_> = rows
        .iter()
        .filter(|row| &row[kind] == "movement" || &row[kind] == "opening_balance")
        .collect();
    assert_eq!(details.len(), 2);
    let opening = details
        .iter()
        .find(|row| &row[kind] == "opening_balance")
        .unwrap();
    assert_eq!(&opening[number], "INV-1");
    assert_eq!(&opening[debit], "100.00");
    assert_eq!(&opening[credit], "0.00");
    assert_eq!(&opening[balance], "100.00");
    assert_eq!(&opening[principal], "");
    let payment = details.iter().find(|row| &row[kind] == "movement").unwrap();
    assert_eq!(&payment[number], "INV-1");
    assert_eq!(&payment[debit], "0.00");
    assert_eq!(&payment[credit], "30.00");
    assert_eq!(&payment[balance], "70.00");
    assert_eq!(&payment[principal], "Partial payment");
    assert_eq!(&payment[movement], "Payment memo");
    assert!(!csv.contains("INV-2"));
    assert!(!csv.contains("INV-3"));
    assert!(!csv.contains("INV-US"));
    assert!(csv.contains("subtotal,partial,2024-02-01,2024-02-28,MN,001,001,area-cuenta-anexo,ambas,001,Apertura,120101,Receivables,C,A1,Alpha Customer"));
    let grand_total = rows.iter().find(|row| &row[kind] == "grand_total").unwrap();
    assert_eq!(&grand_total[debit], "100.00");
    assert_eq!(&grand_total[credit], "30.00");

    let data = fixture.directory.join("ctarea07.csv");
    let pdf = fixture.directory.join("ctarea07.pdf");
    fs::write(&data, output.stdout).unwrap();
    if available("typst", &["--version"]) {
        let rendered = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", data.display()))
            .arg(format!(
                "{}/reports/ctarea07.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(&pdf)
            .output()
            .unwrap();
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            for expected in [
                "Pendientes por área",
                "Apertura",
                "INV-1",
                "Partial payment",
                "Payment memo",
                "70.00",
                "Paridad parcial",
            ] {
                assert!(text.contains(expected), "missing {expected:?}: {text}");
            }
        }
    }
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn supports_the_manual_subtotal_choices_and_rejects_invalid_selections() {
    let fixture = fixture();
    let output = run(
        &fixture,
        ["001", "002"],
        "area-anexo",
        "principal",
        "2024-02-01",
        "2024-02-28",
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
    let account = field("account");
    let annex = field("annex");
    let subtotals: Vec<_> = rows.iter().filter(|row| &row[kind] == "subtotal").collect();
    assert_eq!(subtotals.len(), 2);
    assert!(subtotals.iter().all(|row| &row[account] == ""));
    assert!(subtotals.iter().any(|row| &row[annex] == "A1"));
    assert!(subtotals.iter().any(|row| &row[annex] == "A2"));

    let output = run(
        &fixture,
        ["001", "002"],
        "area-cuenta",
        "movimientos",
        "2024-02-01",
        "2024-02-28",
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
    let account = field("account");
    let annex = field("annex");
    let principal = field("principal_glosa");
    let movement = field("movement_glosa");
    let subtotals: Vec<_> = rows.iter().filter(|row| &row[kind] == "subtotal").collect();
    assert_eq!(subtotals.len(), 2);
    assert!(
        subtotals
            .iter()
            .all(|row| &row[account] == "120101" && &row[annex] == "")
    );
    let movements: Vec<_> = rows.iter().filter(|row| &row[kind] == "movement").collect();
    assert!(movements.iter().all(|row| &row[principal] == ""));
    assert!(movements.iter().any(|row| &row[movement] == "Payment memo"));

    let invalid_subtotal = run(
        &fixture,
        ["001", "002"],
        "invalid",
        "ambas",
        "2024-02-01",
        "2024-02-28",
    );
    assert!(!invalid_subtotal.status.success());
    assert!(String::from_utf8_lossy(&invalid_subtotal.stderr).contains("subtotal must be"));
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
