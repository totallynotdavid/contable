use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-conciliacion-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

#[test]
fn imports_active_table_16_categories() {
    let dir = temp_dir();
    let input = dir.join("CTG.csv");
    fs::write(
        &input,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,16,012,Cheques en tránsito\n",
            "false,16,090,Ajustes manuales\n",
            "true,16,999,Eliminado\n",
            "false,06,BA,Transferencia\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "rubros",
            "importar",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "code,name\n012,Cheques en tránsito\n090,Ajustes manuales\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_duplicate_table_16_codes() {
    let dir = temp_dir();
    let input = dir.join("CTG.csv");
    fs::write(
        &input,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,16,012,One\nfalse,16,012,Two\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "rubros",
            "importar",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("duplicate reconciliation category 012")
    );
    fs::remove_dir_all(dir).unwrap();
}
