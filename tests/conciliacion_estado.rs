use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const STATE_HEADER: &str = "record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result\n";

const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,100.00,0.00,\n",
);

const STATEMENT_MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00\n",
    "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00\n",
);

const ACCOUNTING_MOVEMENTS: &str = concat!(
    "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    "011,2025-01,2025-01-14,01,000001,0001,10401,MN,H,CH,00001234,,50.00\n",
    "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,99991234,,50.00\n",
);

const TWO_MONTH_STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,100.00,0.00,\n",
    "011,000102,2025-02-01,2025-02-28,2025-02-28,25.00,0.00,\n",
);

const TWO_MONTH_STATEMENT_MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00\n",
    "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00\n",
    "011,000102,1,2025-02-03,Nota de cargo,ND,AB-2,25.00\n",
);

const TWO_MONTH_ACCOUNTING_MOVEMENTS: &str = concat!(
    "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    "011,2025-01,2025-01-14,01,000001,0001,10401,MN,H,CH,00001234,,50.00\n",
    "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,CH,99991234,,50.00\n",
    "011,2025-02,2025-02-05,01,000003,0001,10401,MN,H,ND,AB-2,2025-02-03,25.00\n",
);

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-conciliacion-estado-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn write_inputs(dir: &Path) {
    fs::write(
        dir.join("bank-accounts.csv"),
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta corriente,Banco,123456,MN,002,1,,10401\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("document-types.csv"),
        concat!(
            "table,code,name,side\n",
            "15,CH,Cheque,H\n",
            "15,EN,Entrega,D\n",
            "15,ND,Nota de cargo,H\n",
        ),
    )
    .unwrap();
    fs::write(dir.join("statements.csv"), STATEMENTS).unwrap();
    fs::write(dir.join("statement-movements.csv"), STATEMENT_MOVEMENTS).unwrap();
    fs::write(dir.join("accounting-movements.csv"), ACCOUNTING_MOVEMENTS).unwrap();
}

fn definitive(dir: &Path, history: &Path, statement: &str, manual_pairs: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args([
        "conciliacion",
        "definitivo",
        dir.join("bank-accounts.csv").to_str().unwrap(),
        dir.join("document-types.csv").to_str().unwrap(),
        dir.join("statements.csv").to_str().unwrap(),
        dir.join("statement-movements.csv").to_str().unwrap(),
        dir.join("accounting-movements.csv").to_str().unwrap(),
        "011",
        statement,
        history.to_str().unwrap(),
    ]);
    if let Some(path) = manual_pairs {
        command.arg(path);
    }
    command.output().unwrap()
}

