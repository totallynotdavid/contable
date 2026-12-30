use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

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

fn workdir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("contable-ctconr04-{}-{id}", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary directory {}: {error}", dir.display()),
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

fn accounting_row(
    bank: &str,
    month: &str,
    run: &str,
    statement: &str,
    doc_type: &str,
    document: &str,
    side: &str,
    amount: &str,
) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "CONTABLE".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000004".to_owned();
    row[14] = "0001".to_owned();
    row[15] = format!("{month}-06");
    row[16] = side.to_owned();
    row[17] = doc_type.to_owned();
    row[18] = document.to_owned();
    row[19] = format!("{month}-05");
    row[20] = amount.to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "SIN_COINCIDENCIA".to_owned();
    row
}

fn statement_row(
    bank: &str,
    month: &str,
    run: &str,
    statement: &str,
    doc_type: &str,
    document: &str,
    side: &str,
    amount: &str,
) -> Vec<String> {
    let mut row = history_row(bank, month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "ESTADO".to_owned();
    row[6] = "2".to_owned();
    row[7] = format!("{month}-07");
    row[8] = side.to_owned();
    row[9] = doc_type.to_owned();
    row[10] = document.to_owned();
    row[11] = amount.to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "SIN_COINCIDENCIA".to_owned();
    row[23] = "P".to_owned();
    row
}

fn fixture() -> (PathBuf, PathBuf, PathBuf) {
    let dir = workdir();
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
    let history = dir.join("reconciliation-history.csv");
    let mut writer = csv::Writer::from_path(&history).unwrap();
    writer.write_record(HISTORY_HEADERS).unwrap();
    let mut rows = [
        run_row("011", "2025-01", "0001", "000101"),
        accounting_row("011", "2025-01", "0001", "000101", "CH", "OLD", "H", "1.00"),
        run_row("011", "2025-02", "0002", "000102"),
        accounting_row(
            "011", "2025-02", "0002", "000102", "CH", "CH-BOOK", "H", "100.00",
        ),
        statement_row(
            "011", "2025-02", "0002", "000102", "CH", "CH-BANK", "H", "50.00",
        ),
        accounting_row(
            "011", "2025-02", "0002", "000102", "ND", "ND-BOOK", "H", "10.00",
        ),
        statement_row(
            "011", "2025-02", "0002", "000102", "ND", "ND-BANK", "H", "20.00",
        ),
        accounting_row(
            "011", "2025-02", "0002", "000102", "NA", "NA-BOOK", "D", "60.00",
        ),
        statement_row(
            "011", "2025-02", "0002", "000102", "EN", "EN-BANK", "D", "70.00",
        ),
        accounting_row(
            "011", "2025-02", "0002", "000102", "XC", "XC-BOOK", "H", "2.00",
        ),
        statement_row(
            "011", "2025-02", "0002", "000102", "XA", "XA-BANK", "D", "3.00",
        ),
        run_row("022", "2025-02", "0001", "000201"),
        statement_row(
            "022", "2025-02", "0001", "000201", "CH", "US-CH", "H", "9.00",
        ),
    ];
    rows[3][19].clear();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
    (dir, history, banks)
}

fn report(history: &Path, banks: &Path, currency: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["conciliacion", "reportes", "pendientes-rubro"])
        .arg(history)
        .arg(banks)
        .args([currency, start, end])
        .output()
        .unwrap()
}

