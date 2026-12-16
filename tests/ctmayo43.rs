use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctmayo43-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn emit(dir: &Path, include_order: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo43"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args([
            "-",
            "MN",
            "2025-01",
            "2025-02",
            "movimientos",
            include_order,
            "--fields",
        ])
        .arg(dir.join("fields.csv"))
        .output()
        .unwrap()
}

fn write_dataset(dir: &Path) {
    fs::write(
        dir.join("accounts.csv"),
        concat!(
            "code,name,type\n",
            "101,Caja,A\n",
            "201,Proveedores,P\n",
            "901,Orden deudora,O\n",
            "902,Orden acreedora,O\n",
        ),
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
            "2025-02-15,01,000003,US,101,D,20.00,Cobro febrero US\n",
            "2025-02-15,01,000003,US,201,H,20.00,Ingreso febrero US\n",
            "2025-02-16,01,000004,MN,901,D,4.00,Orden debe\n",
            "2025-02-16,01,000004,MN,902,H,4.00,Orden haber\n",
            "2025-03-15,01,000005,MN,101,D,99.00,Cobro marzo\n",
            "2025-03-15,01,000005,MN,201,H,99.00,Ingreso marzo\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("fields.csv"),
        concat!(
            "position,field\n",
            "1,memo\n",
            "2,account\n",
            "3,date\n",
            "4,debit\n",
            "5,credit\n",
        ),
    )
    .unwrap();
}

#[test]
fn filters_month_currency_and_order_accounts_and_renders_the_selected_fields() {
    let dir = temp_dir();
    write_dataset(&dir);

    let output = emit(&dir, "N");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = dir.join("ctmayo43.csv");
    fs::write(&csv_path, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    assert_eq!(
        headers.iter().skip(7).collect::<Vec<_>>(),
        ["memo", "account", "date", "debit", "credit"]
    );
    assert!(!headers.iter().any(|header| header.contains("balance")));
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].get(field("record_type")), Some("criteria"));
    assert_eq!(records[0].get(field("parity")), Some("partial"));
    assert_eq!(records[0].get(field("currency")), Some("MN"));
    assert_eq!(records[0].get(field("include_order_accounts")), Some("N"));
    assert_eq!(records[0].get(field("glosa")), Some("movimientos"));
    let movements = &records[1..];
    assert!(
        movements
            .iter()
            .all(|row| row.get(field("record_type")) == Some("movement"))
    );
    assert!(
        movements
            .iter()
            .all(|row| row.get(field("currency")) == Some("MN"))
    );
    assert!(movements.iter().all(|row| {
        let date = row.get(field("date")).unwrap();
        date.starts_with("2025-01") || date.starts_with("2025-02")
    }));
    assert!(
        movements
            .iter()
            .all(|row| !matches!(row.get(field("account")), Some("901" | "902")))
    );
    assert_eq!(movements[0].get(field("memo")), Some("Cobro enero"));

    fs::write(
        dir.join("states.csv"),
        concat!(
            "date,subjournal,voucher,description\n",
            "2025-01-15,01,000002,Descripción del comprobante\n",
        ),
    )
    .unwrap();
    let principal = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo43"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .arg(dir.join("states.csv"))
        .args(["MN", "2025-01", "2025-02", "principal", "N", "--fields"])
        .arg(dir.join("fields.csv"))
        .output()
        .unwrap();
    assert!(
        principal.status.success(),
        "{}",
        String::from_utf8_lossy(&principal.stderr)
    );
    let mut reader = csv::Reader::from_reader(principal.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let principal_glosa = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(field("account")) == Some("101"))
        .unwrap();
    assert_eq!(
        principal_glosa.get(field("memo")),
        Some("Descripción del comprobante")
    );

    let included = emit(&dir, "S");
    assert!(
        included.status.success(),
        "{}",
        String::from_utf8_lossy(&included.stderr)
    );
    let mut reader = csv::Reader::from_reader(included.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let accounts = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| row.get(0) == Some("movement"))
        .filter_map(|row| row.get(account).map(str::to_owned))
        .collect::<Vec<_>>();
    assert_eq!(accounts, ["101", "201", "901", "902"]);

    if Command::new("typst").arg("--version").output().is_ok() {
        let rendered = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctmayo43.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(dir.join("ctmayo43.pdf"))
            .output()
            .unwrap();
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
    }
}

#[test]
fn rejects_invalid_month_range_and_field_configuration() {
    let dir = temp_dir();
    write_dataset(&dir);
    let invalid_range = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo43"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args(["-", "MN", "2025-03", "2025-01", "movimientos", "N"])
        .output()
        .unwrap();
    assert!(!invalid_range.status.success());
    assert!(String::from_utf8_lossy(&invalid_range.stderr).contains("period range"));

    fs::write(
        dir.join("invalid-fields.csv"),
        "position,field\n1,unknown\n",
    )
    .unwrap();
    let invalid_fields = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo43"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args([
            "-",
            "MN",
            "2025-01",
            "2025-02",
            "movimientos",
            "N",
            "--fields",
        ])
        .arg(dir.join("invalid-fields.csv"))
        .output()
        .unwrap();
    assert!(!invalid_fields.status.success());
    assert!(String::from_utf8_lossy(&invalid_fields.stderr).contains("unknown CTMAYO43 field"));

    fs::write(
        dir.join("bad-deleted-accounts.csv"),
        "code,name,type,_deleted\n101,Caja,A,maybe\n",
    )
    .unwrap();
    let invalid_deleted_marker = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo43"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("bad-deleted-accounts.csv"))
        .args(["-", "MN", "2025-01", "2025-02", "movimientos", "N"])
        .output()
        .unwrap();
    assert!(!invalid_deleted_marker.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_deleted_marker.stderr)
            .contains("account row 2: invalid _deleted value")
    );
}
