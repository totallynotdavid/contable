use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctmayo01-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn emit(command: &str, dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg(command)
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args(["-", "101", "201", "movimientos", "N", "-"])
        .output()
        .unwrap()
}

#[test]
fn sql_legacy_command_emits_the_shared_bimonetary_workpaper() {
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
            "2025-03-12,01,000123,MN,101,D,125.00,Cobro\n",
            "2025-03-12,01,000123,MN,201,H,125.00,Contrapartida\n",
        ),
    )
    .unwrap();

    let native = emit("libro-mayor-bimoneda", &dir);
    assert!(
        native.status.success(),
        "{}",
        String::from_utf8_lossy(&native.stderr)
    );
    let legacy = emit("ctmayo01", &dir);
    assert!(
        legacy.status.success(),
        "{}",
        String::from_utf8_lossy(&legacy.stderr)
    );
    assert_eq!(legacy.stdout, native.stdout);
    let output = String::from_utf8(legacy.stdout).unwrap();
    assert!(output.contains("MN"));
    assert!(output.contains("us_debit"));
    assert!(output.contains("partial"));
    fs::remove_dir_all(dir).unwrap();
}
