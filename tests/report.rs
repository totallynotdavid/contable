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
    fs::write(
        &data,
        "_deleted,PCUENTA,PDESCRI,PVTIPCTA,PVNIVEL,PVANEXO,PVCENCOS,PVDOCREF,PFORBAL\nfalse,101,Caja,A,1,0,N,N,10\ntrue,102,Deleted,A,1,0,N,N,10\nfalse,103,Bancos,A,2,0,S,S,10\nfalse,200,Outside,P,1,,,N,20\n",
    )
    .unwrap();
    let template = format!("{}/reports/plan-de-cuentas.typ", env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args([
            "--input",
            "start=101",
            "--input",
            "end=103",
            "--input",
            "help=S",
            "--input",
            "spacing=2",
        ])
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
    assert!(text.contains("Ayuda del plan de cuentas") && text.contains("A: activo"));
    assert!(text.contains("Nivel saldo: 1") && text.contains("Anexo: 0"));
    assert!(text.contains("Centro costo: No") && text.contains("Balance: 10"));
    assert!(!text.contains("Deleted") && !text.contains("Outside"));
    fs::write(
        &data,
        "code,name,type,balance_level,annex_type,requires_cost_center,requires_document_reference,balance_sheet_format,debit_destination,credit_destination\n101,Caja,A,2,C,true,true,10,201,401\n103,Bancos,A,1,0,false,false,10,,\n200,Outside,P,1,,false,false,20,,\n",
    )
    .unwrap();
    let result = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args([
            "--input",
            "start=101",
            "--input",
            "end=103",
            "--input",
            "help=N",
            "--input",
            "spacing=1",
        ])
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
    assert!(text.contains("Nivel saldo: 2") && text.contains("Anexo: C"));
    assert!(text.contains("Centro costo: Sí") && text.contains("Doc. ref.: Sí"));
    assert!(text.contains("Cuenta cargo: 201") && text.contains("Cuenta abono: 401"));
    assert!(text.contains("Balance: 10"));
    assert!(!text.contains("Ayuda del plan de cuentas"));
    fs::remove_dir_all(dir).unwrap();
}
