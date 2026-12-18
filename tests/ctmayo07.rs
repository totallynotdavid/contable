use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn temp_dir() -> std::path::PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ctmayo07-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("cannot create temp dir {}: {error}", path.display()),
        }
    }
}

fn emit(dir: &Path, period_start: &str, period_end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo07"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args([
            "-",
            "MN",
            "101",
            "201",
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
fn selects_inclusive_months_and_carries_prior_native_movement_as_opening() {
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
            "2025-01-15,01,000002,US,101,D,20.00,Cobro enero US\n",
            "2025-01-15,01,000002,US,201,H,20.00,Ingreso enero US\n",
            "2025-02-15,01,000003,MN,101,H,3.00,Abono febrero\n",
            "2025-02-15,01,000003,MN,201,D,3.00,Abono febrero\n",
            "2025-03-15,01,000004,MN,101,D,99.00,Cobro marzo\n",
            "2025-03-15,01,000004,MN,201,H,99.00,Ingreso marzo\n",
        ),
    )
    .unwrap();

    let output = emit(&dir, "2025-01", "2025-02");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = dir.join("ctmayo07.csv");
    fs::write(&csv_path, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = field("record_type");
    let account = field("account");
    let date = field("date");
    let currency = field("currency");
    let debit = field("debit");
    let credit = field("credit");
    let balance = field("balance");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let account_opening = rows
        .iter()
        .find(|row| row.get(kind) == Some("opening_balance") && row.get(account) == Some("101"))
        .unwrap();
    assert_eq!(account_opening.get(debit), Some("50.00"));
    assert_eq!(account_opening.get(credit), Some("0.00"));

    let movements = rows
        .iter()
        .filter(|row| row.get(kind) == Some("movement"))
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 4);
    assert!(movements.iter().all(|row| row.get(currency) == Some("MN")));
    assert!(movements.iter().all(|row| {
        row.get(date)
            .is_some_and(|date| date.starts_with("2025-01") || date.starts_with("2025-02"))
    }));
    assert!(!movements.iter().any(|row| {
        row.get(date)
            .is_some_and(|date| date.starts_with("2025-03"))
    }));
    let january_cash = movements
        .iter()
        .find(|row| row.get(account) == Some("101") && row.get(date) == Some("2025-01-15"))
        .unwrap();
    assert_eq!(january_cash.get(balance), Some("60.00"));
    let february_cash = movements
        .iter()
        .find(|row| row.get(account) == Some("101") && row.get(date) == Some("2025-02-15"))
        .unwrap();
    assert_eq!(february_cash.get(balance), Some("57.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctmayo07.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(dir.join("ctmayo07.pdf"))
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
