use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn sql_menu_alias_emits_statement_relation_with_range_and_currency_filters() {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcone13-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let banks = directory.join("banks.csv");
    let statements = directory.join("statements.csv");
    fs::write(
        &banks,
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
            "011,Cuenta MN,Banco Uno,000123,MN,002,1,,10401\n",
            "022,Cuenta US,Banco Dos,000456,US,002,1,,10402\n",
        ),
    )
    .unwrap();
    fs::write(
        &statements,
        concat!(
            "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,\n",
            "022,000101,2025-01-01,2025-01-31,2025-01-31,100.00,120.00,\n",
            "011,000201,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,\n",
            "011,000301,2025-03-01,2025-03-31,2025-03-31,30.00,40.00,\n",
        ),
    )
    .unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctcone13", "relacion"])
        .arg(&banks)
        .arg(&statements)
        .args([
            "numero",
            "000101",
            "000301",
            "2025-01-01",
            "2025-02-28",
            "MN",
        ])
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,MN,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,\n",
            "011,000201,MN,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}
