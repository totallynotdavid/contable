use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

const STATE_HEADER: &str = "record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result,statement_situation\n";
const LEGACY_STATE_HEADER: &str = "record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result\n";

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
        "contable-conciliacion-estado-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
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
    definitive_with_initial(dir, history, statement, manual_pairs, None)
}

fn definitive_with_initial(
    dir: &Path,
    history: &Path,
    statement: &str,
    manual_pairs: Option<&Path>,
    initial_entries: Option<&Path>,
) -> Output {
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
    } else if initial_entries.is_some() {
        command.arg("-");
    }
    if let Some(path) = initial_entries {
        command.arg(path);
    }
    command.output().unwrap()
}

fn compare(dir: &Path, history: &Path, statement: &str, initial_entries: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args([
        "conciliacion",
        "comparar",
        dir.join("bank-accounts.csv").to_str().unwrap(),
        dir.join("document-types.csv").to_str().unwrap(),
        dir.join("statements.csv").to_str().unwrap(),
        dir.join("statement-movements.csv").to_str().unwrap(),
        dir.join("accounting-movements.csv").to_str().unwrap(),
        "011",
        statement,
        "-",
        history.to_str().unwrap(),
    ]);
    if let Some(path) = initial_entries {
        command.arg(path);
    }
    command.output().unwrap()
}

fn transfer_pending(history: &Path, bank: &str, target_year: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconm01", history.to_str().unwrap(), bank, target_year])
        .output()
        .unwrap()
}

