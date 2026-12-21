use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp01-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn public_sql_module_name_accumulates_bank_movements_for_the_selected_month() {
    let directory = workdir();
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let bank_accounts = directory.join("bank-accounts.csv");
    let document_types = directory.join("document-types.csv");

    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,document_type,document_number,document_date\n",
            "2025-01-05,01,000001,MN,10401,D,200.00,EN,DEP-1,2025-01-05\n",
            "2025-01-05,01,000001,MN,60101,H,200.00,FA,INV-1,2025-01-05\n",
            "2025-02-08,01,000002,MN,10401,H,125.00,CH,9876,2025-02-08\n",
            "2025-02-08,01,000002,MN,60101,D,125.00,FA,INV-2,2025-02-08\n",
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
        &bank_accounts,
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
    let original_journal = fs::read(&journal).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctconp01")
        .arg(&journal)
        .arg(&accounts)
        .arg(&bank_accounts)
        .arg(&document_types)
        .arg("2025-01")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&journal).unwrap(), original_journal);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,month,date,subjournal,voucher,sequence,account,currency,side,document_type,document_number,document_date,amount\n",
            "011,2025-01,2025-01-05,01,000001,0001,10401,MN,D,EN,DEP-1,2025-01-05,200.00\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}
