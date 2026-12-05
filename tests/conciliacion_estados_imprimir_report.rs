use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
);
const DOCUMENT_TYPES: &str = concat!(
    "table,code,name,side\n",
    "15,CH,Cheque,H\n",
    "15,EN,Depósito,D\n",
);
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000001,2024-12-31,2024-12-31,2024-12-31,,,1000.00\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,50.25,300.00,\n",
);
const MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque,CH,1234,50.25\n",
    "011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00\n",
);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-estados-imprimir-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args([
            "--input",
            "selection=numero",
            "--input",
            "range-start=000001",
        ])
        .args([
            "--input",
            "range-end=000101",
            "--input",
            "date-start=2024-12-31",
        ])
        .args(["--input", "date-end=2025-01-31"])
        .args([
            format!(
                "{}/reports/impresion-estados.typ",
                env!("CARGO_MANIFEST_DIR")
            ),
            pdf.display().to_string(),
        ])
        .output()
        .unwrap()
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

#[test]
fn compiles_statement_headers_and_movement_details_to_typst() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let banks = dir.join("bank-accounts.csv");
    let types = dir.join("document-types.csv");
    let statements = dir.join("statements.csv");
    let movements = dir.join("movements.csv");
    let data = dir.join("statement-detail.csv");
    let pdf = dir.join("statement-detail.pdf");
    fs::write(&banks, BANKS).unwrap();
    fs::write(&types, DOCUMENT_TYPES).unwrap();
    fs::write(&statements, STATEMENTS).unwrap();
    fs::write(&movements, MOVEMENTS).unwrap();
    let detail = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "estados",
            "imprimir",
            banks.to_str().unwrap(),
            types.to_str().unwrap(),
            statements.to_str().unwrap(),
            movements.to_str().unwrap(),
            "numero",
            "000001",
            "000101",
            "2024-12-31",
            "2025-01-31",
        ])
        .output()
        .unwrap();
    assert!(
        detail.status.success(),
        "{}",
        String::from_utf8_lossy(&detail.stderr)
    );
    fs::write(&data, detail.stdout).unwrap();
    let compiled = compile(&data, &pdf);
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = pdf_text(&pdf);
        for expected in [
            "Impresión de estados de cuenta",
            "Banco 011",
            "Saldo inicial: 1000.00",
            "Ítem 1",
            "2025-01-03",
            "Cheque",
            "1234",
            "50.25",
            "Abonos: 300.00",
            "DEP-1",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
        assert!(!text.contains("\\ Período"));
    }

    fs::write(
        &data,
        "record_type,bank,statement,currency,start_date,end_date,balance_date,opening_balance,charges,credits,item,date,reference,document_type,document_number,side,amount,situation\n",
    )
    .unwrap();
    let empty = compile(&data, &pdf);
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay estados de cuenta"));
    }

    fs::write(
        &data,
        concat!(
            "record_type,bank,statement,currency,start_date,end_date,balance_date,opening_balance,charges,credits,item,date,reference,document_type,document_number,side,amount,situation\n",
            "MOVIMIENTO,011,000101,MN,,,,,,,1,2025-01-03,Cheque,CH,1234,H,bad,P\n",
        ),
    )
    .unwrap();
    let malformed = compile(&data, &pdf);
    assert!(!malformed.status.success());
    assert!(String::from_utf8_lossy(&malformed.stderr).contains("Invalid amount"));
    fs::remove_dir_all(dir).unwrap();
}
