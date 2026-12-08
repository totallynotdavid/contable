use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctregc38-{}-{}",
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
fn category_register_filters_purchase_areas_and_renders_typst() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let areas = directory.join("areas.csv");
    let report = directory.join("ctregc38.csv");
    let pdf = directory.join("ctregc38.pdf");
    fs::write(
        &accounts,
        concat!(
            "code,name,type,requires_area\n",
            "630101,Office supplies,G,S\n",
            "630102,Travel,G,S\n",
            "421001,Accounts payable,P,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &areas,
        concat!(
            "code,name\n",
            "001,Administration\n",
            "002,Operations\n",
            "003,Legal\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,area,",
            "purchase_ruc,purchase_provider_name,purchase_document_type,",
            "purchase_document_number,purchase_igv_amount,",
            "purchase_document_date,voucher_exchange_rate\n",
            "2025-01-15,08,0001,MN,630101,D,100.00,001,",
            "20123456789,Servicios SAC,01,F001-001,18.00,2025-01-10,3.700\n",
            "2025-01-15,08,0001,MN,630102,D,20.00,002,",
            "20123456789,Servicios SAC,01,F001-001,18.00,2025-01-10,3.700\n",
            "2025-01-15,08,0001,MN,630102,D,30.00,003,",
            "20123456789,Servicios SAC,01,F001-001,18.00,2025-01-10,3.700\n",
            "2025-01-15,08,0001,MN,421001,H,118.00,,",
            "20123456789,Servicios SAC,01,F001-001,18.00,2025-01-10,3.700\n",
            "2025-01-15,08,0002,US,630101,D,50.00,001,",
            "20123456789,Servicios SAC,01,F001-002,9.00,2025-01-10,3.700\n",
            "2025-02-15,08,0003,MN,630101,D,40.00,001,",
            "20123456789,Servicios SAC,01,F001-003,7.20,2025-02-10,3.700\n",
        ),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctregc38"])
        .arg(&journal)
        .arg(&accounts)
        .arg(&areas)
        .args(["2025-01", "MN", "001", "002"])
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
    assert_eq!(rows[1].get(field("area")), Some("001"));
    assert_eq!(rows[1].get(field("area_amount")), Some("100.00"));
    assert_eq!(rows[1].get(field("document_igv_amount")), Some("18.00"));
    assert_eq!(rows[2].get(field("area")), Some("002"));
    assert_eq!(rows[2].get(field("area_amount")), Some("20.00"));
    assert_eq!(rows[3].get(field("record_type")), Some("area_total"));
    assert_eq!(rows[3].get(field("area_debit_total")), Some("100.00"));
    assert_eq!(rows[4].get(field("area")), Some("002"));
    assert_eq!(rows[4].get(field("area_debit_total")), Some("20.00"));

    if available("typst", &["--version"]) {
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report.display()))
            .arg(format!(
                "{}/reports/ctregc38.typ",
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
