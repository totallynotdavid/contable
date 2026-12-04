use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-conciliacion-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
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
