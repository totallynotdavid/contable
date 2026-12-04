use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn maintains_closing_rules_against_the_chart() {
    let dir = std::env::temp_dir().join(format!(
        "contable-cierre-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("closing.csv");
    let accounts = dir.join("accounts.csv");
    let original = "sequence,rule,description,voucher,operation,account,target_account\n";
    fs::write(&path, original).unwrap();
    fs::write(
        &accounts,
        "code,name,type\n701101,Venta principal,V\n701102,Venta secundaria,V\n801101,Resultado,P\n999999,Título,X\n",
    )
    .unwrap();

    let add = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["asientos-cierre", "agregar"])
            .arg(&path)
            .arg(&accounts)
            .args(args)
            .output()
            .unwrap()
    };
    let first = add(&["002", "01", "Omitir venta", "002", "X", "701102", "-"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    fs::write(&path, first.stdout).unwrap();

    let transfer = add(&["001", "01", "Cerrar ventas", "001", "T", "70X", "801101"]);
    assert!(
        transfer.status.success(),
        "{}",
        String::from_utf8_lossy(&transfer.stderr)
    );
    fs::write(&path, transfer.stdout).unwrap();
    let second_rule = add(&["001", "02", "Cerrar ventas", "001", "T", "701102", "801101"]);
    assert!(second_rule.status.success());
    fs::write(&path, &second_rule.stdout).unwrap();

    let modify_input = fs::read(&path).unwrap();
    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "modificar"])
        .arg(&path)
        .arg(&accounts)
        .args([
            "3",
            "002",
            "01",
            "Omitir venta ajustada",
            "002",
            "S",
            "701102",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert_eq!(fs::read(&path).unwrap(), modify_input);
    fs::write(&path, &modified.stdout).unwrap();

    let list_input = fs::read(&path).unwrap();
    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "listar"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(listed.status.success());
    assert_eq!(fs::read(&path).unwrap(), list_input);
    let listed = String::from_utf8(listed.stdout).unwrap();
    assert!(listed.contains("001,01,Cerrar ventas,001,T,70X,801101,1"));
    assert!(listed.contains("001,02,Cerrar ventas,001,T,701102,801101,2"));
    assert!(listed.contains("002,01,Omitir venta ajustada,002,S,701102,,3"));

    let filtered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "listar"])
        .arg(&path)
        .arg("801101")
        .output()
        .unwrap();
    let filtered = String::from_utf8(filtered.stdout).unwrap();
    assert!(filtered.contains("001,01,Cerrar ventas,001,T,70X,801101,1"));
    assert!(filtered.contains("001,02,Cerrar ventas,001,T,701102,801101,2"));
    assert!(!filtered.contains("Omitir venta ajustada"));

    let invalid_target = add(&["003", "01", "Cuenta título", "003", "T", "701101", "999999"]);
    assert!(!invalid_target.status.success());
    assert!(String::from_utf8_lossy(&invalid_target.stderr).contains("title account"));
    assert!(invalid_target.stdout.is_empty());
    let unknown_pattern = add(&["003", "01", "Sin cuentas", "003", "S", "99X", "-"]);
    assert!(!unknown_pattern.status.success());
    assert!(String::from_utf8_lossy(&unknown_pattern.stderr).contains("no posting accounts"));
    let inconsistent = add(&["001", "03", "Otra glosa", "001", "T", "701101", "801101"]);
    assert!(!inconsistent.status.success());
    assert!(String::from_utf8_lossy(&inconsistent.stderr).contains("inconsistent description"));
    let mixed_operations = add(&["001", "03", "Cerrar ventas", "001", "S", "701101", "-"]);
    assert!(!mixed_operations.status.success());
    assert!(String::from_utf8_lossy(&mixed_operations.stderr).contains("inconsistent description"));
    let duplicate = add(&["001", "01", "Cerrar ventas", "001", "T", "701101", "801101"]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate closing rule"));

    let delete_input = fs::read(&path).unwrap();
    let delete = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "eliminar"])
        .arg(&path)
        .arg("1")
        .output()
        .unwrap();
    assert!(delete.status.success());
    assert_eq!(fs::read(&path).unwrap(), delete_input);
    assert_eq!(
        String::from_utf8(delete.stdout).unwrap(),
        "sequence,rule,description,voucher,operation,account,target_account\n001,02,Cerrar ventas,001,T,701102,801101\n002,01,Omitir venta ajustada,002,S,701102,\n"
    );
    let missing_row = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-cierre", "eliminar"])
        .arg(&path)
        .arg("4")
        .output()
        .unwrap();
    assert!(!missing_row.status.success());
    fs::remove_dir_all(dir).unwrap();
}