fn legacy_report(history: &Path, banks: &Path, currency: &str, start: &str, end: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconr04"])
        .arg(history)
        .arg(banks)
        .args([currency, start, end])
        .output()
        .unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn legacy_ctconr04_alias_routes_to_the_same_report() {
    let (_dir, history, banks) = fixture();
    let current = report(&history, &banks, "MN", "011", "011");
    let history_before = fs::read(&history).unwrap();
    let banks_before = fs::read(&banks).unwrap();
    let legacy = legacy_report(&history, &banks, "MN", "011", "011");

    assert!(current.status.success());
    assert!(legacy.status.success());
    assert_eq!(legacy.stdout, current.stdout);
    assert_eq!(fs::read(&history).unwrap(), history_before);
    assert_eq!(fs::read(&banks).unwrap(), banks_before);
}

#[test]
fn groups_latest_pending_rows_by_table_16_rubric_and_renders_typst() {
    let (dir, history, banks) = fixture();
    let output = report(&history, &banks, "MN", "011", "011");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|field| field == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows[0].get(index("record_type")), Some("criteria"));
    let details = rows
        .iter()
        .filter(|row| row.get(index("record_type")) == Some("detail"))
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 8);
    assert!(
        details
            .iter()
            .all(|row| row.get(index("bank")) == Some("011"))
    );
    assert!(
        details
            .iter()
            .all(|row| row.get(index("month")) == Some("2025-02"))
    );
    assert!(
        !details
            .iter()
            .any(|row| row.get(index("document_number")) == Some("OLD"))
    );

    let rubrics = details
        .iter()
        .map(|row| row.get(index("rubro")).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        rubrics,
        ["014", "016", "022", "024", "026", "032", "034", "036"]
    );
    let book_check = details
        .iter()
        .find(|row| row.get(index("document_number")) == Some("CH-BOOK"))
        .unwrap();
    assert_eq!(book_check.get(index("rubro")), Some("014"));
    assert_eq!(book_check.get(index("debit")), Some("0.00"));
    assert_eq!(book_check.get(index("credit")), Some("100.00"));
    assert_eq!(book_check.get(index("movement_date")), Some("2025-02-06"));
    assert_eq!(book_check.get(index("document_date")), Some(""));
    let book_deposit = details
        .iter()
        .find(|row| row.get(index("document_number")) == Some("NA-BOOK"))
        .unwrap();
    assert_eq!(book_deposit.get(index("rubro")), Some("034"));
    assert_eq!(book_deposit.get(index("debit")), Some("60.00"));

    let total = rows
        .iter()
        .find(|row| row.get(index("record_type")) == Some("bank_total"))
        .unwrap();
    assert_eq!(total.get(index("item_count")), Some("8"));
    assert_eq!(total.get(index("debit")), Some("133.00"));
    assert_eq!(total.get(index("credit")), Some("182.00"));

    let report_csv = dir.join("pending-by-rubric.csv");
    fs::write(&report_csv, &output.stdout).unwrap();
    if available("typst", &["--version"]) {
        let pdf = dir.join("pending-by-rubric.pdf");
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", report_csv.display()))
            .arg("--input")
            .arg("currency=MN")
            .arg("--input")
            .arg("bank-start=011")
            .arg("--input")
            .arg("bank-end=011")
            .arg(format!(
                "{}/reports/pendientes-rubro.typ",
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
        assert!(fs::metadata(&pdf).unwrap().len() > 0);
        if available("pdftotext", &["-v"]) {
            let extracted = Command::new("pdftotext")
                .args(["-layout"])
                .arg(&pdf)
                .arg("-")
                .output()
                .unwrap();
            assert!(
                extracted.status.success(),
                "{}",
                String::from_utf8_lossy(&extracted.stderr)
            );
            let text = String::from_utf8_lossy(&extracted.stdout);
            assert!(
                text.contains("Pendientes de conciliación por rubro"),
                "{text}"
            );
            assert!(text.contains("PARIDAD PARCIAL"), "{text}");
            assert!(text.contains("cheques cancelados (012)"), "{text}");
            assert!(text.contains("regularizaciones manuales (092)"), "{text}");
            assert!(
                text.contains("Cheques girados pendientes de cobro"),
                "{text}"
            );
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_bank_range_and_currency() {
    let (dir, history, banks) = fixture();
    for (currency, start, end, expected) in [
        (
            "MN",
            "022",
            "011",
            "bank range must be nonempty and ordered",
        ),
        ("EUR", "011", "022", "currency must be MN or US"),
    ] {
        let output = report(&history, &banks, currency, start, end);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
