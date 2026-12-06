use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-automatic-accounts-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn imports_registration_mode_and_emits_only_automatic_accounts_in_range() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
    let legacy = dir.join("CPL.csv");
    let accounts = dir.join("accounts.csv");
    fs::write(
        &legacy,
        "_deleted,PCUENTA,PDESCRI,PVTIPCTA,PVREGCTA\nfalse,11000,Manual account,A,M\nfalse,12000,Automatic account,P,A\nfalse,23000,Outside range,O,A\ntrue,12500,Deleted account,P,A\nfalse,15000,Blank mode,P,\n",
    )
    .unwrap();

    let imported = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["import-accounts"])
        .arg(&legacy)
        .output()
        .unwrap();
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut imported_csv = csv::Reader::from_reader(imported.stdout.as_slice());
    let headers = imported_csv.headers().unwrap().clone();
    let mode = headers
        .iter()
        .position(|header| header == "registration_mode")
        .unwrap();
    assert!(!headers.iter().any(|header| header == "legacy_PVREGCTA"));
    let rows: Vec<_> = imported_csv.records().map(Result::unwrap).collect();
    assert_eq!(&rows[1][mode], "A");
    assert_eq!(&rows[3][mode], "");
    fs::write(&accounts, imported.stdout).unwrap();

    let emitted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "automaticas"])
        .arg(&accounts)
        .args(["11999", "13000"])
        .output()
        .unwrap();
    assert!(
        emitted.status.success(),
        "{}",
        String::from_utf8_lossy(&emitted.stderr)
    );
    assert_eq!(
        String::from_utf8(emitted.stdout).unwrap(),
        "code,name,type\n12000,Automatic account,P\n"
    );

    fs::remove_dir_all(dir).unwrap();
}
