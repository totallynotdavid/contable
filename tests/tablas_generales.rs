use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn emits_selected_and_all_active_general_table_rows_and_renders_them() {
    let dir = std::env::temp_dir().join(format!(
        "contable-general-tables-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("CTG.csv");
    fs::write(
        &source,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,02,01,Compras\nfalse,26,01,Administración                                  009\ntrue,02,02,Deleted\nfalse,02,03,Diario\n",
    )
    .unwrap();

    let selected = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["tablas-generales", "emitir"])
        .arg(&source)
        .arg("02")
        .output()
        .unwrap();
    assert!(
        selected.status.success(),
        "{}",
        String::from_utf8_lossy(&selected.stderr)
    );
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        "table,code,name\n02,01,Compras\n02,03,Diario\n"
    );

    let all = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["tablas-generales", "emitir"])
        .arg(&source)
        .output()
        .unwrap();
    assert!(all.status.success());
    let data = dir.join("all.csv");
    let pdf = dir.join("general-tables.pdf");
    fs::write(&data, all.stdout).unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/tablas-generales.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("Compras") && text.contains("Administración 009") && text.contains("Diario")
    );
    assert!(!text.contains("Deleted"));
    assert!(text.contains("Trabajo parcial"));
    fs::remove_dir_all(dir).unwrap();
}