fn consult_control(history: &Path, query: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args([
        "conciliacion",
        "control",
        "consultar",
        history.to_str().unwrap(),
    ]);
    if let Some(query) = query {
        command.arg(query);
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

#[test]
fn consults_definitive_reconciliation_control_and_searches_its_rows() {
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
    fs::write(&history, &february.stdout).unwrap();

    let all = consult_control(&history, None);
    assert!(
        all.status.success(),
        "{}",
        String::from_utf8_lossy(&all.stderr)
    );
    assert_eq!(
        String::from_utf8(all.stdout).unwrap(),
        concat!(
            "bank,next_run,month,run,statement\n",
            "011,0003,2025-01,0001,000101\n",
            "011,0003,2025-02,0002,000102\n",
        )
    );

    let selected = consult_control(&history, Some("000102"));
    assert!(
        selected.status.success(),
        "{}",
        String::from_utf8_lossy(&selected.stderr)
    );
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        concat!(
            "bank,next_run,month,run,statement\n",
            "011,0003,2025-02,0002,000102\n",
        )
    );

    let mixed_case_history = dir.join("mixed-case-history.csv");
    let history_text = String::from_utf8(fs::read(&history).unwrap()).unwrap();
    fs::write(&mixed_case_history, history_text.replace("011", "BankA")).unwrap();
    let case_insensitive = consult_control(&mixed_case_history, Some("bAnKa"));
    assert!(
        case_insensitive.status.success(),
        "{}",
        String::from_utf8_lossy(&case_insensitive.stderr)
    );
    assert_eq!(
        String::from_utf8(case_insensitive.stdout).unwrap(),
        concat!(
            "bank,next_run,month,run,statement\n",
            "BankA,0003,2025-01,0001,000101\n",
            "BankA,0003,2025-02,0002,000102\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn carries_manual_situation_and_reads_legacy_history_without_it() {
    let dir = temp_dir();
    write_inputs(&dir);
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
            "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00,R\n",
            "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00,P\n",
        ),
    )
    .unwrap();
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, LEGACY_STATE_HEADER).unwrap();

    let january = definitive(&dir, &history, "000101", None);
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_rows = rows(&january.stdout);
    let manual_item = january_rows
        .iter()
        .find(|row| row[0] == "ROW" && row[5] == "ESTADO" && row[6] == "1")
        .unwrap();
    assert_eq!(manual_item[22], "REQUIERE_MANUAL");
    assert_eq!(manual_item[23], "R");
    fs::write(&history, &january.stdout).unwrap();

    fs::write(dir.join("statements.csv"), TWO_MONTH_STATEMENTS).unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
            "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00,R\n",
            "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00,P\n",
            "011,000102,1,2025-02-03,Nota de cargo,ND,AB-2,25.00,P\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        TWO_MONTH_ACCOUNTING_MOVEMENTS,
    )
    .unwrap();

    let february = compare(&dir, &history, "000102", None);
    assert!(
        february.status.success(),
        "{}",
        String::from_utf8_lossy(&february.stderr)
    );
    let carried = rows(&february.stdout)
        .into_iter()
        .find(|row| row[3] == "CF:2025-01:000101:1")
        .unwrap();
    assert_eq!(carried[18], "PENDIENTE");
    assert_eq!(carried[19], "REQUIERE_MANUAL");
    assert_eq!(carried[20], "R");

    let mut reader = csv::Reader::from_reader(january.stdout.as_slice());
    let mut legacy = csv::Writer::from_writer(Vec::new());
    legacy
        .write_record(reader.headers().unwrap().iter().take(23))
        .unwrap();
    for record in reader.records() {
        let mut fields: Vec<_> = record.unwrap().iter().take(23).map(str::to_owned).collect();
        if fields[22] == "REQUIERE_MANUAL" {
            fields[22] = "SIN_COINCIDENCIA".to_owned();
        }
        legacy.write_record(fields).unwrap();
    }
    let legacy_history = dir.join("legacy-history.csv");
    fs::write(&legacy_history, legacy.into_inner().unwrap()).unwrap();
    let legacy_comparison = compare(&dir, &legacy_history, "000102", None);
    assert!(
        legacy_comparison.status.success(),
        "{}",
        String::from_utf8_lossy(&legacy_comparison.stderr)
    );
    let legacy_carried = rows(&legacy_comparison.stdout)
        .into_iter()
        .find(|row| row[3] == "CF:2025-01:000101:1")
        .unwrap();
    assert_eq!(legacy_carried[20], "P");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn next_month_comparison_carries_pending_items_from_both_sides() {
    let dir = temp_dir();
    write_inputs(&dir);
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, STATE_HEADER).unwrap();
    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000101,1,2025-01-03,Cheque 1111,CH,1111,50.00\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-15,01,000001,0001,10401,MN,H,CH,00002222,,25.00\n",
        ),
    )
    .unwrap();

    let january = definitive(&dir, &history, "000101", None);
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_rows = rows(&january.stdout);
    assert_eq!(january_rows[1][5], "ESTADO");
    assert_eq!(january_rows[2][5], "CONTABLE");
    fs::write(&history, &january.stdout).unwrap();

    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000102,2025-02-01,2025-02-28,2025-02-28,75.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000102,1,2025-02-03,Cheque 2222,CH,2222,25.00\n",
            "011,000102,2,2025-02-04,Nota de cargo,ND,AB-2,50.00\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-02,2025-02-05,01,000002,0001,10401,MN,H,ND,AB-2,2025-02-04,50.00\n",
        ),
    )
    .unwrap();

    let preview = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "comparar",
            dir.join("bank-accounts.csv").to_str().unwrap(),
            dir.join("document-types.csv").to_str().unwrap(),
            dir.join("statements.csv").to_str().unwrap(),
            dir.join("statement-movements.csv").to_str().unwrap(),
            dir.join("accounting-movements.csv").to_str().unwrap(),
            "011",
            "000102",
            "-",
            history.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let preview_rows = rows(&preview.stdout);
    assert_eq!(preview_rows.len(), 3);
    assert_eq!(preview_rows[0][2], "CONCILIADO");
    assert_eq!(preview_rows[0][10], "000001");
    assert_eq!(preview_rows[0][12], "2025-01-15");
    assert_eq!(preview_rows[1][2], "CONCILIADO");
    assert_eq!(preview_rows[1][10], "000002");
    assert_eq!(preview_rows[2][2], "ESTADO");
    assert!(preview_rows[2][3].starts_with("CF:2025-01:000101:"));
    assert_eq!(preview_rows[2][4], "2025-01-03");

    let february = definitive(&dir, &history, "000102", None);
    assert!(
        february.status.success(),
        "{}",
        String::from_utf8_lossy(&february.stderr)
    );
    let february_rows = rows(&february.stdout);
    assert_eq!(february_rows.len(), 7);
    assert_eq!(february_rows[3][0..4], ["RUN", "011", "2025-02", "0002"]);
    let carried_statement = february_rows
        .iter()
        .find(|row| row[0] == "ROW" && row[2] == "2025-02" && row[5] == "ESTADO")
        .unwrap();
    assert!(carried_statement[6].starts_with("CF:2025-01:000101:"));

    let february_history = dir.join("february-history.csv");
    fs::write(&february_history, &february.stdout).unwrap();
    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000103,2025-03-01,2025-03-31,2025-03-31,0.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    )
    .unwrap();
    let march = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "comparar",
            dir.join("bank-accounts.csv").to_str().unwrap(),
            dir.join("document-types.csv").to_str().unwrap(),
            dir.join("statements.csv").to_str().unwrap(),
            dir.join("statement-movements.csv").to_str().unwrap(),
            dir.join("accounting-movements.csv").to_str().unwrap(),
            "011",
            "000103",
            "-",
            february_history.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        march.status.success(),
        "{}",
        String::from_utf8_lossy(&march.stderr)
    );
    let march_rows = rows(&march.stdout);
    assert_eq!(march_rows.len(), 1);
    assert_eq!(march_rows[0][2], "ESTADO");
    assert_eq!(march_rows[0][3], carried_statement[6]);

    fs::write(
        dir.join("accounting-movements.csv"),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-03,2025-03-05,01,000003,0001,10401,MN,H,ND,AB-3,2025-03-03,50.00\n",
        ),
    )
    .unwrap();
    let manual_pairs = dir.join("manual-pairs.csv");
    fs::write(
        &manual_pairs,
        concat!(
            "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n",
            "011,000103,",
            "CF:2025-01:000101:1,01,000003,0001\n",
        ),
    )
    .unwrap();
    let manual_carry = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "comparar",
            dir.join("bank-accounts.csv").to_str().unwrap(),
            dir.join("document-types.csv").to_str().unwrap(),
            dir.join("statements.csv").to_str().unwrap(),
            dir.join("statement-movements.csv").to_str().unwrap(),
            dir.join("accounting-movements.csv").to_str().unwrap(),
            "011",
            "000103",
            manual_pairs.to_str().unwrap(),
            february_history.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        manual_carry.status.success(),
        "{}",
        String::from_utf8_lossy(&manual_carry.stderr)
    );
    let manual_rows = rows(&manual_carry.stdout);
    assert_eq!(manual_rows.len(), 1);
    assert_eq!(manual_rows[0][2], "CONCILIADO");
    assert_eq!(manual_rows[0][3], carried_statement[6]);
    assert_eq!(manual_rows[0][19], "MANUAL");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn initial_entries_seed_the_first_run_and_later_use_the_history_carry() {
    let dir = temp_dir();
    write_inputs(&dir);
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, STATE_HEADER).unwrap();
    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,2025-01-01,2025-01-31,2025-01-31,25.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000101,1,2025-01-03,Cheque 1234,CH,1234,25.00\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    )
    .unwrap();
    let initial_entries = dir.join("initial-entries.csv");
    fs::write(
        &initial_entries,
        concat!(
            "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n",
            "011,2024-12-31,90,120001,0001,10401,MN,H,CH,00001234,2024-12-20,Cheque,25.00,P\n",
            "011,2024-12-31,90,120001,0002,10401,MN,H,CH,00005678,2024-12-21,Cheque,50.00,P\n",
        ),
    )
    .unwrap();

    let stale_entries = dir.join("stale-initial-entries.csv");
    fs::write(
        &stale_entries,
        concat!(
            "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n",
            "011,2024-11-30,90,110001,0001,10401,MN,H,CH,00001234,2024-11-20,Cheque,25.00,P\n",
        ),
    )
    .unwrap();
    let stale = definitive_with_initial(&dir, &history, "000101", None, Some(&stale_entries));
    assert!(!stale.status.success());
    assert!(String::from_utf8_lossy(&stale.stderr).contains("must be dated in 2024-12"));
    assert!(stale.stdout.is_empty());

    let preview = compare(&dir, &history, "000101", Some(&initial_entries));
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let preview_rows = rows(&preview.stdout);
    assert_eq!(preview_rows[0][2], "CONCILIADO");
    assert_eq!(preview_rows[0][9], "90");
    assert_eq!(preview_rows[0][10], "120001");
    assert_eq!(preview_rows[0][11], "0001");
    assert_eq!(fs::read_to_string(&history).unwrap(), STATE_HEADER);

    let january = definitive_with_initial(&dir, &history, "000101", None, Some(&initial_entries));
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_rows = rows(&january.stdout);
    assert_eq!(january_rows.len(), 3);
    assert_eq!(january_rows[1][5], "CONCILIADO");
    assert_eq!(january_rows[1][12], "90");
    assert_eq!(january_rows[1][13], "120001");
    assert_eq!(january_rows[1][14], "0001");
    assert_eq!(january_rows[1][21], "CANCELADO");
    assert_eq!(january_rows[2][5], "CONTABLE");
    assert_eq!(january_rows[2][12], "90");
    assert_eq!(january_rows[2][13], "120001");
    assert_eq!(january_rows[2][14], "0002");
    fs::write(&history, &january.stdout).unwrap();

    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000102,2025-02-01,2025-02-28,2025-02-28,50.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000102,1,2025-02-03,Cheque 5678,CH,5678,50.00\n",
        ),
    )
    .unwrap();
    let february = definitive_with_initial(&dir, &history, "000102", None, Some(&stale_entries));
    assert!(
        february.status.success(),
        "{}",
        String::from_utf8_lossy(&february.stderr)
    );
    let february_row = rows(&february.stdout)
        .into_iter()
        .find(|row| row[0] == "ROW" && row[2] == "2025-02")
        .unwrap();
    assert_eq!(february_row[5], "CONCILIADO");
    assert_eq!(february_row[12], "90");
    assert_eq!(february_row[13], "120001");
    assert_eq!(february_row[14], "0002");
    assert_eq!(february_row[15], "2024-12-31");
    assert_eq!(february_row[21], "CANCELADO");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn annual_transfer_requires_a_december_run_and_authorizes_new_year_carry() {
    let dir = temp_dir();
    write_inputs(&dir);
    let history = dir.join("reconciliation-history.csv");
    fs::write(&history, STATE_HEADER).unwrap();
    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000100,2024-11-01,2024-11-30,2024-11-30,25.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000100,1,2024-11-03,Cheque 1111,CH,1111,25.00\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("accounting-movements.csv"),
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    )
    .unwrap();

    let november = definitive(&dir, &history, "000100", None);
    assert!(
        november.status.success(),
        "{}",
        String::from_utf8_lossy(&november.stderr)
    );
    fs::write(&history, &november.stdout).unwrap();
    let history_before_early_transfer = fs::read(&history).unwrap();
    let too_early = transfer_pending(&history, "011", "2025");
    assert!(!too_early.status.success());
    assert!(String::from_utf8_lossy(&too_early.stderr).contains("2024-12"));
    assert!(too_early.stdout.is_empty());
    assert_eq!(fs::read(&history).unwrap(), history_before_early_transfer);

    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,2024-12-01,2024-12-31,2024-12-31,25.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        concat!(
            "bank,statement,item,date,reference,document_type,document_number,amount\n",
            "011,000101,1,2024-12-03,Cheque 1234,CH,1234,25.00\n",
        ),
    )
    .unwrap();
    let december = definitive(&dir, &history, "000101", None);
    assert!(
        december.status.success(),
        "{}",
        String::from_utf8_lossy(&december.stderr)
    );
    fs::write(&history, &december.stdout).unwrap();

    fs::write(
        dir.join("statements.csv"),
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000102,2025-01-01,2025-01-31,2025-01-31,0.00,0.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("statement-movements.csv"),
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
    )
    .unwrap();
    let without_transfer = compare(&dir, &history, "000102", None);
    assert!(!without_transfer.status.success());
    assert!(
        String::from_utf8_lossy(&without_transfer.stderr).contains("require transfer into 2025")
    );
    assert!(without_transfer.stdout.is_empty());

    let history_before_transfer = fs::read(&history).unwrap();
    let transferred = transfer_pending(&history, "011", "2025");
    assert!(
        transferred.status.success(),
        "{}",
        String::from_utf8_lossy(&transferred.stderr)
    );
    let transfer_rows = rows(&transferred.stdout);
    let transfer = transfer_rows
        .iter()
        .find(|row| row[0] == "TRANSFER")
        .unwrap();
    assert_eq!(transfer[1], "011");
    assert_eq!(transfer[2], "2025-01");
    assert_eq!(transfer[3], "0002");
    assert_eq!(transfer[4], "000101");
    assert_eq!(fs::read(&history).unwrap(), history_before_transfer);
    fs::write(&history, &transferred.stdout).unwrap();

    let history_before_duplicate = fs::read(&history).unwrap();
    let duplicate = transfer_pending(&history, "011", "2025");
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already transferred"));
    assert_eq!(fs::read(&history).unwrap(), history_before_duplicate);

    let january = compare(&dir, &history, "000102", None);
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_row = rows(&january.stdout).remove(0);
    assert_eq!(january_row[2], "ESTADO");
    assert_eq!(january_row[3], "CF:2024-12:000101:1");
    assert_eq!(january_row[18], "PENDIENTE");

    let undo = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "desconciliar",
            history.to_str().unwrap(),
            "011",
            "ultima",
            "N",
        ])
        .output()
        .unwrap();
    assert!(
        undo.status.success(),
        "{}",
        String::from_utf8_lossy(&undo.stderr)
    );
    assert!(rows(&undo.stdout).iter().all(|row| row[0] != "TRANSFER"));
    fs::remove_dir_all(dir).unwrap();
}
