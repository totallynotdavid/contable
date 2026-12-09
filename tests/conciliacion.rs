use std::{
    fs,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-conciliacion-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("cannot create temp dir {}: {error}", path.display()),
        }
    }
}

fn verify_statement_files(dir: &std::path::Path, statements: &str, movements: &str) -> Output {
    let banks = dir.join("bank-accounts.csv");
    let document_types = dir.join("document-types.csv");
    let statement_file = dir.join("statements.csv");
    let movement_file = dir.join("movements.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta corriente,Banco,123456,MN,002,1,,10401\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        concat!(
            "table,code,name,side\n",
            "15,CH,Cheque,H\n",
            "15,ND,Nota de débito,H\n",
            "15,EN,Entrega,D\n",
            "15,NA,Nota de abono,D\n",
            "15,XA,Extorno abono,D\n",
            "15,XC,Extorno cargo,H\n",
            "06,FA,Factura,\n",
        ),
    )
    .unwrap();
    fs::write(&statement_file, statements).unwrap();
    fs::write(&movement_file, movements).unwrap();
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "estados",
            "verificar",
            banks.to_str().unwrap(),
            document_types.to_str().unwrap(),
            statement_file.to_str().unwrap(),
            movement_file.to_str().unwrap(),
        ])
        .output()
        .unwrap()
}

fn accumulate_bank_movements(dir: &std::path::Path, journal: &str, month: &str) -> Output {
    let banks = dir.join("bank-accounts.csv");
    let accounts = dir.join("accounts.csv");
    let document_types = dir.join("document-types.csv");
    let journal_file = dir.join("journal.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta corriente,Banco,123456,MN,002,1,,10401\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,bank_reconciliation,requires_document_reference\n",
            "10401,Banco,A,S,S\n",
            "60101,Gasto,G,N,S\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        concat!(
            "table,code,name,side\n",
            "15,CH,Cheque,H\n",
            "15,ND,Nota de débito,H\n",
            "15,EN,Entrega,D\n",
            "15,NA,Nota de abono,D\n",
            "15,XA,Extorno abono,D\n",
            "15,XC,Extorno cargo,H\n",
            "06,FA,Factura,\n",
        ),
    )
    .unwrap();
    fs::write(&journal_file, journal).unwrap();
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "acumular",
            journal_file.to_str().unwrap(),
            accounts.to_str().unwrap(),
            banks.to_str().unwrap(),
            document_types.to_str().unwrap(),
            month,
        ])
        .output()
        .unwrap()
}

fn compare_bank_statement(
    dir: &std::path::Path,
    statements: &str,
    statement_movements: &str,
    accounting_movements: &str,
    manual_pairs: Option<&str>,
) -> Output {
    let banks = dir.join("bank-accounts.csv");
    let document_types = dir.join("document-types.csv");
    let statement_file = dir.join("statements.csv");
    let statement_movement_file = dir.join("statement-movements.csv");
    let accounting_movement_file = dir.join("accounting-movements.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta corriente,Banco,123456,MN,002,1,,10401\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        concat!(
            "table,code,name,side\n",
            "15,CH,Cheque,H\n",
            "15,ND,Nota de débito,H\n",
            "15,EN,Entrega,D\n",
            "15,NA,Nota de abono,D\n",
            "15,XA,Extorno abono,D\n",
            "15,XC,Extorno cargo,H\n",
            "06,FA,Factura,\n",
        ),
    )
    .unwrap();
    fs::write(&statement_file, statements).unwrap();
    fs::write(&statement_movement_file, statement_movements).unwrap();
    fs::write(&accounting_movement_file, accounting_movements).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args([
        "conciliacion",
        "comparar",
        banks.to_str().unwrap(),
        document_types.to_str().unwrap(),
        statement_file.to_str().unwrap(),
        statement_movement_file.to_str().unwrap(),
        accounting_movement_file.to_str().unwrap(),
        "011",
        "000101",
    ]);
    if let Some(manual_pairs) = manual_pairs {
        command.arg(manual_pairs);
    }
    command.output().unwrap()
}

