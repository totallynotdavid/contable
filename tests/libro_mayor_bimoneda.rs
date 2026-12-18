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
        .is_ok_and(|output| output.status.success())
}

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-libro-mayor-bimoneda-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn emit(directory: &Path, states: &Path, print_date: &str, report_date: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["libro-mayor-bimoneda"])
        .arg(directory.join("journal.csv"))
        .arg(directory.join("accounts.csv"))
        .arg(states)
        .args(["101", "201", "principal", print_date, report_date])
        .output()
        .unwrap()
}

#[test]
fn emits_and_renders_mn_and_us_balances_through_the_cli() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping Typst output check: typst is not installed");
        return;
    }
    if !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF text check: pdftotext is not installed");
        return;
    }
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let states = directory.join("states.csv");
    let report = directory.join("ledger.csv");
    let pdf = directory.join("ledger.pdf");
    fs::write(
        &accounts,
        "code,name,type\n101,Caja y bancos,A\n201,Proveedores,P\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo,exchange_rate\n",
            "2024-01-15,00,000001,MN,101,D,100.00,Cobro,3.700000\n",
            "2024-01-15,00,000001,MN,201,H,100.00,Cuenta por pagar,3.700000\n",
            "2024-01-15,00,000001,US,101,D,25.00,Collection,\n",
            "2024-01-15,00,000001,US,201,H,25.00,Payable,\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,exchange_rate\n",
            "2024-01-15,00,000001,P,,Cobro de cliente,3.710000\n",
        ),
    )
    .unwrap();

    let output = emit(&directory, &states, "S", "2024-01-31");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(&report, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers.iter().position(|value| value == "account").unwrap();
    let transaction_currency = headers
        .iter()
        .position(|value| value == "currency")
        .unwrap();
    let exchange_rate = headers
        .iter()
        .position(|value| value == "exchange_rate")
        .unwrap();
    let record_type = headers
        .iter()
        .position(|value| value == "record_type")
        .unwrap();
    let mn_debit = headers
        .iter()
        .position(|value| value == "mn_debit")
        .unwrap();
    let mn_balance = headers
        .iter()
        .position(|value| value == "mn_balance")
        .unwrap();
    let us_debit = headers
        .iter()
        .position(|value| value == "us_debit")
        .unwrap();
    let us_balance = headers
        .iter()
        .position(|value| value == "us_balance")
        .unwrap();
    let rows = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| row.get(record_type) == Some("movement") && row.get(account) == Some("101"))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(transaction_currency), Some("MN"));
    assert_eq!(rows[0].get(exchange_rate), Some("3.700000"));
    assert_eq!(rows[1].get(transaction_currency), Some("US"));
    assert_eq!(rows[1].get(exchange_rate), Some("3.710000"));
    assert_eq!(rows[0].get(mn_debit), Some("100.00"));
    assert_eq!(rows[0].get(mn_balance), Some("100.00"));
    assert_eq!(rows[0].get(us_balance), Some("0.00"));
    assert_eq!(rows[1].get(us_debit), Some("25.00"));
    assert_eq!(rows[1].get(mn_balance), Some("100.00"));
    assert_eq!(rows[1].get(us_balance), Some("25.00"));

    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report.display()))
        .arg("--input")
        .arg("company=Example Company")
        .arg(format!(
            "{}/reports/libro-mayor-bimoneda.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
        "Libro Mayor Bimoneda",
        "Caja y bancos",
        "3.700000",
        "Cobro de cliente",
        "Paridad parcial",
        "100.00",
        "25.00",
        "TOTAL GENERAL",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn movement_glosa_does_not_require_the_state_catalog() {
    let directory = workdir();
    fs::write(
        directory.join("accounts.csv"),
        "code,name,type\n101,Caja y bancos,A\n201,Proveedores,P\n",
    )
    .unwrap();
    fs::write(
        directory.join("journal.csv"),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2024-01-15,00,000001,MN,101,D,1.00,Cobro\n",
            "2024-01-15,00,000001,MN,201,H,1.00,Contrapartida\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["libro-mayor-bimoneda"])
        .arg(directory.join("journal.csv"))
        .arg(directory.join("accounts.csv"))
        .args(["-", "101", "201", "movimientos", "N", "-"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8(output.stdout).unwrap().contains("Cobro"));
    fs::remove_dir_all(directory).unwrap();
}
