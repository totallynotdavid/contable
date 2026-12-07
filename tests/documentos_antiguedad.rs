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
    "94,RVEN,\"030,060,090\"\n",
    "94,RPVE,\"030,060,090\"\n",
);
const ACCOUNTS: &str = concat!(
    "code,name,type,balance_level,annex_type,reference_annex_type,",
    "requires_document_reference,requires_due_date,",
    "requires_document_reference_2,reference_currency,bank_reconciliation\n",
    "120101,Receivables,A,3,C,,S,S,N,,N\n",
    "120102,Receivables without due date,A,3,C,,S,N,N,,N\n",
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
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,\n",
    "2024-03-31,00,000002,MN,120101,D,20.00,A2,FA,INV-2,2024-03-31,2024-03-31\n",
    "2024-03-31,00,000002,MN,201,H,20.00,,,,,\n",
    "2024-01-11,00,000003,MN,120102,D,30.00,A1,FA,INV-3,2024-01-11,\n",
    "2024-01-11,00,000003,MN,201,H,30.00,,,,,\n",
    "2024-01-15,00,000004,MN,421101,H,50.00,P1,FA,BILL-1,2024-01-15,2024-05-01\n",
    "2024-01-15,00,000004,MN,201,D,50.00,,,,,\n",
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
        "contable-documentos-antiguedad-{}-{}",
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
            "2024-03-31,00,000002,P,\n",
            "2024-01-11,00,000003,P,\n",
            "2024-01-15,00,000004,P,\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(&fixture.table94, TABLE94).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(&fixture.document_types, DOCUMENT_TYPES).unwrap();
    for voucher in ["000001", "000002", "000003", "000004"] {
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

fn run(fixture: &Fixture, portfolio: &str, selection: &str) -> Output {
    run_with(fixture, portfolio, selection, "-", "-", "nombre", "resumen")
}

fn run_with(
    fixture: &Fixture,
    portfolio: &str,
    selection: &str,
    annex_start: &str,
    annex_end: &str,
    order: &str,
    summary: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["documentos", "antiguedad"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.table94)
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .args([
            "2024-03-31",
            portfolio,
            "MN",
            selection,
            annex_start,
            annex_end,
            order,
            summary,
            "-",
        ])
        .output()
        .unwrap()
}

#[test]
fn applies_inclusive_annex_bounds_to_the_selected_portfolio() {
    let fixture = fixture();
    let output = run_with(&fixture, "cobrar", "ambos", "A2", "A2", "cuenta", "detalle");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert!(csv.contains("INV-2"));
    assert!(!csv.contains("INV-1"));
    assert!(!csv.contains("summary"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn classifies_documents_by_table_94_ranges_and_emits_annex_summaries() {
    let fixture = fixture();
    let output = run(&fixture, "cobrar", "ambos");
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
    let annex = field("annex");
    let number = field("document_number");
    let aging = field("aging");
    let days = field("due_days");
    let bucket = field("bucket");
    let detail: Vec<_> = rows.iter().filter(|row| &row[kind] == "detail").collect();
    assert_eq!(detail.len(), 3);
    assert_eq!(&detail[0][annex], "A2");
    assert_eq!(&detail[0][number], "INV-2");
    assert_eq!(&detail[0][aging], "por_vencer");
    assert_eq!(&detail[0][days], "0");
    assert_eq!(&detail[0][bucket], "0-30 dias por vencer");
    assert_eq!(&detail[1][annex], "A1");
    assert_eq!(&detail[1][number], "INV-1");
    assert_eq!(&detail[1][aging], "vencido");
    assert_eq!(&detail[1][days], "50");
    assert_eq!(&detail[1][bucket], "31-60 dias vencidos");
    assert_eq!(&detail[2][number], "INV-3");
    assert_eq!(&detail[2][aging], "sin_vencimiento");
    assert_eq!(&detail[2][bucket], "Sin vencimiento");
    assert_eq!(rows.iter().filter(|row| &row[kind] == "summary").count(), 3);
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn uses_the_payable_portfolio_and_rejects_invalid_table_94_ranges() {
    let fixture = fixture();
    let output = run(&fixture, "pagar", "por-vencer");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    assert!(csv.contains("detail,partial,pagar,MN,2024-03-31,por-vencer,P,P1"));
    assert!(csv.contains("31-60 dias por vencer"));
    assert!(!csv.contains("A1"));

    fs::write(
        &fixture.table94,
        TABLE94.replace("030,060,090", "060,030,090"),
    )
    .unwrap();
    let output = run(&fixture, "cobrar", "ambos");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("strictly increasing"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_the_typst_ageing_report() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture, "cobrar", "ambos");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = fixture.directory.join("aging.csv");
    let pdf = fixture.directory.join("aging.pdf");
    fs::write(&data, output.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("cutoff=2024-03-31")
        .arg(format!(
            "{}/reports/documentos-antiguedad.typ",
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
        "Reporte de antigüedad de deuda",
        "Cuentas por cobrar",
        "Alpha Customer",
        "INV-1",
        "31-60 dias vencidos",
        "Resumen por anexo",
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
