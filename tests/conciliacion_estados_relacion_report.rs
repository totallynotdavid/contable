use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
    "022,Cuenta dólares,Banco Dos,000456,US,002,1,,10402\n",
    "033,Otra cuenta soles,Banco Tres,000789,MN,002,1,,10403\n",
);
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,\n",
    "011,000201,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,\n",
    "022,000101,2025-01-01,2025-01-31,2025-01-31,100.00,120.00,\n",
    "033,000101,2025-01-01,2025-01-31,2025-01-31,10.00,20.00,\n",
    "033,000301,2025-03-01,2025-03-31,2025-03-31,30.00,40.00,\n",
);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-estados-relacion-report-{}-{}",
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
            "range-start=000101",
        ])
        .args([
            "--input",
            "range-end=000201",
            "--input",
            "date-start=2025-01-01",
        ])
        .args(["--input", "date-end=2025-02-28", "--input", "currency=MN"])
        .arg(format!(
            "{}/reports/relacion-estados-cuenta.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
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
fn compiles_a_filtered_statement_relation_to_a_typst_pdf() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let banks = dir.join("bank-accounts.csv");
    let statements = dir.join("statements.csv");
    let data = dir.join("statement-relation.csv");
    let pdf = dir.join("statement-relation.pdf");
    fs::write(&banks, BANKS).unwrap();
    fs::write(&statements, STATEMENTS).unwrap();
    let relation = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "estados",
            "relacion",
            banks.to_str().unwrap(),
            statements.to_str().unwrap(),
            "numero",
            "000101",
            "000201",
            "2025-01-01",
            "2025-02-28",
            "MN",
        ])
        .output()
        .unwrap();
    assert!(
        relation.status.success(),
        "{}",
        String::from_utf8_lossy(&relation.stderr)
    );
    fs::write(&data, relation.stdout).unwrap();
    let result = compile(&data, &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        let text = pdf_text(&pdf);
        for expected in [
            "Relación de estados de cuenta",
            "Número de estado: 000101",
            "Moneda: MN",
            "2025-01-01",
            "2025-02-28",
            "011",
            "033",
            "80.00",
            "90.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
        assert!(!text.contains("022"));
    }

    fs::write(
        &data,
        "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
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

    let malformed = dir.join("malformed.csv");
    fs::write(
        &malformed,
        concat!(
            "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,MN,2025-01-01,2025-01-31,2025-01-31,bad,70.00,\n",
        ),
    )
    .unwrap();
    let invalid = compile(&malformed, &pdf);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid amount"));
    fs::remove_dir_all(dir).unwrap();
}
