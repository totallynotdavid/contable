use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctmayo06-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn write_dataset(dir: &Path) {
    fs::write(
        dir.join("accounts.csv"),
        concat!(
            "code,name,type\n",
            "101,Caja,A\n",
            "201,Proveedores,P\n",
            "301,Capital,P\n"
        ),
    )
    .unwrap();
    fs::write(
        dir.join("journal.csv"),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2025-01-15,01,000001,MN,101,D,10.00,Cobro enero\n",
            "2025-01-15,01,000001,MN,201,H,10.00,Ingreso enero\n",
            "2025-02-15,01,000002,MN,101,D,5.00,Cobro febrero\n",
            "2025-02-15,01,000002,MN,201,H,5.00,Ingreso febrero\n",
            "2025-02-16,01,000003,US,101,D,20.00,Cobro febrero US\n",
            "2025-02-16,01,000003,US,201,H,20.00,Ingreso febrero US\n",
            "2025-03-15,01,000004,MN,101,D,90.00,Cobro marzo\n",
            "2025-03-15,01,000004,MN,201,H,90.00,Ingreso marzo\n",
            "2024-02-15,01,000005,MN,101,D,99.00,Cobro anterior\n",
            "2024-02-15,01,000005,MN,201,H,99.00,Ingreso anterior\n",
        ),
    )
    .unwrap();
}

fn emit(
    dir: &Path,
    currency: &str,
    month: &str,
    split: &str,
    heading: &str,
    spacing: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo06"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .args([currency, month, "101", "201", split, heading, spacing])
        .output()
        .unwrap()
}

#[test]
fn summarizes_selected_currency_through_month_and_splits_account_classes() {
    let dir = temp_dir();
    write_dataset(&dir);

    let output = emit(&dir, "MN", "2025-02", "S", "6.1", "2");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = dir.join("ctmayo06.csv");
    fs::write(&csv_path, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    assert_eq!(
        headers.iter().collect::<Vec<_>>(),
        vec![
            "record_type",
            "parity",
            "currency",
            "month",
            "account_start",
            "account_end",
            "split_by_class",
            "heading_mode",
            "line_spacing",
            "account_class",
            "account",
            "account_name",
            "debit",
            "credit",
            "net",
        ]
    );
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let criteria = &records[0];
    assert_eq!(criteria.get(index("record_type")), Some("criteria"));
    assert_eq!(criteria.get(index("parity")), Some("partial"));
    assert_eq!(criteria.get(index("month")), Some("2025-02"));
    assert_eq!(criteria.get(index("heading_mode")), Some("6.1"));
    assert_eq!(criteria.get(index("line_spacing")), Some("2"));

    let account_rows = records
        .iter()
        .filter(|row| row.get(index("record_type")) == Some("account"))
        .collect::<Vec<_>>();
    assert_eq!(account_rows.len(), 2);
    assert_eq!(account_rows[0].get(index("account")), Some("101"));
    assert_eq!(account_rows[0].get(index("account_class")), Some("A"));
    assert_eq!(account_rows[0].get(index("debit")), Some("15.00"));
    assert_eq!(account_rows[0].get(index("credit")), Some("0.00"));
    assert_eq!(account_rows[0].get(index("net")), Some("15.00"));
    assert_eq!(account_rows[1].get(index("account")), Some("201"));
    assert_eq!(account_rows[1].get(index("account_class")), Some("P"));
    assert_eq!(account_rows[1].get(index("debit")), Some("0.00"));
    assert_eq!(account_rows[1].get(index("credit")), Some("15.00"));
    assert_eq!(
        records
            .iter()
            .filter(|row| row.get(index("record_type")) == Some("class_header"))
            .count(),
        2
    );
    assert_eq!(
        records
            .iter()
            .filter(|row| row.get(index("record_type")) == Some("class_total"))
            .count(),
        2
    );
    let total = records
        .iter()
        .find(|row| row.get(index("record_type")) == Some("grand_total"))
        .unwrap();
    assert_eq!(total.get(index("debit")), Some("15.00"));
    assert_eq!(total.get(index("credit")), Some("15.00"));
    assert_eq!(total.get(index("net")), Some("0.00"));

    if Command::new("typst").arg("--version").output().is_ok() {
        let rendered = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctmayo06.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(dir.join("ctmayo06.pdf"))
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
fn supports_a_single_sheet_and_rejects_invalid_report_selections() {
    let dir = temp_dir();
    write_dataset(&dir);

    let output = emit(&dir, "US", "2025-02", "N", "standard", "1");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(
        records
            .iter()
            .filter(|row| row.get(0) == Some("class_header") || row.get(0) == Some("class_total"))
            .count(),
        0
    );
    let account_rows = records
        .iter()
        .filter(|row| row.get(0) == Some("account"))
        .collect::<Vec<_>>();
    assert_eq!(account_rows.len(), 2);
    assert!(account_rows.iter().all(|row| row.get(2) == Some("US")));
    assert!(account_rows.iter().all(|row| row.get(3) == Some("2025-02")));
    assert_eq!(account_rows[0].get(12), Some("20.00"));
    assert_eq!(account_rows[1].get(13), Some("20.00"));

    for (args, expected) in [
        (
            ("MN", "2025-13", "S", "standard", "1"),
            "month must be YYYY-MM",
        ),
        (
            ("MN", "2025-02", "X", "standard", "1"),
            "split-by-class must be S or N",
        ),
        (
            ("MN", "2025-02", "N", "unknown", "1"),
            "heading mode must be standard or 6.1",
        ),
        (
            ("MN", "2025-02", "N", "standard", "3"),
            "line spacing must be 1 or 2",
        ),
    ] {
        let failed = emit(&dir, args.0, args.1, args.2, args.3, args.4);
        assert!(!failed.status.success());
        assert!(
            String::from_utf8_lossy(&failed.stderr).contains(expected),
            "expected error containing {expected:?}, got {}",
            String::from_utf8_lossy(&failed.stderr)
        );
    }
}
