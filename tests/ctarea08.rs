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
        "contable-ctarea08-{}-{}",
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
fn summarizes_account_area_movements_after_date_area_and_currency_filters() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let areas = directory.join("areas.csv");
    let report = directory.join("ctarea08.csv");
    let pdf = directory.join("ctarea08.pdf");

    fs::write(
        &accounts,
        "code,name\n601,Supplies\n602,Returns\n603,Equipment\n",
    )
    .unwrap();
    fs::write(
        &areas,
        concat!(
            "code,name,group_code\n",
            "001,Administration,\n",
            "002,Operations,\n",
            "003,Legal,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,currency,area,account,side,amount\n",
            "2025-01-02,2025-01-02,MN,001,601,D,10.00\n",
            "2025-01-03,2025-01-03,MN,001,601,D,5.00\n",
            "2025-01-04,2025-01-04,MN,001,602,H,4.00\n",
            "2025-01-05,2025-01-05,MN,002,603,D,20.00\n",
            "2025-01-06,2025-01-06,US,002,603,D,100.00\n",
            "2025-04-01,2025-03-01,MN,001,601,D,50.00\n",
            "2025-01-07,2025-04-01,MN,001,601,D,7.00\n",
            "2025-02-01,2025-02-01,MN,003,602,D,99.00\n",
            "2025-02-02,2025-02-02,MN,,601,D,22.00\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea08"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&areas)
        .args(["2025-01-01", "2025-03-31", "001", "002", "MN"])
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
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].get(field("record_type")), Some("criteria"));
    assert_eq!(rows[0].get(field("area_start")), Some("001"));
    assert_eq!(rows[0].get(field("area_end")), Some("002"));
    assert_eq!(rows[1].get(field("record_type")), Some("account_total"));
    assert_eq!(rows[1].get(field("area")), Some("001"));
    assert_eq!(rows[1].get(field("account")), Some("601"));
    assert_eq!(rows[1].get(field("account_name")), Some("Supplies"));
    assert_eq!(rows[1].get(field("debit_total")), Some("65.00"));
    assert_eq!(rows[2].get(field("account")), Some("602"));
    assert_eq!(rows[2].get(field("credit_total")), Some("4.00"));
    assert_eq!(rows[3].get(field("area")), Some("002"));
    assert_eq!(rows[3].get(field("account")), Some("603"));
    assert_eq!(rows[3].get(field("debit_total")), Some("20.00"));
    assert_eq!(rows[4].get(field("record_type")), Some("area_total"));
    assert_eq!(rows[4].get(field("area")), Some("001"));
    assert_eq!(rows[4].get(field("debit_total")), Some("65.00"));
    assert_eq!(rows[4].get(field("credit_total")), Some("4.00"));
    assert_eq!(rows[5].get(field("area")), Some("002"));
    assert_eq!(rows[5].get(field("debit_total")), Some("20.00"));
    assert_eq!(rows[5].get(field("credit_total")), Some("0.00"));
    assert_eq!(rows[6].get(field("record_type")), Some("grand_total"));
    assert_eq!(rows[6].get(field("debit_total")), Some("85.00"));
    assert_eq!(rows[6].get(field("credit_total")), Some("4.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctarea08.typ",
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
