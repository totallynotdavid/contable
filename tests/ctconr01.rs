use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const HISTORY: &str = concat!(
    "record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result,statement_situation\n",
);
const BANK_ACCOUNTS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
);
const REPORT: &str = concat!(
    "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n",
);

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctconr01-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

#[test]
fn sql_module_alias_emits_the_cancellation_report_without_changing_inputs() {
    let directory = workdir();
    let history = directory.join("reconciliation-history.csv");
    let banks = directory.join("bank-accounts.csv");
    fs::write(&history, HISTORY).unwrap();
    fs::write(&banks, BANK_ACCOUNTS).unwrap();
    let history_before = fs::read(&history).unwrap();
    let banks_before = fs::read(&banks).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctconr01",
            history.to_str().unwrap(),
            banks.to_str().unwrap(),
            "MN",
            "011",
            "011",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(String::from_utf8(result.stdout).unwrap(), REPORT);
    assert_eq!(fs::read(&history).unwrap(), history_before);
    assert_eq!(fs::read(&banks).unwrap(), banks_before);
    fs::remove_dir_all(directory).unwrap();
}
