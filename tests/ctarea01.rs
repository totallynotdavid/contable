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
        "contable-ctarea01-{}-{}",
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
fn summary_filters_by_document_date_area_setting_and_currency_then_renders_typst() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let areas = directory.join("areas.csv");
    let accounts = directory.join("accounts.csv");
    let report = directory.join("ctarea01.csv");
    let pdf = directory.join("ctarea01.pdf");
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
        &accounts,
        concat!(
            "code,name,requires_area\n",
            "6001,Area expense,S\n",
            "6002,No area,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,account,currency,area,side,amount\n",
            "2024-12-31,2025-01-02,6001,MN,001,D,11.00\n",
            "2025-01-03,2025-01-03,6001,MN,002,H,7.00\n",
            "2025-01-04,2025-01-04,6001,US,001,D,50.00\n",
            "2025-02-01,2025-02-01,6001,MN,003,D,9.00\n",
            "2025-01-05,2025-01-05,6001,MN,,D,100.00\n",
            "2025-01-06,2025-01-06,6002,MN,001,D,99.00\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea01"])
        .arg(&journal)
        .arg(&areas)
        .args(["2025-01-01", "2025-01-31", "MN", "--accounts"])
        .arg(&accounts)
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
    assert_eq!(rows[0].get(field("currency")), Some("MN"));
    assert_eq!(rows[1].get(field("area")), Some("001"));
    assert_eq!(rows[1].get(field("debit_total")), Some("11.00"));
    assert_eq!(rows[1].get(field("credit_total")), Some("0.00"));
    assert_eq!(rows[2].get(field("area")), Some("002"));
    assert_eq!(rows[2].get(field("debit_total")), Some("0.00"));
    assert_eq!(rows[2].get(field("credit_total")), Some("7.00"));
    assert_eq!(rows[3].get(field("area")), Some("003"));
    assert_eq!(rows[3].get(field("debit_total")), Some("0.00"));
    assert_eq!(rows[4].get(field("record_type")), Some("grand_total"));
    assert_eq!(rows[4].get(field("debit_total")), Some("11.00"));
    assert_eq!(rows[4].get(field("credit_total")), Some("7.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctarea01.typ",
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
