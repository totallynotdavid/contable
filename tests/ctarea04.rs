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
        "contable-ctarea04-{}-{}",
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
fn emits_monthly_cash_account_movements_and_partial_typst_report() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let report = directory.join("ctarea04.csv");
    let pdf = directory.join("ctarea04.pdf");

    fs::write(
        &accounts,
        "code,name\n104,Cash and banks\n105,Receivables\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,currency,account,side,amount,_deleted\n",
            "2025-01-03,2025-01-03,MN,104,D,100.00,false\n",
            "2025-01-04,2025-01-04,MN,104,H,40.00,false\n",
            "2025-01-05,2025-01-05,US,104,D,200.00,false\n",
            "2025-02-02,2025-02-02,MN,104,D,20.00,false\n",
            "2025-02-04,2025-02-04,MN,104,D,999.00,true\n",
            "2025-02-05,not-a-date,MN,105,D,500.00,false\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea04"])
        .arg(&journal)
        .arg(&accounts)
        .args(["2024-12", "2025-03", "MN"])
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
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].get(field("record_type")), Some("criteria"));
    assert_eq!(rows[0].get(field("parity")), Some("partial"));
    assert_eq!(rows[1].get(field("month")), Some("2024-12"));
    assert_eq!(rows[1].get(field("monthly_net")), Some("0.00"));
    assert_eq!(rows[2].get(field("month")), Some("2025-01"));
    assert_eq!(rows[2].get(field("debit")), Some("100.00"));
    assert_eq!(rows[2].get(field("credit")), Some("40.00"));
    assert_eq!(rows[2].get(field("monthly_net")), Some("60.00"));
    assert_eq!(rows[2].get(field("running_net")), Some("60.00"));
    assert_eq!(rows[3].get(field("month")), Some("2025-02"));
    assert_eq!(rows[3].get(field("monthly_net")), Some("20.00"));
    assert_eq!(rows[3].get(field("running_net")), Some("80.00"));
    assert_eq!(rows[4].get(field("month")), Some("2025-03"));
    assert_eq!(rows[4].get(field("running_net")), Some("80.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctarea04.typ",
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
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_cash_account_rows_with_an_unsupported_currency() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");

    fs::write(&accounts, "code,name\n104,Cash and banks\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,currency,account,side,amount\n",
            "2025-01-03,2025-01-03,XX,104,D,100.00\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea04"])
        .arg(&journal)
        .arg(&accounts)
        .args(["2025-01", "2025-01", "MN"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unsupported currency XX"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn routes_the_2023_menu_name_to_the_area_account_summary() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let areas = directory.join("areas.csv");

    fs::write(&accounts, "code,name\n601,Supplies\n").unwrap();
    fs::write(&areas, "code,name,group_code\n001,Administration,\n").unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,currency,area,account,side,amount\n",
            "2025-01-10,2025-01-10,MN,001,601,D,25.00\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea04", "resumen"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&areas)
        .args(["2025-01-01", "2025-01-31", "001", "001", "MN"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows[0].get(field("record_type")), Some("criteria"));
    assert_eq!(rows[1].get(field("record_type")), Some("account_total"));
    assert_eq!(rows[1].get(field("area")), Some("001"));
    assert_eq!(rows[1].get(field("account")), Some("601"));
    assert_eq!(rows[1].get(field("debit_total")), Some("25.00"));

    fs::remove_dir_all(directory).unwrap();
}
