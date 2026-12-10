use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctarea02-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn cli_filters_movements_by_date_currency_and_area_then_renders_typst() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let areas = directory.join("areas.csv");
    let states = directory.join("states.csv");
    let report = directory.join("ctarea02.csv");
    let pdf = directory.join("ctarea02.pdf");

    fs::write(&accounts, "code,name\n601,Office supplies\n602,Refunds\n").unwrap();
    fs::write(
        &areas,
        "code,name,group_code\n001,Administration,\n002,Operations,\n",
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,description\n",
            "2025-01-05,01,000001,Refund principal\n",
            "2025-01-10,01,000002,Purchase principal\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,subjournal,voucher,currency,account,side,amount,area,memo\n",
            "2025-01-10,2025-01-10,01,000002,MN,601,D,30.00,002,Paper\n",
            "2025-01-05,2025-01-05,01,000001,MN,602,H,10.00,001,Return\n",
            "2025-02-01,2025-02-01,01,000003,US,601,D,5.00,001,USD movement\n",
            "2025-04-01,2025-03-01,01,000004,MN,601,D,20.00,002,Document in range\n",
            "2025-01-20,2025-01-20,01,000005,MN,601,D,99.00,,Unassigned\n",
            "2025-02-15,2025-04-01,01,000006,MN,601,D,99.00,001,Voucher in range\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctarea02"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&areas)
        .arg(&states)
        .args(["2025-01-01", "2025-03-31", "MN", "ambas"])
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
    let value = |row: &csv::StringRecord, name: &str| row.get(field(name)).unwrap().to_owned();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 7);
    assert_eq!(value(&rows[0], "record_type"), "criteria");
    assert_eq!(value(&rows[0], "filter_glosa"), "ambas");
    assert_eq!(value(&rows[1], "record_type"), "movement");
    assert_eq!(value(&rows[1], "area"), "001");
    assert_eq!(value(&rows[1], "principal_glosa"), "Refund principal");
    assert_eq!(value(&rows[1], "movement_glosa"), "Return");
    assert_eq!(value(&rows[1], "debit"), "0.00");
    assert_eq!(value(&rows[1], "credit"), "10.00");
    assert_eq!(value(&rows[2], "area"), "002");
    assert_eq!(value(&rows[2], "principal_glosa"), "Purchase principal");
    assert_eq!(value(&rows[2], "debit"), "30.00");
    assert_eq!(value(&rows[3], "date"), "2025-04-01");
    assert_eq!(value(&rows[3], "document_date"), "2025-03-01");
    assert_eq!(value(&rows[3], "movement_glosa"), "Document in range");
    assert_eq!(value(&rows[3], "debit"), "20.00");
    assert_eq!(value(&rows[4], "record_type"), "area_total");
    assert_eq!(value(&rows[4], "area"), "001");
    assert_eq!(value(&rows[5], "record_type"), "area_total");
    assert_eq!(value(&rows[5], "area"), "002");
    assert_eq!(value(&rows[6], "record_type"), "grand_total");
    assert_eq!(value(&rows[6], "debit"), "50.00");
    assert_eq!(value(&rows[6], "credit"), "10.00");

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg("--input")
            .arg("date-start=2025-01-01")
            .arg("--input")
            .arg("date-end=2025-03-31")
            .arg("--input")
            .arg("currency=MN")
            .arg("--input")
            .arg("glosa=ambas")
            .arg(format!(
                "{}/reports/ctarea02.typ",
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
