use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctmayo03-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

#[test]
fn emits_december_account_annex_movements_in_both_currencies_and_renders() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let annexes = directory.join("annexes.csv");
    let document_types = directory.join("document-types.csv");
    let report = directory.join("ctmayo03.csv");
    let pdf = directory.join("ctmayo03.pdf");

    fs::write(
        &accounts,
        concat!(
            "code,name,type,annex_type,requires_document_reference\n",
            "101,Cuentas por cobrar,A,C,S\n",
            "401,Ventas,G,C,S\n",
        ),
    )
    .unwrap();
    fs::write(
        &annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,C001,Cliente Uno,,20123456789,MN,V\n",
        ),
    )
    .unwrap();
    fs::write(&document_types, "table,code,name,side\n06,01,Factura,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date\n",
            "2024-12-02,01,000001,US,101,D,100.00,C001,01,F001-1,2024-12-02\n",
            "2024-12-02,01,000001,US,401,H,100.00,C001,01,F001-1,2024-12-02\n",
            "2024-12-15,01,000002,MN,101,D,50.00,C001,01,B001-1,2024-12-15\n",
            "2024-12-15,01,000002,MN,401,H,50.00,C001,01,B001-1,2024-12-15\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo03"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&annexes)
        .args(["2024-12", "101", "401", "--references", "-"])
        .arg(&document_types)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(&report, &output.stdout).unwrap();

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let record_type = headers
        .iter()
        .position(|value| value == "record_type")
        .unwrap();
    let account = headers.iter().position(|value| value == "account").unwrap();
    let annex = headers.iter().position(|value| value == "annex").unwrap();
    let mn_balance = headers
        .iter()
        .position(|value| value == "mn_balance")
        .unwrap();
    let us_balance = headers
        .iter()
        .position(|value| value == "us_balance")
        .unwrap();
    let document = headers
        .iter()
        .position(|value| value == "document_number")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].get(record_type), Some("criteria"));
    assert_eq!(rows[1].get(record_type), Some("movement"));
    assert_eq!(rows[1].get(account), Some("101"));
    assert_eq!(rows[1].get(annex), Some("C001"));
    assert_eq!(rows[1].get(us_balance), Some("100.00"));
    assert_eq!(rows[2].get(mn_balance), Some("50.00"));
    assert_eq!(rows[2].get(us_balance), Some("100.00"));
    assert_eq!(rows[2].get(document), Some("B001-1"));
    assert_eq!(rows[3].get(record_type), Some("annex_total"));
    assert_eq!(rows[3].get(mn_balance), Some("50.00"));
    assert_eq!(rows[3].get(us_balance), Some("100.00"));
    assert_eq!(rows[4].get(account), Some("401"));
    assert_eq!(rows[5].get(mn_balance), Some("-50.00"));
    assert_eq!(rows[5].get(us_balance), Some("-100.00"));
    assert_eq!(rows[6].get(record_type), Some("annex_total"));

    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst/PDF text check: typst or pdftotext is not installed");
        fs::remove_dir_all(directory).unwrap();
        return;
    }
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report.display()))
        .arg("--input")
        .arg("month=2024-12")
        .arg(format!(
            "{}/reports/ctmayo03.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
        "Movimiento por cuenta-anexo bimoneda",
        "Paridad parcial",
        "Cuentas por cobrar",
        "Cliente Uno",
        "F001-1",
        "Total anexo",
        "100.00",
        "50.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(directory).unwrap();
}
