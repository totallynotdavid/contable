use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctcibk10-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn imports_normalized_citibank_rows_and_uses_the_itf_checkbox_choice() {
    let directory = workdir();
    let banks = directory.join("bank-accounts.csv");
    let document_types = directory.join("document-types.csv");
    let statements = directory.join("statements.csv");
    let movements = directory.join("movements.csv");
    let source = directory.join("citibank-source.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "009,Main account,Citibank,001234567890,MN,009,1,,10409\n",
        ),
    )
    .unwrap();
    fs::write(
        &document_types,
        "table,code,name,side\n15,ND,Nota de débito,H\n",
    )
    .unwrap();
    fs::write(
        &statements,
        "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    )
    .unwrap();
    fs::write(
        &movements,
        "bank,statement,item,date,reference,document_type,document_number,amount,situation\n",
    )
    .unwrap();
    fs::write(
        &source,
        concat!(
            "date,reference,document_type,document_number,charge,credit,itf_key,consolidate_itf\n",
            "2025-01-03,ITF transaction one,ND,0001,3.00,,service-fee,S\n",
            "2025-01-03,ITF transaction two,ND,0002,4.00,,service-fee,S\n",
        ),
    )
    .unwrap();

    let statements_out = directory.join("statements-separate.csv");
    let movements_out = directory.join("movements-separate.csv");
    let separate = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcibk10", "importar"])
        .arg(&banks)
        .arg(&document_types)
        .arg(&statements)
        .arg(&movements)
        .args(["009", "000101", "001234567890", "500.00"])
        .arg(&source)
        .arg(&statements_out)
        .arg(&movements_out)
        .output()
        .unwrap();
    assert!(
        separate.status.success(),
        "{}",
        String::from_utf8_lossy(&separate.stderr)
    );
    let mut reader = csv::Reader::from_path(&movements_out).unwrap();
    let separate_rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(separate_rows.len(), 2);
    assert_eq!(&separate_rows[0][4], "ITF transaction one");
    assert_eq!(&separate_rows[1][4], "ITF transaction two");

    let statements_out = directory.join("statements-consolidated.csv");
    let movements_out = directory.join("movements-consolidated.csv");
    let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcibk10", "importar"])
        .arg(&banks)
        .arg(&document_types)
        .arg(&statements)
        .arg(&movements)
        .args(["009", "000102", "001234567890", "500.00"])
        .arg(&source)
        .arg(&statements_out)
        .arg(&movements_out)
        .arg("--consolidar-itf")
        .output()
        .unwrap();
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    let mut reader = csv::Reader::from_path(&movements_out).unwrap();
    let consolidated_rows: Vec<_> = reader.records().collect::<Result<_, _>>().unwrap();
    assert_eq!(consolidated_rows.len(), 1);
    assert_eq!(&consolidated_rows[0][4], "CONSOLIDADO ITF");
    assert_eq!(&consolidated_rows[0][7], "7.00");

    fs::remove_dir_all(directory).unwrap();
}
