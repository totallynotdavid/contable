use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ctdiar05-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn write_dataset(dir: &Path) {
    fs::write(
        dir.join("accounts.csv"),
        concat!(
            "code,name,type\n",
            "101,Caja,A\n",
            "102,Bancos,A\n",
            "201,Proveedores,P\n"
        ),
    )
    .unwrap();
    fs::write(
        dir.join("subjournals.csv"),
        concat!("code,name\n", "01,Compras\n", "02,Ventas\n", "03,Ajustes\n"),
    )
    .unwrap();
    fs::write(
        dir.join("journal.csv"),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo,_deleted\n",
            "2025-02-01,01,000001,MN,101,D,10.00,Debe enero del subdiario,false\n",
            "2025-02-01,01,000001,MN,201,H,10.00,Haber enero del subdiario,false\n",
            "2025-02-02,01,000002,MN,102,D,2.00,Debe adicional,false\n",
            "2025-02-02,01,000002,MN,201,H,2.00,Haber adicional,false\n",
            "2025-02-03,02,000003,MN,102,D,5.00,Debe ventas,false\n",
            "2025-02-03,02,000003,MN,201,H,5.00,Haber ventas,false\n",
            "2025-02-04,01,000004,US,101,D,50.00,Debe US,false\n",
            "2025-02-04,01,000004,US,201,H,50.00,Haber US,false\n",
            "2025-01-31,01,000005,MN,101,D,90.00,Mes anterior,false\n",
            "2025-01-31,01,000005,MN,201,H,90.00,Mes anterior,false\n",
            "2025-02-04,03,000006,MN,101,D,99.00,Fuera del rango,false\n",
            "2025-02-04,03,000006,MN,201,H,99.00,Fuera del rango,false\n",
            "2025-02-05,01,000007,MN,101,D,100.00,Eliminado,true\n",
            "2025-02-05,01,000007,MN,201,H,100.00,Eliminado,true\n",
        ),
    )
    .unwrap();
}

fn emit(
    dir: &Path,
    currency: &str,
    month: &str,
    start: &str,
    end: &str,
    digits: &str,
    heading: &str,
    split: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctdiar05"])
        .arg(dir.join("journal.csv"))
        .arg(dir.join("accounts.csv"))
        .arg(dir.join("subjournals.csv"))
        .args([currency, month, start, end, digits, heading, split])
        .output()
        .unwrap()
}

#[test]
fn summarizes_selected_month_by_subjournal_and_account_prefix() {
    let dir = temp_dir();
    write_dataset(&dir);

    let output = emit(&dir, "MN", "2025-02", "01", "02", "2", "5.1", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_path = dir.join("ctdiar05.csv");
    fs::write(&csv_path, &output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let criteria = &records[0];
    assert_eq!(criteria.get(index("record_type")), Some("criteria"));
    assert_eq!(criteria.get(index("parity")), Some("partial"));
    assert_eq!(criteria.get(index("currency")), Some("MN"));
    assert_eq!(criteria.get(index("month")), Some("2025-02"));
    assert_eq!(criteria.get(index("digits")), Some("2"));
    assert_eq!(criteria.get(index("heading_mode")), Some("5.1"));
    assert_eq!(criteria.get(index("split_by_subjournal")), Some("S"));

    let accounts = records
        .iter()
        .filter(|row| row.get(index("record_type")) == Some("account"))
        .collect::<Vec<_>>();
    assert_eq!(accounts.len(), 4);
    assert_eq!(accounts[0].get(index("subjournal")), Some("01"));
    assert_eq!(accounts[0].get(index("account")), Some("10"));
    assert_eq!(accounts[0].get(index("debit")), Some("12.00"));
    assert_eq!(accounts[1].get(index("account")), Some("20"));
    assert_eq!(accounts[1].get(index("credit")), Some("12.00"));
    assert_eq!(accounts[2].get(index("subjournal")), Some("02"));
    assert_eq!(accounts[2].get(index("account")), Some("10"));
    assert_eq!(accounts[2].get(index("debit")), Some("5.00"));
    assert_eq!(accounts[3].get(index("credit")), Some("5.00"));
    assert_eq!(
        records
            .iter()
            .filter(|row| row.get(index("record_type")) == Some("subjournal_header"))
            .count(),
        2
    );
    let grand = records
        .iter()
        .find(|row| row.get(index("record_type")) == Some("grand_total"))
        .unwrap();
    assert_eq!(grand.get(index("debit")), Some("17.00"));
    assert_eq!(grand.get(index("credit")), Some("17.00"));

    if Command::new("typst").arg("--version").output().is_ok() {
        let rendered = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctdiar05.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(dir.join("ctdiar05.pdf"))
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
fn supports_one_page_grouping_and_rejects_invalid_selection() {
    let dir = temp_dir();
    write_dataset(&dir);

    let output = emit(&dir, "US", "2025-02", "01", "02", "12", "standard", "N");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let account_rows = records
        .iter()
        .filter(|row| row.get(0) == Some("account"))
        .collect::<Vec<_>>();
    assert_eq!(account_rows.len(), 2);
    assert_eq!(account_rows[0].get(11), Some("101"));
    assert_eq!(account_rows[0].get(13), Some("50.00"));
    assert_eq!(account_rows[1].get(11), Some("201"));
    assert_eq!(account_rows[1].get(14), Some("50.00"));
    assert!(account_rows.iter().all(|row| row.get(8) == Some("N")));

    for (args, expected) in [
        (
            ("MN", "2025-13", "01", "02", "2", "standard", "N"),
            "month must be YYYY-MM",
        ),
        (
            ("MN", "2025-02", "01", "02", "8", "standard", "N"),
            "account digits must be 2, 3, or 12",
        ),
        (
            ("MN", "2025-02", "01", "02", "2", "unknown", "N"),
            "heading mode must be standard or 5.1",
        ),
        (
            ("MN", "2025-02", "01", "02", "2", "standard", "X"),
            "split-by-subjournal must be S or N",
        ),
        (
            ("MN", "2025-02", "02", "01", "2", "standard", "N"),
            "subjournal start must not be greater than end",
        ),
    ] {
        let failed = emit(&dir, args.0, args.1, args.2, args.3, args.4, args.5, args.6);
        assert!(!failed.status.success());
        assert!(
            String::from_utf8_lossy(&failed.stderr).contains(expected),
            "expected {expected:?}, got {}",
            String::from_utf8_lossy(&failed.stderr)
        );
    }
}
