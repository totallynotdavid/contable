use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn imports_accounts_and_checks_a_native_journal() {
    let dir = std::env::temp_dir().join(format!(
        "contable-native-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let old = dir.join("legacy.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    fs::write(
        &old,
        "_deleted,PCUENTA,PDESCRI\nfalse,101,Caja\nfalse,201,Pasivo\ntrue,999,Borrada\n",
    )
    .unwrap();
    let command = |name: &str, paths: &[&std::path::Path]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_contable"));
        c.arg(name).args(paths);
        c.output().unwrap()
    };
    let imported = command("import-accounts", &[&old]);
    assert!(imported.status.success());
    fs::write(&accounts, imported.stdout).unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    fs::write(
        &journal,
        format!(
            "{header}2024-02-29,01,000001,PEN,101,D,100.10\n2024-02-29,01,000001,PEN,201,H,100.10\n"
        ),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = command("journal-totals", &[&journal, &accounts]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("101,PEN,100.10,0.00,100.10"));
    assert!(text.contains("201,PEN,0.00,100.10,-100.10"));
    fs::write(
        &journal,
        format!("{header}2023-02-29,01,000001,PEN,101,D,100.10\n"),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert_eq!(result.status.code(), Some(2));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("invalid date")
    );
    fs::write(
        &journal,
        format!("{header}2024-02-29,01,000001,PEN,101,D,100.10\n"),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert_eq!(result.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}
