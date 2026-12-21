use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctcone12-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn sql_menu_alias_searches_and_consults_account_statements() {
    let directory = workdir();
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
            "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,10.00\n",
            "011,000201,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,20.00\n",
            "022,000101,2025-01-01,2025-01-31,2025-01-31,100.00,120.00,30.00\n",
        ),
    )
    .unwrap();

    let searched = cli(&[
        "ctcone12",
        "buscar",
        banks.to_str().unwrap(),
        statements.to_str().unwrap(),
        "000201",
    ]);
    assert!(
        searched.status.success(),
        "{}",
        String::from_utf8_lossy(&searched.stderr)
    );
    assert_eq!(
        String::from_utf8(searched.stdout).unwrap(),
        concat!(
            "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000201,MN,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,20.00\n",
        )
    );

    let consulted = cli(&[
        "ctcone12",
        "consultar",
        banks.to_str().unwrap(),
        statements.to_str().unwrap(),
        "011",
        "000101",
    ]);
    assert!(
        consulted.status.success(),
        "{}",
        String::from_utf8_lossy(&consulted.stderr)
    );
    assert_eq!(
        String::from_utf8(consulted.stdout).unwrap(),
        concat!(
            "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
            "011,000101,MN,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,10.00\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}
