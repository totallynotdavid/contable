use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn renders_selected_live_accounts() {
    let dir = std::env::temp_dir().join(format!(
        "contable-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let data = dir.join("accounts.csv");
    let pdf = dir.join("report.pdf");
    fs::write(&data, "_deleted,PCUENTA,PDESCRI\nfalse,101,Caja\ntrue,102,Deleted\nfalse,103,Bancos\nfalse,200,Outside\n").unwrap();
    let template = format!("{}/reports/plan-de-cuentas.typ", env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "start=101", "--input", "end=103"])
        .arg(template)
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
    assert!(text.contains("Caja") && text.contains("Bancos"));
    assert!(!text.contains("Deleted") && !text.contains("Outside"));
    fs::write(&data, "code,name\n101,Caja\n103,Bancos\n200,Outside\n").unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "start=101", "--input", "end=103"])
        .arg(format!(
            "{}/reports/plan-de-cuentas.typ",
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
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("Caja") && text.contains("Bancos") && !text.contains("Outside"));
    fs::remove_dir_all(dir).unwrap();
}
