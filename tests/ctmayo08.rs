use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctmayo08-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn emit(dir: &Path, period_start: &str, period_end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo08"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args([
            "-",
            "MN",
            "101",
            "101",
            period_start,
            period_end,
            "movimientos",
            "N",
            "-",
        ])
        .output()
        .unwrap()
}

#[test]
fn preserves_debit_and_credit_without_opening_or_net_balance() {
    let dir = temp_dir();
    fs::write(
        dir.join("accounts.csv"),
        "code,name,type\n101,Caja y bancos,A\n201,Proveedores,P\n",
    )
    .unwrap();
    fs::write(
        dir.join("journal.csv"),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2024-12-15,00,000001,MN,101,D,50.00,Apertura\n",
            "2024-12-15,00,000001,MN,201,H,50.00,Apertura\n",
            "2025-01-15,01,000002,MN,101,D,10.00,Cobro enero\n",
            "2025-01-15,01,000002,MN,201,H,10.00,Ingreso enero\n",
            "2025-02-15,01,000003,MN,101,H,4.00,Abono febrero\n",
            "2025-02-15,01,000003,MN,201,D,4.00,Abono febrero\n",
            "2025-02-16,01,000004,US,101,D,7.00,Cobro febrero US\n",
            "2025-02-16,01,000004,US,201,H,7.00,Ingreso febrero US\n",
            "2025-03-15,01,000005,MN,101,D,90.00,Cobro marzo\n",
            "2025-03-15,01,000005,MN,201,H,90.00,Ingreso marzo\n",
        ),
    )
    .unwrap();

    let output = emit(&dir, "2025-01", "2025-02");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = dir.join("ctmayo08.csv");
    fs::write(&csv_path, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    assert!(!headers.iter().any(|header| header == "balance"));
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = field("record_type");
    let account = field("account");
    let date = field("date");
    let currency = field("currency");
    let debit = field("debit");
    let credit = field("credit");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let movements = rows
        .iter()
        .filter(|row| row.get(kind) == Some("movement"))
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 2);
    assert!(movements.iter().all(|row| row.get(currency) == Some("MN")));
    assert!(movements.iter().all(|row| row.get(account) == Some("101")));
    assert!(movements.iter().all(|row| {
        row.get(date)
            .is_some_and(|date| date.starts_with("2025-01") || date.starts_with("2025-02"))
    }));
    assert!(
        !rows
            .iter()
            .any(|row| row.get(kind) == Some("opening_balance"))
    );

    let cash_january = movements
        .iter()
        .find(|row| row.get(account) == Some("101") && row.get(date) == Some("2025-01-15"))
        .unwrap();
    assert_eq!(cash_january.get(debit), Some("10.00"));
    assert_eq!(cash_january.get(credit), Some("0.00"));
    let cash_february = movements
        .iter()
        .find(|row| row.get(account) == Some("101") && row.get(date) == Some("2025-02-15"))
        .unwrap();
    assert_eq!(cash_february.get(debit), Some("0.00"));
    assert_eq!(cash_february.get(credit), Some("4.00"));

    let cash_total = rows
        .iter()
        .find(|row| row.get(kind) == Some("account_total") && row.get(account) == Some("101"))
        .unwrap();
    assert_eq!(cash_total.get(debit), Some("10.00"));
    assert_eq!(cash_total.get(credit), Some("4.00"));
    let general_total = rows
        .iter()
        .find(|row| row.get(kind) == Some("general_total"))
        .unwrap();
    assert_eq!(general_total.get(debit), Some("10.00"));
    assert_eq!(general_total.get(credit), Some("4.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctmayo08.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(dir.join("ctmayo08.pdf"))
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_or_reversed_month_ranges() {
    let dir = temp_dir();
    let invalid = emit(&dir, "2025-13", "2025-02");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("YYYY-MM"));
    let reversed = emit(&dir, "2025-03", "2025-02");
    assert!(!reversed.status.success());
    assert!(String::from_utf8_lossy(&reversed.stderr).contains("ordered"));
    fs::remove_dir_all(dir).unwrap();
}
