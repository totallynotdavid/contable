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
        "contable-ctarea03-{}-{}",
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
fn year_to_month_workpaper_filters_currency_and_period_then_renders_typst() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let areas = directory.join("areas.csv");
    let report = directory.join("ctarea03.csv");
    let pdf = directory.join("ctarea03.pdf");

    fs::write(
        &accounts,
        "code,name,requires_area\n601,Office expense,S\n701,Sales,S\n702,No area,N\n",
    )
    .unwrap();
    fs::write(
        &areas,
        "code,name,group_code\n001,Administration,\n002,Operations,\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,currency,area,account,side,amount\n",
            "2025-03-02,2025-03-02,MN,001,601,D,30.00\n",
            "2025-03-10,2025-03-10,MN,001,601,H,5.00\n",
            "2025-03-15,2025-03-15,MN,002,701,H,12.00\n",
            "2025-03-15,2025-03-15,US,001,601,D,90.00\n",
            "2025-03-18,2025-03-18,MN,001,702,D,100.00\n",
            "2025-04-01,2025-02-28,MN,001,601,D,20.00\n",
            "2025-03-20,2025-04-01,MN,001,601,D,40.00\n",
            "2025-03-20,2025-03-20,MN,,601,D,25.00\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea03"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&areas)
        .args(["2025-03", "MN"])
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
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0].get(field("record_type")), Some("criteria"));
    assert_eq!(rows[0].get(field("year")), Some("2025"));
    assert_eq!(rows[0].get(field("month")), Some("03"));
    assert_eq!(rows[1].get(field("record_type")), Some("account_total"));
    assert_eq!(rows[1].get(field("area")), Some("001"));
    assert_eq!(rows[1].get(field("account")), Some("601"));
    assert_eq!(rows[1].get(field("debit_total")), Some("50.00"));
    assert_eq!(rows[1].get(field("credit_total")), Some("5.00"));
    assert_eq!(rows[2].get(field("area")), Some("002"));
    assert_eq!(rows[2].get(field("account")), Some("701"));
    assert_eq!(rows[2].get(field("credit_total")), Some("12.00"));
    assert_eq!(rows[3].get(field("record_type")), Some("area_total"));
    assert_eq!(rows[3].get(field("area")), Some("001"));
    assert_eq!(rows[4].get(field("area")), Some("002"));
    assert_eq!(rows[5].get(field("record_type")), Some("grand_total"));
    assert_eq!(rows[5].get(field("debit_total")), Some("50.00"));
    assert_eq!(rows[5].get(field("credit_total")), Some("17.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctarea03.typ",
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