fn rows(bytes: &[u8]) -> Vec<Vec<String>> {
    csv::Reader::from_reader(bytes)
        .records()
        .map(|row| row.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

#[test]
fn definitive_runs_are_snapshotted_and_manual_matches_can_be_kept_and_reused() {
    let dir = temp_dir();
    write_inputs(&dir);
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, STATE_HEADER).unwrap();
    let original_history = fs::read(&history).unwrap();
    let manual_pairs = dir.join("manual-pairs.csv");
    fs::write(
        &manual_pairs,
        concat!(
            "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n",
            "011,000101,1,01,000001,0001\n",
        ),
    )
    .unwrap();

    let result = definitive(&dir, &history, "000101", Some(&manual_pairs));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&history).unwrap(), original_history);
    let first_rows = rows(&result.stdout);
    assert_eq!(first_rows.len(), 3);
    assert_eq!(
        first_rows[0][0..5],
        ["RUN", "011", "2025-01", "0001", "000101"]
    );
    assert_eq!(first_rows[1][5], "CONCILIADO");
    assert_eq!(first_rows[1][21..23], ["CANCELADO", "MANUAL"]);
    assert_eq!(first_rows[2][5], "CONCILIADO");
    assert_eq!(first_rows[2][21..23], ["CANCELADO", "COINCIDE"]);
    fs::write(&history, &result.stdout).unwrap();

    let repeated = definitive(&dir, &history, "000101", None);
    assert!(!repeated.status.success());
    assert!(
        String::from_utf8_lossy(&repeated.stderr)
            .contains("definitive month 2025-01 must follow the last definitive month 2025-01")
    );
    assert!(repeated.stdout.is_empty());

    let undo = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "desconciliar",
            history.to_str().unwrap(),
            "011",
            "ultima",
            "S",
        ])
        .output()
        .unwrap();
    assert!(
        undo.status.success(),
        "{}",
        String::from_utf8_lossy(&undo.stderr)
    );
    assert_eq!(fs::read(&history).unwrap(), result.stdout);
    let undo_rows = rows(&undo.stdout);
    assert_eq!(undo_rows.len(), 1);
    assert_eq!(undo_rows[0][0], "MANUAL");

    let after_undo = dir.join("after-undo.csv");
    fs::write(&after_undo, &undo.stdout).unwrap();
    let exported_pairs = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "manuales",
            "exportar",
            after_undo.to_str().unwrap(),
            "011",
            "000101",
        ])
        .output()
        .unwrap();
    assert!(exported_pairs.status.success());
    assert_eq!(
        String::from_utf8(exported_pairs.stdout.clone()).unwrap(),
        concat!(
            "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n",
            "011,000101,1,01,000001,0001\n",
        )
    );
    let pair_file = dir.join("retained-manual-pairs.csv");
    fs::write(&pair_file, exported_pairs.stdout).unwrap();

    let reclosed = definitive(&dir, &after_undo, "000101", Some(&pair_file));
    assert!(
        reclosed.status.success(),
        "{}",
        String::from_utf8_lossy(&reclosed.stderr)
    );
    let reclosed_rows = rows(&reclosed.stdout);
    assert_eq!(reclosed_rows.len(), 4);
    assert_eq!(reclosed_rows[1][0], "RUN");
    assert_eq!(reclosed_rows[1][3], "0001");
    assert_eq!(reclosed_rows[2][22], "MANUAL");
    assert_eq!(reclosed_rows[3][22], "COINCIDE");

    let reclosed_history = dir.join("reclosed.csv");
    fs::write(&reclosed_history, &reclosed.stdout).unwrap();
    let undo_all = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "desconciliar",
            reclosed_history.to_str().unwrap(),
            "011",
            "todas",
            "N",
        ])
        .output()
        .unwrap();
    assert!(undo_all.status.success());
    assert_eq!(String::from_utf8(undo_all.stdout).unwrap(), STATE_HEADER);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn definitive_run_numbers_follow_months_and_undo_restores_the_previous_number() {
    let dir = temp_dir();
    write_inputs(&dir);
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, STATE_HEADER).unwrap();

    let january = definitive(&dir, &history, "000101", None);
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    fs::write(&history, &january.stdout).unwrap();
    fs::write(dir.join("statements.csv"), TWO_MONTH_STATEMENTS).unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        TWO_MONTH_STATEMENT_MOVEMENTS,
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        TWO_MONTH_ACCOUNTING_MOVEMENTS,
    )
    .unwrap();

    let february = definitive(&dir, &history, "000102", None);
    assert!(
        february.status.success(),
        "{}",
        String::from_utf8_lossy(&february.stderr)
    );
    let february_rows = rows(&february.stdout);
    let february_run = february_rows
        .iter()
        .find(|row| row[0] == "RUN" && row[2] == "2025-02")
        .unwrap();
    assert_eq!(february_run[3], "0002");

    let closed = dir.join("closed.csv");
    fs::write(&closed, &february.stdout).unwrap();
    let undo = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "desconciliar",
            closed.to_str().unwrap(),
            "011",
            "ultima",
            "N",
        ])
        .output()
        .unwrap();
    assert!(undo.status.success());
    let undone_rows = rows(&undo.stdout);
    let january_run = undone_rows
        .iter()
        .find(|row| row[0] == "RUN" && row[2] == "2025-01")
        .unwrap();
    assert_eq!(january_run[3], "0001");

    let reopened = dir.join("reopened.csv");
    fs::write(&reopened, &undo.stdout).unwrap();
    let repeated_february = definitive(&dir, &reopened, "000102", None);
    assert!(
        repeated_february.status.success(),
        "{}",
        String::from_utf8_lossy(&repeated_february.stderr)
    );
    let repeated_rows = rows(&repeated_february.stdout);
    let repeated_run = repeated_rows
        .iter()
        .find(|row| row[0] == "RUN" && row[2] == "2025-02")
        .unwrap();
    assert_eq!(repeated_run[3], "0002");
    fs::remove_dir_all(dir).unwrap();
}
