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
    "120101,Receivables A,A,3,C,,S,S,N,,N\n",
    "120102,Receivables B,A,3,C,,S,N,N,,N\n",
    "421101,Payables,P,3,P,,S,S,N,,N\n",
    "201,Offset,P,,,,N,N,N,,N\n",
);

const JOURNAL: &str = concat!(
    "date,subjournal,voucher,currency,account,side,amount,annex,document_type,",
    "document_number,document_date,due_date\n",
    "2024-01-10,00,000001,MN,120101,D,100.00,A1,FA,INV-1,2024-01-10,2024-02-10\n",
    "2024-01-10,00,000001,MN,201,H,100.00,,,,,\n",
    "2024-01-11,00,000002,MN,120101,D,50.00,A1,FA,INV-2,2024-01-11,2024-01-30\n",
    "2024-01-11,00,000002,MN,201,H,50.00,,,,,\n",
    "2024-01-12,00,000003,MN,120102,D,25.00,A2,FA,INV-3,2024-01-12,\n",
    "2024-01-12,00,000003,MN,201,H,25.00,,,,,\n",
    "2024-01-15,00,000004,MN,421101,H,80.00,P1,FA,BILL-1,2024-01-15,2024-02-01\n",
    "2024-01-15,00,000004,MN,201,D,80.00,,,,,\n",
    "2024-03-01,00,000005,MN,120101,D,20.00,A2,FA,INV-5,2024-03-01,2024-04-30\n",
    "2024-03-01,00,000005,MN,201,H,20.00,,,,,\n",
);

const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "C,A1,Alpha Customer,,20100000001,MN,V\n",
    "C,A2,Beta Customer,,20100000002,MN,V\n",
    "P,P1,Vendor One,,20100000003,MN,V\n",
);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    table94: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctvenc02-{}-{}",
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
            "2024-01-11,00,000002,P,\n",
            "2024-01-12,00,000003,P,\n",
            "2024-01-15,00,000004,P,\n",
            "2024-03-01,00,000005,P,\n",
        ),
    )
    .unwrap();
    fs::write(&fixture.journal, JOURNAL).unwrap();
    fs::write(&fixture.accounts, ACCOUNTS).unwrap();
    fs::write(
        &fixture.table94,
        "table,code,name\n94,COB01,120101\n94,COB02,120102\n",
    )
    .unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fs::write(
        &fixture.document_types,
        "table,code,name,side\n06,FA,Factura,\n",
    )
    .unwrap();
    for voucher in ["000001", "000002", "000003", "000004", "000005"] {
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
    period: &str,
    display: &str,
    group_by: &str,
    start: &str,
    end: &str,
    ranges: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctvenc02"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.table94)
        .arg(&fixture.annexes)
        .arg(&fixture.document_types)
        .args([
            "2024-03-31",
            "MN",
            period,
            display,
            group_by,
            start,
            end,
            ranges,
        ])
        .output()
        .unwrap()
}

#[test]
fn emits_monthly_overdue_bands_for_receivables_and_keeps_undated_debt_visible() {
    let fixture = fixture();
    let output = run(&fixture, "mensual", "detalle", "cliente", "-", "-", "-");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = field("record_type");
    let document = field("document_number");
    let bucket = field("bucket");
    let days = field("overdue_days");
    let detail: Vec<_> = rows
        .iter()
        .filter(|row| &row[record_type] == "detail")
        .collect();
    assert_eq!(detail.len(), 3);
    assert_eq!(&detail[0][document], "INV-1");
    assert_eq!(&detail[0][days], "50");
    assert_eq!(&detail[0][bucket], "31-60 dias vencidos");
    assert_eq!(&detail[1][document], "INV-2");
    assert_eq!(&detail[1][bucket], "61-90 dias vencidos");
    assert_eq!(&detail[2][document], "INV-3");
    assert_eq!(&detail[2][bucket], "sin vencimiento");
    assert!(!csv.contains("BILL-1"));
    assert!(!csv.contains("INV-5"));
    assert_eq!(
        rows.iter()
            .filter(|row| &row[record_type] == "summary")
            .count(),
        0
    );
    assert_eq!(
        rows.iter()
            .filter(|row| &row[record_type] == "grand_total")
            .count(),
        1
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn supports_custom_quarterly_bands_and_summary_by_client() {
    let fixture = fixture();
    let output = run(
        &fixture,
        "trimestral",
        "resumen",
        "cliente",
        "A1",
        "A1",
        "45,90,135,180",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let field = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = field("record_type");
    let summaries: Vec<_> = rows
        .iter()
        .filter(|row| &row[record_type] == "summary")
        .collect();
    assert_eq!(summaries.len(), 1);
    assert_eq!(&summaries[0][field("annex")], "A1");
    assert_eq!(&summaries[0][field("annex_name")], "Alpha Customer");
    assert_eq!(&summaries[0][field("bucket")], "46-90 dias vencidos");
    assert_eq!(&summaries[0][field("balance")], "150.00");
    assert_eq!(&rows[0][field("day_ranges")], "45,90,135,180");
    assert_eq!(
        rows.iter()
            .filter(|row| &row[record_type] == "grand_total")
            .count(),
        1
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_invalid_ranges_and_groups_annual_output_by_due_month() {
    let fixture = fixture();
    let output = run(
        &fixture,
        "mensual",
        "detalle",
        "cliente",
        "-",
        "-",
        "90,60,120,150",
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("strictly increasing"));

    let output = run(&fixture, "anual", "detalle", "cuenta", "-", "-", "-");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let annual = String::from_utf8(output.stdout).unwrap();
    assert!(annual.contains("01 Enero vencidos"));
    assert!(annual.contains("02 Febrero vencidos"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn compiles_the_typst_debt_aging_report() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst report check: typst and pdftotext are required");
        return;
    }
    let fixture = fixture();
    let output = run(&fixture, "mensual", "detalle", "cliente", "-", "-", "-");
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
        .arg(format!(
            "{}/reports/ctvenc02.typ",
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
        "Antigüedad de deuda · CTVENC02",
        "Alpha Customer",
        "INV-1",
        "31-60 dias vencidos",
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
