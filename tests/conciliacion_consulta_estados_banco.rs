use std::{
    fs,
    path::PathBuf,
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

const REPORT_HEADERS: [&str; 8] = [
    "bank",
    "statement",
    "item",
    "date",
    "document",
    "situation",
    "side",
    "amount",
];

struct Fixture {
    dir: PathBuf,
    banks: PathBuf,
    types: PathBuf,
    statements: PathBuf,
    movements: PathBuf,
    history: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctconc02-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self {
            banks: dir.join("bank-accounts.csv"),
            types: dir.join("document-types.csv"),
            statements: dir.join("statements.csv"),
            movements: dir.join("statement-movements.csv"),
            history: dir.join("history.csv"),
            dir,
        };
        fs::write(
            &fixture.banks,
            concat!(
                "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
                "011,Cuenta corriente,Banco,123456,MN,002,1,,10401\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.types,
            concat!(
                "table,code,name,side\n",
                "15,CH,Cheque,H\n",
                "15,ND,Nota de débito,H\n",
                "15,EN,Entrega,D\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.statements,
            concat!(
                "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
                "011,000101,2025-01-01,2025-01-31,2025-01-31,70.00,0.00,\n",
                "011,000201,2025-02-01,2025-02-28,2025-02-28,0.00,50.00,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.movements,
            concat!(
                "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
                "011,000101,0001,2025-01-02,Cheque 1234,CH,1234,50.00,P\n",
                "011,000101,0002,2025-01-03,Nota de débito,ND,AB-9,20.00,P\n",
                "011,000201,0001,2025-02-06,Entrega,EN,DEP-1,50.00,P\n",
            ),
        )
        .unwrap();
        fixture.write_history();
        fixture
    }

    fn write_history(&self) {
        let mut writer = csv::Writer::from_path(&self.history).unwrap();
        writer.write_record(HISTORY_HEADERS).unwrap();
        writer
            .write_record(run_row("2025-01", "0001", "000101"))
            .unwrap();
        writer
            .write_record(pending_statement_row("2025-01", "0001", "000101"))
            .unwrap();
        writer
            .write_record(run_row("2025-02", "0002", "000201"))
            .unwrap();
        writer
            .write_record(matched_carried_statement_row())
            .unwrap();
        writer.flush().unwrap();
    }

    fn query(&self, search: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
        command.arg("ctconc02");
        command
            .arg(&self.banks)
            .arg(&self.types)
            .arg(&self.statements)
            .arg(&self.movements)
            .arg(&self.history);
        if let Some(search) = search {
            command.arg(search);
        }
        command.output().unwrap()
    }

    fn report(&self, bank_start: &str, bank_end: &str, date_start: &str, date_end: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "reporte-documentos", "estado-cuenta"])
            .arg(&self.banks)
            .arg(&self.types)
            .arg(&self.statements)
            .arg(&self.movements)
            .arg(&self.history)
            .args([bank_start, bank_end, date_start, date_end])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn history_row(month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = vec![String::new(); HISTORY_HEADERS.len()];
    row[1] = "011".to_owned();
    row[2] = month.to_owned();
    row[3] = run.to_owned();
    row[4] = statement.to_owned();
    row
}

fn run_row(month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row(month, run, statement);
    row[0] = "RUN".to_owned();
    row
}

fn pending_statement_row(month: &str, run: &str, statement: &str) -> Vec<String> {
    let mut row = history_row(month, run, statement);
    row[0] = "ROW".to_owned();
    row[5] = "ESTADO".to_owned();
    row[6] = "0001".to_owned();
    row[7] = "2025-01-02".to_owned();
    row[8] = "H".to_owned();
    row[9] = "CH".to_owned();
    row[10] = "1234".to_owned();
    row[11] = "50.00".to_owned();
    row[21] = "PENDIENTE".to_owned();
    row[22] = "SIN_COINCIDENCIA".to_owned();
    row[23] = "P".to_owned();
    row
}

fn matched_carried_statement_row() -> Vec<String> {
    let mut row = history_row("2025-02", "0002", "000201");
    row[0] = "ROW".to_owned();
    row[5] = "CONCILIADO".to_owned();
    row[6] = "CF:2025-01:000101:0001".to_owned();
    row[7] = "2025-01-02".to_owned();
    row[8] = "H".to_owned();
    row[9] = "CH".to_owned();
    row[10] = "1234".to_owned();
    row[11] = "50.00".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000004".to_owned();
    row[14] = "0001".to_owned();
    row[15] = "2025-02-12".to_owned();
    row[16] = "H".to_owned();
    row[17] = "CH".to_owned();
    row[18] = "1234".to_owned();
    row[19] = "2025-02-12".to_owned();
    row[20] = "50.00".to_owned();
    row[21] = "CANCELADO".to_owned();
    row[22] = "COINCIDE".to_owned();
    row[23] = "P".to_owned();
    row
}

#[test]
fn lists_statement_movements_with_carried_reconciliation_status() {
    let fixture = Fixture::new();
    let source_paths = [
        &fixture.banks,
        &fixture.types,
        &fixture.statements,
        &fixture.movements,
        &fixture.history,
    ];
    let source_before = source_paths
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();
    let result = fixture.query(None);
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
    assert_eq!(rows[0].get(1), Some("000101"));
    assert_eq!(rows[0].get(2), Some("0001"));
    assert_eq!(rows[0].get(4), Some("CH-1234"));
    assert_eq!(rows[0].get(5), Some("C"));
    assert_eq!(rows[1].get(1), Some("000101"));
    assert_eq!(rows[1].get(5), Some("P"));
    assert_eq!(rows[2].get(1), Some("000201"));
    assert_eq!(rows[2].get(5), Some("P"));

    let found = fixture.query(Some("dep-1"));
    assert!(found.status.success());
    let rows: Vec<_> = csv::Reader::from_reader(found.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(4), Some("EN-DEP-1"));
    for (path, original) in source_paths.iter().zip(source_before) {
        assert_eq!(fs::read(path).unwrap(), original);
    }
}

#[test]
fn report_filters_statement_movements_by_bank_and_movement_date() {
    let fixture = Fixture::new();
    let result = fixture.report("011", "011", "2025-01-01", "2025-01-31");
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
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(1), Some("000101"));
    assert_eq!(rows[0].get(4), Some("CH-1234"));
    assert_eq!(rows[0].get(5), Some("C"));
    assert_eq!(rows[1].get(1), Some("000101"));
    assert_eq!(rows[1].get(4), Some("ND-AB-9"));
    assert_eq!(rows[1].get(5), Some("P"));

    let excluded = fixture.report("012", "099", "2025-01-01", "2025-01-31");
    assert!(
        excluded.status.success(),
        "{}",
        String::from_utf8_lossy(&excluded.stderr)
    );
    let rows: Vec<_> = csv::Reader::from_reader(excluded.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert!(rows.is_empty());
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn renders_statement_movement_report_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let fixture = Fixture::new();
    let report_csv = fixture.dir.join("statement-movement-report.csv");
    let pdf = fixture.dir.join("statement-movement-report.pdf");
    let result = fixture.report("011", "011", "2025-01-01", "2025-01-31");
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
                "/reports/movimientos-estado-cuenta-conciliacion.typ"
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
        "Movimientos del estado de cuenta",
        "Bancos: 011 a 011",
        "ND-AB-9",
        "50.00",
        "20.00",
        "Pendiente",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
}
