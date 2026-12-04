use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-balance-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn compile(data: &Path, month: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg(format!(
            "{}/reports/balance-comprobacion.typ",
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
fn renders_balance_rows_and_currencies() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }
    if !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: pdftotext is not installed");
        return;
    }

    let dir = workdir();
    let data = dir.join("balances.csv");
    let pdf = dir.join("balances.pdf");
    fs::write(
        &data,
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,MN,140.00,0.00,140.00,0.00\n",
            "101,Cash,A,US,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,MN,0.00,100.00,0.00,100.00\n",
        ),
    )
    .unwrap();
    let result = compile(&data, "2024-03", &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "Balance de comprobación",
        "Período consolidado: 2024-03",
        "Cash",
        "Liability",
        "MN",
        "US",
        "140.00",
        "100.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_empty_balances_and_rejects_invalid_months() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let dir = workdir();
    let data = dir.join("balances.csv");
    let pdf = dir.join("balances.pdf");
    fs::write(
        &data,
        "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
    )
    .unwrap();
    let result = compile(&data, "2024-03", &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if available("pdftotext", &["-v"]) {
        assert!(pdf_text(&pdf).contains("No hay movimientos"));
    }

    let malformed = compile(&data, "2024-13", &pdf);
    assert!(!malformed.status.success());
    assert!(String::from_utf8_lossy(&malformed.stderr).contains("Invalid month"));
    fs::remove_dir_all(dir).unwrap();
}
