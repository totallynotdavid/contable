use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const INITIAL_ENTRIES: &str = concat!(
    "bank,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,description,amount,status\n",
    "011,2025-01-31,90,010001,0001,10401,MN,H,CH,1234,2025-01-30,Cheque inicial,50.00,P\n",
);
const ACCOUNTING_MOVEMENTS: &str = "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n";
const HISTORY: &str = concat!(
    "record,bank,month,run,statement,comparison_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,comparison_status,match_result,statement_situation\n",
);
const BANK_ACCOUNTS: &str = "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n";
const DOCUMENT_TYPES: &str = "table,code,name,side\n";
const STATEMENTS: &str =
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n";
const STATEMENT_MOVEMENTS: &str =
    "bank,statement,item,date,reference,document_type,document_number,amount\n";
const MANUAL_COMPARISON: &str = concat!(
    "bank,statement,row_type,statement_item,statement_date,statement_side,statement_document_type,statement_document_number,statement_amount,accounting_subjournal,accounting_voucher,accounting_sequence,accounting_date,accounting_side,accounting_document_type,accounting_document_number,accounting_document_date,accounting_amount,status,match_result,statement_situation\n",
);

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctconp10-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn succeed(output: &Output, option: &str) {
    assert!(
        output.status.success(),
        "ctconp10 {option}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sql_menu_alias_dispatches_all_four_document_report_options() {
    let directory = workdir();
    let entries = directory.join("initial-entries.csv");
    let accounting = directory.join("accounting-movements.csv");
    let history = directory.join("history.csv");
    let banks = directory.join("bank-accounts.csv");
    let document_types = directory.join("document-types.csv");
    let statements = directory.join("statements.csv");
    let statement_movements = directory.join("statement-movements.csv");
    let manual_comparison = directory.join("manual-comparison.csv");
    for (path, contents) in [
        (&entries, INITIAL_ENTRIES),
        (&accounting, ACCOUNTING_MOVEMENTS),
        (&history, HISTORY),
        (&banks, BANK_ACCOUNTS),
        (&document_types, DOCUMENT_TYPES),
        (&statements, STATEMENTS),
        (&statement_movements, STATEMENT_MOVEMENTS),
        (&manual_comparison, MANUAL_COMPARISON),
    ] {
        fs::write(path, contents).unwrap();
    }
    let original: Vec<_> = [
        &entries,
        &accounting,
        &history,
        &banks,
        &document_types,
        &statements,
        &statement_movements,
        &manual_comparison,
    ]
    .into_iter()
    .map(|path| (path.to_owned(), fs::read(path).unwrap()))
    .collect();

    let initial = run(&[
        "ctconp10",
        "carga-inicial",
        entries.to_str().unwrap(),
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    ]);
    succeed(&initial, "carga-inicial");
    assert_eq!(String::from_utf8(initial.stdout).unwrap(), INITIAL_ENTRIES);

    let pending = run(&[
        "ctconp10",
        "pendientes",
        accounting.to_str().unwrap(),
        history.to_str().unwrap(),
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    ]);
    succeed(&pending, "pendientes");
    assert_eq!(
        String::from_utf8(pending.stdout).unwrap(),
        "bank,document_date,document,voucher_date,currency,side,amount,situation\n"
    );

    let statement = run(&[
        "ctconp10",
        "estado-cuenta",
        banks.to_str().unwrap(),
        document_types.to_str().unwrap(),
        statements.to_str().unwrap(),
        statement_movements.to_str().unwrap(),
        history.to_str().unwrap(),
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    ]);
    succeed(&statement, "estado-cuenta");
    assert_eq!(
        String::from_utf8(statement.stdout).unwrap(),
        "bank,statement,item,date,document,situation,side,amount\n"
    );

    let manual = run(&[
        "ctconp10",
        "manuales",
        manual_comparison.to_str().unwrap(),
        "011",
        "011",
        "2025-01-01",
        "2025-01-31",
    ]);
    succeed(&manual, "manuales");
    assert_eq!(String::from_utf8(manual.stdout).unwrap(), MANUAL_COMPARISON);

    for (path, before) in original {
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "{} changed",
            path.display()
        );
    }
    fs::remove_dir_all(directory).unwrap();
}
