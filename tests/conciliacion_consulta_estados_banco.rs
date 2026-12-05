use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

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
            "contable-consulta-estados-banco-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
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
        command.args(["conciliacion", "consultas", "movimientos-estado-banco"]);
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
}
