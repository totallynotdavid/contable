use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctcuen04-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCUEN04 fixture directory: {error}"),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn records(data: &[u8]) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect();
    (headers, rows)
}

fn value<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, name: &str) -> &'a str {
    let column = headers
        .iter()
        .position(|header| header == name)
        .unwrap_or_else(|| panic!("missing CTCUEN04 column {name}"));
    row.get(column).unwrap()
}

fn assert_movement(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
    account: &str,
    period: &str,
    amounts: [&str; 5],
) {
    let row = rows
        .iter()
        .find(|row| {
            value(headers, row, "record_type") == "movement"
                && value(headers, row, "account") == account
                && value(headers, row, "period") == period
        })
        .unwrap_or_else(|| panic!("missing CTCUEN04 row for {account} {period}"));
    for (name, expected) in ["prior_balance", "debit", "credit", "net", "current_balance"]
        .into_iter()
        .zip(amounts)
    {
        assert_eq!(value(headers, row, name), expected);
    }
}

fn render(csv_path: &Path, pdf_path: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("reports/ctcuen04.typ"))
        .arg(pdf_path)
        .output()
        .unwrap()
}

fn pdf_text(pdf_path: &Path) -> String {
    let extracted = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf_path)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        extracted.status.success(),
        "{}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    String::from_utf8(extracted.stdout).unwrap()
}

#[test]
fn ctcuen04_reports_monthly_account_balances_through_the_legacy_route() {
    let directory = temp_dir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let output_csv = directory.join("ctcuen04.csv");
    let output_pdf = directory.join("ctcuen04.pdf");
    let accounts_data = concat!(
        "code,name\n",
        "101001,Cash\n",
        "101002,Bank\n",
        "201001,Offset\n",
        "202001,Outside range\n",
    );
    let journal_data = concat!(
        "_deleted,date,subjournal,voucher,currency,account,side,amount\n",
        "false,2024-11-30,01,000001,MN,101001,D,100.00\n",
        "false,2024-11-30,01,000001,MN,201001,H,100.00\n",
        "false,2024-12-01,00,000002,MN,101001,D,50.00\n",
        "false,2024-12-01,00,000002,MN,201001,H,50.00\n",
        "false,2024-12-05,01,000003,MN,101001,D,15.00\n",
        "false,2024-12-05,01,000003,MN,201001,H,15.00\n",
        "false,2024-12-12,01,000004,MN,101001,H,5.00\n",
        "false,2024-12-12,01,000004,MN,201001,D,5.00\n",
        "false,2025-01-10,01,000005,MN,101001,H,20.00\n",
        "false,2025-01-10,01,000005,MN,201001,D,20.00\n",
        "false,2025-01-15,01,000006,MN,101002,D,7.00\n",
        "false,2025-01-15,01,000006,MN,201001,H,7.00\n",
        "false,2025-01-15,01,000007,US,101001,D,900.00\n",
        "false,2025-01-15,01,000007,US,201001,H,900.00\n",
        "false,2024-12-20,01,000008,MN,202001,D,800.00\n",
        "false,2024-12-20,01,000008,MN,201001,H,800.00\n",
        "true,2025-01-16,01,000009,MN,101001,D,999.00\n",
    );
    fs::write(&journal, journal_data).unwrap();
    fs::write(&accounts, accounts_data).unwrap();

    let report = cli(&[
        "ctcuen04",
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "MN",
        "101001",
        "101002",
        "2024-12",
        "2025-01",
    ]);
    assert_success(&report);
    assert_eq!(fs::read(&journal).unwrap(), journal_data.as_bytes());
    assert_eq!(fs::read(&accounts).unwrap(), accounts_data.as_bytes());

    let (headers, rows) = records(&report.stdout);
    assert_eq!(rows.len(), 5);
    assert_eq!(value(&headers, &rows[0], "record_type"), "criteria");
    assert_eq!(value(&headers, &rows[0], "parity"), "partial");
    assert_eq!(value(&headers, &rows[0], "currency"), "MN");
    assert_eq!(value(&headers, &rows[0], "month_start"), "2024-12");
    assert_eq!(value(&headers, &rows[0], "month_end"), "2025-01");
    assert_eq!(value(&headers, &rows[0], "account_start"), "101001");
    assert_eq!(value(&headers, &rows[0], "account_end"), "101002");
    assert_movement(
        &headers,
        &rows,
        "101001",
        "2024-12",
        ["150.00", "15.00", "5.00", "10.00", "160.00"],
    );
    assert_movement(
        &headers,
        &rows,
        "101001",
        "2025-01",
        ["160.00", "0.00", "20.00", "-20.00", "140.00"],
    );
    assert_movement(
        &headers,
        &rows,
        "101002",
        "2024-12",
        ["0.00", "0.00", "0.00", "0.00", "0.00"],
    );
    assert_movement(
        &headers,
        &rows,
        "101002",
        "2025-01",
        ["0.00", "7.00", "0.00", "7.00", "7.00"],
    );

    fs::write(&output_csv, &report.stdout).unwrap();
    let rendered = render(&output_csv, &output_pdf);
    assert_success(&rendered);
    let text = pdf_text(&output_pdf);
    for expected in [
        "Movimiento anual mes-cuenta",
        "Paridad parcial",
        "2024-12",
        "2025-01",
        "101001",
        "Cash",
        "160.00",
        "140.00",
        "101002",
        "Bank",
        "7.00",
    ] {
        assert!(
            text.contains(expected),
            "missing {expected:?} in PDF text: {text}"
        );
    }

    let unbalanced_journal = directory.join("journal-unbalanced.csv");
    let unbalanced_data = format!("{journal_data}false,2025-02-10,01,000010,MN,202001,D,1.00\n");
    fs::write(&unbalanced_journal, &unbalanced_data).unwrap();
    let rejected = cli(&[
        "ctcuen04",
        unbalanced_journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "MN",
        "101001",
        "101002",
        "2024-12",
        "2025-01",
    ]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("unbalanced voucher"));
    assert!(rejected.stdout.is_empty());
    assert_eq!(
        fs::read(&unbalanced_journal).unwrap(),
        unbalanced_data.as_bytes()
    );
    assert_eq!(fs::read(&accounts).unwrap(), accounts_data.as_bytes());

    fs::remove_dir_all(directory).unwrap();
}