const MANUAL_PAIR_STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,100.00,50.00,\n",
);
const MANUAL_PAIR_STATEMENT_MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00\n",
    "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00\n",
    "011,000101,3,2025-01-12,Depósito,EN,DEP-1,50.00\n",
);
const MANUAL_PAIR_ACCOUNTING_MOVEMENTS: &str = concat!(
    "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
    "011,2025-01,2025-01-14,01,000001,0001,10401,MN,H,CH,00001234,,50.00\n",
    "011,2025-01,2025-01-14,01,000002,0001,10401,MN,H,CH,99991234,,50.00\n",
    "011,2025-01,2025-01-15,01,000003,0001,10401,MN,H,CH,00005678,,60.00\n",
);
const MANUAL_PAIR_HEADER: &str =
    "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n";

fn compare_with_manual_pairs(dir: &std::path::Path, manual_pairs: &str) -> Output {
    let manual_pair_file = dir.join("manual-pairs.csv");
    fs::write(&manual_pair_file, manual_pairs).unwrap();
    compare_bank_statement(
        dir,
        MANUAL_PAIR_STATEMENTS,
        MANUAL_PAIR_STATEMENT_MOVEMENTS,
        MANUAL_PAIR_ACCOUNTING_MOVEMENTS,
        Some(manual_pair_file.to_str().unwrap()),
    )
}

fn manual_report(
    comparison: &std::path::Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["conciliacion", "reporte-documentos", "manuales"])
        .arg(comparison)
        .args([bank_start, bank_end, date_start, date_end])
        .output()
        .unwrap()
}

fn manual_comparison_file(dir: &std::path::Path) -> std::path::PathBuf {
    let output = compare_with_manual_pairs(
        dir,
        &format!("{MANUAL_PAIR_HEADER}011,000101,1,01,000002,0001\n"),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let comparison = dir.join("manual-comparison.csv");
    fs::write(comparison, output.stdout).unwrap();
    dir.join("manual-comparison.csv")
}

const STATEMENTS_WITH_INITIAL_AND_MONTHLY: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000001,2024-12-31,2024-12-31,2024-12-31,,,1000.00\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n",
);
const BALANCED_STATEMENT_MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25\n",
    "011,000101,2,2025-01-10,Comisión,ND,AB-1,25.00\n",
    "011,000101,3,2025-01-12,Depósito,EN,DEP-1,300.00\n",
);

