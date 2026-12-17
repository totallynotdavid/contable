use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn checks_vouchers_with_exact_decimal_totals() {
    let dir = std::env::temp_dir().join(format!(
        "contable-vouchers-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let details = dir.join("details.csv");
    fs::write(
        &accounts,
        "_deleted,PCUENTA\nfalse,101\nfalse,201\ntrue,999\n",
    )
    .unwrap();
    let header = "_deleted,DSUBDIA,DCOMPRO,DCODMON,DCUENTA,DDH,DIMPORT\n";
    fs::write(&details, format!("{header}false,01,000001,01,101,D,0.10\nfalse,01,000001,01,101,+,0.20\nfalse,01,000001,01,201,-,0.30\ntrue,01,000001,01,999,D,1.00\n")).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("check-vouchers")
            .arg(&details)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("01,000001,01,0.30,0.30,0.00")
    );
    let summarize = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("account-totals")
            .arg(&details)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let totals = summarize();
    assert!(
        totals.status.success(),
        "{}",
        String::from_utf8_lossy(&totals.stderr)
    );
    let totals = String::from_utf8(totals.stdout).unwrap();
    assert!(totals.contains("101,01,0.30,0.00,0.30"));
    assert!(totals.contains("201,01,0.00,0.30,-0.30"));
    fs::write(
        &details,
        format!("{header}false,01,000001,01,101,D,0.10\nfalse,01,000001,02,201,H,0.10\n"),
    )
    .unwrap();
    let result = summarize();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unbalanced voucher")
    );
    let result = run();
    assert_eq!(result.status.code(), Some(1));
    let output = String::from_utf8(result.stdout).unwrap();
    assert!(output.contains("01,000001,01,0.10,0.00,0.10"));
    assert!(output.contains("01,000001,02,0.00,0.10,-0.10"));
    fs::write(&details, format!("{header}false,01,000001,01,999,D,1.00\n")).unwrap();
    let result = run();
    assert_eq!(result.status.code(), Some(2));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unknown account 999")
    );
    fs::write(&details, format!("{header}false,01,000001,01,101,X,1.00\n")).unwrap();
    let result = run();
    assert_eq!(result.status.code(), Some(2));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("invalid debit/credit side")
    );
    fs::remove_dir_all(dir).unwrap();
}
