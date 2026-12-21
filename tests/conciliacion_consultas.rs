use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

const MOVEMENT_HEADERS: [&str; 13] = [
    "bank",
    "month",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "currency",
    "side",
    "document_type",
    "document_number",
    "document_date",
    "amount",
];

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

const REPORT_HEADERS: [&str; 8] = [
    "bank",
    "document_date",
    "document",
    "voucher_date",
    "currency",
    "side",
    "amount",
    "situation",
];

fn workdir() -> PathBuf {
    loop {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "contable-conciliacion-consultas-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create reconciliation fixture directory: {error}"),
        }
    }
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

fn accounting_row(month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row("011", month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "CONTABLE".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000002".to_owned();
    row[14] = "0001".to_owned();
    row[15] = "2025-01-02".to_owned();
    row[16] = "H".to_owned();
    row[17] = "CH".to_owned();
    row[18] = "1234".to_owned();
    row[19] = "2025-01-01".to_owned();
    row[20] = "50.00".to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "SIN_COINCIDENCIA".to_owned();
    row
}

fn matched_row(month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = accounting_row(month, run, statement);
    row[5] = "CONCILIADO".to_owned();
    row[6] = "1".to_owned();
    row[7] = "2025-02-05".to_owned();
    row[8] = "H".to_owned();
    row[9] = "CH".to_owned();
    row[10] = "1234".to_owned();
    row[11] = "50.00".to_owned();
    row[21] = "CANCELADO".to_owned();
    row[22] = "COINCIDE".to_owned();
    row[23] = "P".to_owned();
    row
}

fn write_inputs(dir: &PathBuf) -> (PathBuf, PathBuf) {
    let movements = dir.join("bank-movements.csv");
    let mut writer = csv::Writer::from_path(&movements).unwrap();
    writer.write_record(MOVEMENT_HEADERS).unwrap();
    writer
        .write_record([
            "011",
            "2025-01",
            "2025-01-02",
            "01",
            "000002",
            "0001",
            "10401",
            "MN",
            "H",
            "CH",
            "1234",
            "2025-01-01",
            "50.00",
        ])
        .unwrap();
    writer
        .write_record([
            "011",
            "2025-01",
            "2025-01-03",
            "01",
            "000003",
            "0001",
            "10401",
            "MN",
            "D",
            "ND",
            "AB-9",
            "2025-01-02",
            "25.00",
        ])
        .unwrap();
    writer
        .write_record([
            "022",
            "2025-01",
            "2025-01-04",
            "01",
            "000001",
            "0001",
            "10402",
            "US",
            "D",
            "NA",
            "88",
            "2025-01-04",
            "10.00",
        ])
        .unwrap();
    writer.flush().unwrap();

    let history = dir.join("history.csv");
    let mut writer = csv::Writer::from_path(&history).unwrap();
    writer.write_record(HISTORY_HEADERS).unwrap();
    for row in [
        run_row("011", "2025-01", "0001", "000101"),
        accounting_row("2025-01", "0001", "000101"),
        run_row("011", "2025-02", "0002", "000102"),
        matched_row("2025-02", "0002", "000102"),
    ] {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
    (movements, history)
}

fn query(movements: &PathBuf, history: &PathBuf, search: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["conciliacion", "consultas", "movimiento-contable-banco"])
        .arg(movements)
        .arg(history);
    if let Some(search) = search {
        command.arg(search);
    }
    command.output().unwrap()
}

fn pending_report(
    movements: &PathBuf,
    history: &PathBuf,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["conciliacion", "reporte-documentos", "pendientes"])
        .arg(movements)
        .arg(history)
        .args([bank_start, bank_end, date_start, date_end])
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
fn lists_bank_movements_and_derives_latest_definitive_situation() {
    let dir = workdir();
    let (movements, history) = write_inputs(&dir);
    let result = query(&movements, &history, None);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        REPORT_HEADERS
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get(0), Some("011"));
    assert_eq!(rows[0].get(2), Some("CH-1234"));
    assert_eq!(rows[0].get(7), Some("C"));
    assert_eq!(rows[1].get(2), Some("ND-AB-9"));
    assert_eq!(rows[1].get(7), Some("P"));
    assert_eq!(rows[2].get(0), Some("022"));
    assert_eq!(rows[2].get(7), Some("P"));

    let found = query(&movements, &history, Some("ab-9"));
    assert!(found.status.success());
    let rows: Vec<_> = csv::Reader::from_reader(found.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(2), Some("ND-AB-9"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_accounting_movement_dates() {
    let dir = workdir();
    let (movements, history) = write_inputs(&dir);
    let contents = fs::read_to_string(&movements).unwrap();
    fs::write(&movements, contents.replace("2025-01-03", "2024-12-03")).unwrap();
    let result = query(&movements, &history, None);
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("invalid accounting bank movement date")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pending_accounting_report_filters_latest_status_bank_and_voucher_date() {
    let dir = workdir();
    let (movements, history) = write_inputs(&dir);
    let result = pending_report(
        &movements,
        &history,
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        REPORT_HEADERS
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(0), Some("011"));
    assert_eq!(rows[0].get(2), Some("ND-AB-9"));
    assert_eq!(rows[0].get(3), Some("2025-01-03"));
    assert_eq!(rows[0].get(7), Some("P"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renders_pending_accounting_movements_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let dir = workdir();
    let (movements, history) = write_inputs(&dir);
    let report_csv = dir.join("pending-report.csv");
    let pdf = dir.join("pending-report.pdf");
    let result = pending_report(
        &movements,
        &history,
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(&report_csv, result.stdout).unwrap();

    let compile = Command::new("typst")
        .args([
            "compile",
            "--root",
            "/",
            "--input",
            &format!("data={}", report_csv.display()),
            "--input",
            "bank-start=011",
            "--input",
            "bank-end=011",
            "--input",
            "date-start=2025-01-01",
            "--input",
            "date-end=2025-01-31",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/reports/movimientos-pendientes-conciliacion.typ"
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
        "Movimientos contables pendientes de conciliación",
        "Bancos: 011 a 011",
        "ND-AB-9",
        "25.00",
        "Pendiente",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}
