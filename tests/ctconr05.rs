use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const HISTORY_HEADERS: [&str; 24] = [
    "record",
    "bank",
    "month",
    "run",
    "statement",
    "comparison_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "comparison_status",
    "match_result",
    "statement_situation",
];

const REPORT_HEADERS: [&str; 22] = [
    "bank",
    "month",
    "statement",
    "row_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "status",
    "match_result",
    "statement_situation",
];

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconr05-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn history_row(bank: &str, month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = vec![String::new(); HISTORY_HEADERS.len()];
    row[1] = bank.to_owned();
    row[2] = month.to_owned();
    row[3] = run.to_owned();
    row[4] = statement.to_owned();
    row
}

fn run_row(bank: &str, month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "RUN".to_owned();
    row
}

fn matched_row(bank: &str, month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "CONCILIADO".to_owned();
    row[6] = "1".to_owned();
    row[7] = format!("{month}-12");
    row[8] = "D".to_owned();
    row[9] = "CH".to_owned();
    row[10] = "1234".to_owned();
    row[11] = "50.00".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000001".to_owned();
    row[14] = "0001".to_owned();
    row[15] = format!("{month}-15");
    row[16] = "D".to_owned();
    row[17] = "CH".to_owned();
    row[18] = "001234".to_owned();
    row[19] = format!("{month}-10");
    row[20] = "50.00".to_owned();
    row[21] = "CANCELADO".to_owned();
    row[22] = "COINCIDE".to_owned();
    row[23] = "P".to_owned();
    row
}

fn pending_statement_row(
    bank: &str,
    month: &str,
    run: &str,
    statement: &str,
    item: &str,
    document: &str,
    amount: &str,
) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "ESTADO".to_owned();
    row[6] = item.to_owned();
    row[7] = format!("{month}-20");
    row[8] = "D".to_owned();
    row[9] = "ND".to_owned();
    row[10] = document.to_owned();
    row[11] = amount.to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "REQUIERE_MANUAL".to_owned();
    row[23] = "R".to_owned();
    row
}

fn pending_accounting_row(bank: &str, month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "CONTABLE".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000004".to_owned();
    row[14] = "0001".to_owned();
    row[15] = format!("{month}-22");
    row[16] = "D".to_owned();
    row[17] = "ND".to_owned();
    row[18] = "AB-2".to_owned();
    row[19] = format!("{month}-21");
    row[20] = "25.00".to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "SIN_COINCIDENCIA".to_owned();
    row
}

fn write_inputs(dir: &PathBuf) -> (PathBuf, PathBuf) {
    let banks = dir.join("bank-accounts.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta soles,Banco,111,MN,002,1,,10401\n",
            "022,Cuenta dólares,Banco,222,US,002,1,,10402\n",
        ),
    )
    .unwrap();

    let history_path = dir.join("reconciliation-history.csv");
    let mut writer = csv::Writer::from_path(&history_path).unwrap();
    writer.write_record(HISTORY_HEADERS).unwrap();
    for row in [
        run_row("011", "2025-01", "0001", "000101"),
        pending_statement_row("011", "2025-01", "0001", "000101", "1", "OLD-1", "9.00"),
        run_row("011", "2025-02", "0002", "000102"),
        matched_row("011", "2025-02", "0002", "000102"),
        pending_statement_row("011", "2025-02", "0002", "000102", "2", "AB-3", "25.00"),
        pending_accounting_row("011", "2025-02", "0002", "000102"),
        run_row("022", "2025-01", "0001", "000201"),
        pending_statement_row("022", "2025-01", "0001", "000201", "1", "US-7", "10.00"),
    ] {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
    (banks, history_path)
}

fn report(history: &PathBuf, banks: &PathBuf, currency: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctconr05")
        .arg(history)
        .arg(banks)
        .arg(currency)
        .arg(start)
        .arg(end)
        .output()
        .unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn reports_pending_rows_from_each_selected_banks_latest_run() {
    let dir = workdir();
    let (banks, history) = write_inputs(&dir);
    let banks_before = fs::read(&banks).unwrap();
    let history_before = fs::read(&history).unwrap();
    let mn = report(&history, &banks, "MN", "011", "022");
    assert!(
        mn.status.success(),
        "{}",
        String::from_utf8_lossy(&mn.stderr)
    );
    let mut reader = csv::Reader::from_reader(mn.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        REPORT_HEADERS
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    for (index, expected) in ["011", "2025-02", "000102", "ESTADO", "2"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(rows[0].get(index), Some(expected));
    }
    assert_eq!(rows[0].get(9), Some("25.00"));
    assert_eq!(rows[0].get(19), Some("PENDIENTE"));
    assert_eq!(rows[0].get(20), Some("REQUIERE_MANUAL"));
    for (index, expected) in ["011", "2025-02", "000102", "CONTABLE"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(rows[1].get(index), Some(expected));
    }
    assert_eq!(rows[1].get(18), Some("25.00"));
    assert_eq!(rows[1].get(19), Some("PENDIENTE"));

    let us = report(&history, &banks, "US", "022", "022");
    assert!(
        us.status.success(),
        "{}",
        String::from_utf8_lossy(&us.stderr)
    );
    let us_rows: Vec<_> = csv::Reader::from_reader(us.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(us_rows.len(), 1);
    for (index, expected) in ["022", "2025-01", "000201", "ESTADO", "1"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(us_rows[0].get(index), Some(expected));
    }
    assert_eq!(us_rows[0].get(8), Some("US-7"));

    assert_eq!(fs::read(&banks).unwrap(), banks_before);
    assert_eq!(fs::read(&history).unwrap(), history_before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_currency_and_reversed_bank_range() {
    let dir = workdir();
    let (banks, history) = write_inputs(&dir);
    let banks_before = fs::read(&banks).unwrap();
    let history_before = fs::read(&history).unwrap();
    let invalid_currency = report(&history, &banks, "EUR", "011", "022");
    assert!(!invalid_currency.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_currency.stderr).contains("currency must be MN or US")
    );

    let reversed = report(&history, &banks, "MN", "022", "011");
    assert!(!reversed.status.success());
    assert!(
        String::from_utf8_lossy(&reversed.stderr)
            .contains("bank range must be nonempty and ordered")
    );
    assert_eq!(fs::read(&banks).unwrap(), banks_before);
    assert_eq!(fs::read(&history).unwrap(), history_before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_pending_comparison_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let dir = workdir();
    let (banks, history) = write_inputs(&dir);
    let result = report(&history, &banks, "MN", "011", "022");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data = dir.join("pending.csv");
    let pdf = dir.join("pending.pdf");
    fs::write(&data, result.stdout).unwrap();
    let compile = Command::new("typst")
        .args([
            "compile",
            "--root",
            "/",
            "--input",
            &format!("data={}", data.display()),
            "--input",
            "currency=MN",
            "--input",
            "bank-start=011",
            "--input",
            "bank-end=022",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/reports/pendientes-comparativo.typ"
            ),
        ])
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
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
        "Pendientes comparativo de conciliación bancaria",
        "011",
        "2025-02",
        "AB-3",
        "AB-2",
        "25.00",
        "Pendiente",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}