#[test]
fn imports_active_table_16_categories() {
    let dir = temp_dir();
    let input = dir.join("CTG.csv");
    fs::write(
        &input,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,16,012,Cheques en tránsito\n",
            "false,16,090,Ajustes manuales\n",
            "true,16,999,Eliminado\n",
            "false,06,BA,Transferencia\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "rubros",
            "importar",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "code,name\n012,Cheques en tránsito\n090,Ajustes manuales\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_duplicate_table_16_codes() {
    let dir = temp_dir();
    let input = dir.join("CTG.csv");
    fs::write(
        &input,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,16,012,One\nfalse,16,012,Two\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "rubros",
            "importar",
            input.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("duplicate reconciliation category 012")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn verifies_initial_and_monthly_bank_statements() {
    let dir = temp_dir();
    let output = verify_statement_files(
        &dir,
        STATEMENTS_WITH_INITIAL_AND_MONTHLY,
        BALANCED_STATEMENT_MOVEMENTS,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,statement,currency,opening_balance,movement_count,charges,charges_from_movements,charge_difference,credits,credits_from_movements,credit_difference,status\n",
            "011,000001,MN,1000.00,0,,0.00,,,0.00,,INITIAL\n",
            "011,000101,MN,,3,75.25,75.25,0.00,300.00,300.00,0.00,BALANCED\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reports_header_to_movement_total_differences() {
    let dir = temp_dir();
    let statements = STATEMENTS_WITH_INITIAL_AND_MONTHLY.replace("75.25,300.00", "75.26,300.00");
    let output = verify_statement_files(&dir, &statements, BALANCED_STATEMENT_MOVEMENTS);
    assert_eq!(output.status.code(), Some(1));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("011,000101,MN,,3,75.26,75.25,0.01,300.00,300.00,0.00,DIFFERENCE"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_cheques_that_do_not_use_the_last_four_digits() {
    let dir = temp_dir();
    let movements = BALANCED_STATEMENT_MOVEMENTS.replace("CH,1234,50.25", "CH,01234,50.25");
    let output = verify_statement_files(&dir, STATEMENTS_WITH_INITIAL_AND_MONTHLY, &movements);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("cheque document number must contain its last four digits")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn accumulates_bank_ledger_movements_for_the_requested_accounting_month() {
    let dir = temp_dir();
    let journal = concat!(
        "date,subjournal,voucher,currency,account,side,amount,document_type,document_number,document_date\n",
        "2025-01-05,01,000001,MN,10401,D,200.00,EN,DEP-1,2025-01-05\n",
        "2025-01-05,01,000001,MN,60101,H,200.00,FA,INV-1,2025-01-05\n",
        "2025-02-08,01,000002,MN,10401,H,125.00,CH,9876,2025-02-08\n",
        "2025-02-08,01,000002,MN,60101,D,125.00,FA,INV-2,2025-02-08\n",
    );
    let output = accumulate_bank_movements(&dir, journal, "2025-01");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-05,01,000001,0001,10401,MN,D,EN,DEP-1,2025-01-05,200.00\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_bank_journal_amounts_in_a_different_currency() {
    let dir = temp_dir();
    let journal = concat!(
        "date,subjournal,voucher,currency,account,side,amount,document_type,document_number,document_date\n",
        "2025-01-05,01,000001,MN,10401,D,200.00,EN,DEP-1,2025-01-05\n",
        "2025-01-05,01,000001,MN,60101,H,200.00,FA,INV-1,2025-01-05\n",
    )
    .replace(",MN,", ",US,");
    let output = accumulate_bank_movements(&dir, &journal, "2025-01");
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("differs from bank account 011 currency MN; conversion is unavailable")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn compares_checks_by_last_four_digits_and_other_documents_by_document_date() {
    let dir = temp_dir();
    let statements = concat!(
        "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
        "011,000101,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n",
    );
    let statement_movements = concat!(
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
        "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25\n",
        "011,000101,2,2025-01-10,Comisión,ND,AB-1,25.00\n",
        "011,000101,3,2025-01-12,Depósito,EN,DEP-1,300.00\n",
    );
    let accounting_movements = concat!(
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
        "011,2025-01,2025-01-14,01,000001,0001,10401,MN,H,CH,00001234,2025-01-20,50.25\n",
        "011,2025-01,2025-01-15,01,000002,0001,10401,MN,H,ND,AB-1,2025-01-10,25.00\n",
        "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-1,2025-01-12,300.00\n",
    );
    let output = compare_bank_statement(
        &dir,
        statements,
        statement_movements,
        accounting_movements,
        None,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    assert_eq!(report.lines().count(), 4);
    assert_eq!(report.matches(",CANCELADO,COINCIDE").count(), 3);
    assert!(report.contains("00001234,2025-01-20,50.25,CANCELADO,COINCIDE"));
    assert!(report.contains("AB-1,2025-01-10,25.00,CANCELADO,COINCIDE"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn leaves_duplicate_reconciliation_candidates_pending_and_ambiguous() {
    let dir = temp_dir();
    let statements = concat!(
        "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
        "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,0.00,\n",
    );
    let statement_movements = concat!(
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
        "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00\n",
    );
    let accounting_movements = concat!(
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
        "011,2025-01,2025-01-14,01,000001,0001,10401,MN,H,CH,00001234,,50.00\n",
        "011,2025-01,2025-01-14,01,000002,0001,10401,MN,H,CH,99991234,,50.00\n",
    );
    for manual_pairs in [None, Some("-")] {
        let output = compare_bank_statement(
            &dir,
            statements,
            statement_movements,
            accounting_movements,
            manual_pairs,
        );
        assert!(
            output.status.success(),
            "{manual_pairs:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = String::from_utf8(output.stdout).unwrap();
        assert_eq!(report.lines().count(), 4, "{manual_pairs:?}");
        assert_eq!(
            report.matches(",PENDIENTE,AMBIGUO").count(),
            3,
            "{manual_pairs:?}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn applies_manual_pairs_before_automatic_matching() {
    let dir = temp_dir();
    let output = compare_with_manual_pairs(
        &dir,
        &format!("{MANUAL_PAIR_HEADER}011,000101,1,01,000002,0001\n"),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n",
            "011,000101,CONCILIADO,1,2025-01-03,H,CH,1234,50.00,01,000002,0001,2025-01-14,H,CH,99991234,,50.00,CANCELADO,MANUAL,P\n",
            "011,000101,CONCILIADO,2,2025-01-04,H,CH,1234,50.00,01,000001,0001,2025-01-14,H,CH,00001234,,50.00,CANCELADO,COINCIDE,P\n",
            "011,000101,ESTADO,3,2025-01-12,D,EN,DEP-1,50.00,,,,,,,,,,PENDIENTE,SIN_COINCIDENCIA,P\n",
            "011,000101,CONTABLE,,,,,,,01,000003,0001,2025-01-15,H,CH,00005678,,60.00,PENDIENTE,SIN_COINCIDENCIA,\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reports_only_manually_selected_pairs_in_the_bank_and_statement_date_range() {
    let dir = temp_dir();
    let comparison = manual_comparison_file(&dir);
    let result = manual_report(&comparison, "011", "011", "2025-01-01", "2025-01-31");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "bank",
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
        ]
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(3), Some("1"));
    assert_eq!(rows[0].get(10), Some("000002"));
    assert_eq!(rows[0].get(18), Some("CANCELADO"));
    assert_eq!(rows[0].get(19), Some("MANUAL"));

    let excluded = manual_report(&comparison, "011", "011", "2025-01-04", "2025-01-31");
    assert!(
        excluded.status.success(),
        "{}",
        String::from_utf8_lossy(&excluded.stderr)
    );
    assert_eq!(
        csv::Reader::from_reader(excluded.stdout.as_slice())
            .records()
            .count(),
        0
    );
    fs::remove_dir_all(dir).unwrap();
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn renders_manually_selected_pairs_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let dir = temp_dir();
    let comparison = manual_comparison_file(&dir);
    let report_csv = dir.join("manual-report.csv");
    let pdf = dir.join("manual-report.pdf");
    let result = manual_report(&comparison, "011", "011", "2025-01-01", "2025-01-31");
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
                "/reports/movimientos-conciliacion-manual.typ"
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
        "Movimientos seleccionados para Conciliación Manual",
        "Bancos: 011 a 011",
        "CH 1234",
        "01-000002-0001",
        "50.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn routes_manual_situation_rows_away_from_automatic_matching() {
    let dir = temp_dir();
    let statement_movements = concat!(
        "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
        "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.00,R\n",
        "011,000101,2,2025-01-04,Cheque 1234,CH,1234,50.00,P\n",
        "011,000101,3,2025-01-12,Depósito,EN,DEP-1,50.00,P\n",
    );
    let preview = compare_bank_statement(
        &dir,
        MANUAL_PAIR_STATEMENTS,
        statement_movements,
        MANUAL_PAIR_ACCOUNTING_MOVEMENTS,
        None,
    );
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let report = String::from_utf8(preview.stdout).unwrap();
    assert!(report.contains(
        "011,000101,ESTADO,1,2025-01-03,H,CH,1234,50.00,,,,,,,,,,PENDIENTE,REQUIERE_MANUAL,R"
    ));
    assert!(!report.contains("CONCILIADO,1,"));

    let manual_pairs = dir.join("manual-pairs.csv");
    fs::write(
        &manual_pairs,
        format!("{MANUAL_PAIR_HEADER}011,000101,1,01,000001,0001\n"),
    )
    .unwrap();
    let resolved = compare_bank_statement(
        &dir,
        MANUAL_PAIR_STATEMENTS,
        statement_movements,
        MANUAL_PAIR_ACCOUNTING_MOVEMENTS,
        Some(manual_pairs.to_str().unwrap()),
    );
    assert!(
        resolved.status.success(),
        "{}",
        String::from_utf8_lossy(&resolved.stderr)
    );
    assert!(String::from_utf8_lossy(&resolved.stdout)
        .contains("CONCILIADO,1,2025-01-03,H,CH,1234,50.00,01,000001,0001,2025-01-14,H,CH,00001234,,50.00,CANCELADO,MANUAL,R"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_manual_pair_that_automatic_matching_already_resolves() {
    let dir = temp_dir();
    let statements = concat!(
        "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
        "011,000101,2025-01-01,2025-01-31,2025-01-31,0.00,50.00,\n",
    );
    let statement_movements = concat!(
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
        "011,000101,1,2025-01-12,Deposit,EN,DEP-1,50.00\n",
    );
    let accounting_movements = concat!(
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
        "011,2025-01,2025-01-16,01,000003,0001,10401,MN,D,EN,DEP-1,2025-01-12,50.00\n",
    );
    let manual_pairs = dir.join("manual-pairs.csv");
    fs::write(
        &manual_pairs,
        format!("{MANUAL_PAIR_HEADER}011,000101,1,01,000003,0001\n"),
    )
    .unwrap();
    let output = compare_bank_statement(
        &dir,
        statements,
        statement_movements,
        accounting_movements,
        Some(manual_pairs.to_str().unwrap()),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty());
    assert!(stderr.contains("manual pair selects a movement already matched automatically"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_manual_pairs() {
    let cases = [
        (
            "malformed header",
            "bank,statement,item,subjournal,voucher,sequence\n011,000101,1,01,000002,0001\n",
            "invalid manual reconciliation pair columns",
        ),
        (
            "amount mismatch",
            "011,000101,1,01,000003,0001\n",
            "row 2: statement amount 50.00 differs from accounting amount 60.00",
        ),
        (
            "side mismatch",
            "011,000101,3,01,000001,0001\n",
            "row 2: statement side D differs from accounting side H",
        ),
        (
            "other statement",
            "011,000102,1,01,000002,0001\n",
            "row 2: manual pair statement 011/000102 differs from selected statement 011/000101",
        ),
        (
            "stale statement item",
            "011,000101,9,01,000002,0001\n",
            "row 2: statement item 9 is not in statement 011/000101",
        ),
        (
            "stale accounting movement",
            "011,000101,1,01,000099,0001\n",
            "row 2: accounting movement 01/000099/0001 is not a bank 011 movement in the statement month",
        ),
        (
            "duplicate statement item",
            "011,000101,1,01,000001,0001\n011,000101,1,01,000002,0001\n",
            "row 3: statement item 1 appears in more than one manual pair",
        ),
        (
            "duplicate accounting movement",
            "011,000101,1,01,000001,0001\n011,000101,2,01,000001,0001\n",
            "row 3: accounting movement 01/000001/0001 appears in more than one manual pair",
        ),
    ];
    for (name, rows, error) in cases {
        let dir = temp_dir();
        let manual_pairs = if rows.starts_with("bank,") {
            rows.to_owned()
        } else {
            format!("{MANUAL_PAIR_HEADER}{rows}")
        };
        let output = compare_with_manual_pairs(&dir, &manual_pairs);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{name}: {stderr}");
        assert!(output.stdout.is_empty(), "{name}");
        assert!(stderr.contains(error), "{name}: {stderr}");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn keeps_equal_amounts_on_opposite_bank_sides_unmatched() {
    let dir = temp_dir();
    let statements = concat!(
        "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
        "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,0.00,\n",
    );
    let statement_movements = concat!(
        "bank,statement,item,date,reference,document_type,document_number,amount\n",
        "011,000101,1,2025-01-10,Debit note,ND,ND-1,50.00\n",
    );
    let accounting_movements = concat!(
        "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
        "011,2025-01,2025-01-10,01,000001,0001,10401,MN,D,EN,EN-1,2025-01-10,50.00\n",
    );
    let output = compare_bank_statement(
        &dir,
        statements,
        statement_movements,
        accounting_movements,
        None,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = String::from_utf8(output.stdout).unwrap();
    assert_eq!(report.lines().count(), 3);
    assert_eq!(report.matches(",PENDIENTE,SIN_COINCIDENCIA").count(), 2);
    fs::remove_dir_all(dir).unwrap();
}
