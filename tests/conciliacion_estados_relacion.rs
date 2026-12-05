use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
    "022,Cuenta dólares,Banco Dos,000456,US,002,1,,10402\n",
    "033,Otra cuenta soles,Banco Tres,000789,MN,002,1,,10403\n",
);
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,\n",
    "011,000201,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,\n",
    "022,000101,2025-01-01,2025-01-31,2025-01-31,100.00,120.00,\n",
    "033,000101,2025-01-01,2025-01-31,2025-01-31,10.00,20.00,\n",
    "033,000301,2025-03-01,2025-03-31,2025-03-31,30.00,40.00,\n",
);
const VIEW_HEADER: &str = concat!(
    "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n",
);

struct Fixture {
    dir: PathBuf,
    banks: PathBuf,
    statements: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-estados-relacion-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self {
            banks: dir.join("bank-accounts.csv"),
            statements: dir.join("statements.csv"),
            dir,
        };
        fs::write(&fixture.banks, BANKS).unwrap();
        fs::write(&fixture.statements, STATEMENTS).unwrap();
        fixture
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "estados"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn filters_statement_relation_by_number_or_bank_date_and_currency() {
    let fixture = Fixture::new();
    let by_number = fixture.run(&[
        "relacion",
        fixture.banks.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        "numero",
        "000101",
        "000201",
        "2025-01-01",
        "2025-02-28",
        "MN",
    ]);
    assert!(
        by_number.status.success(),
        "{}",
        String::from_utf8_lossy(&by_number.stderr)
    );
    assert_eq!(
        String::from_utf8(by_number.stdout).unwrap(),
        format!(
            "{VIEW_HEADER}011,000101,MN,2025-01-01,2025-01-31,2025-01-31,50.00,70.00,\n033,000101,MN,2025-01-01,2025-01-31,2025-01-31,10.00,20.00,\n011,000201,MN,2025-02-01,2025-02-28,2025-02-28,80.00,90.00,\n"
        )
    );

    let by_bank = fixture.run(&[
        "relacion",
        fixture.banks.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        "banco",
        "011",
        "022",
        "2025-01-01",
        "2025-02-28",
        "US",
    ]);
    assert!(
        by_bank.status.success(),
        "{}",
        String::from_utf8_lossy(&by_bank.stderr)
    );
    assert_eq!(
        String::from_utf8(by_bank.stdout).unwrap(),
        format!("{VIEW_HEADER}022,000101,US,2025-01-01,2025-01-31,2025-01-31,100.00,120.00,\n")
    );
}

#[test]
fn rejects_invalid_selection_ranges_dates_and_currency_without_csv_output() {
    let fixture = Fixture::new();
    for args in [
        [
            "relacion",
            "banks",
            "statements",
            "codigo",
            "011",
            "022",
            "2025-01-01",
            "2025-03-31",
            "MN",
        ],
        [
            "relacion",
            "banks",
            "statements",
            "numero",
            "000201",
            "000101",
            "2025-01-01",
            "2025-03-31",
            "MN",
        ],
        [
            "relacion",
            "banks",
            "statements",
            "banco",
            "022",
            "011",
            "2025-01-01",
            "2025-03-31",
            "MN",
        ],
        [
            "relacion",
            "banks",
            "statements",
            "numero",
            "000101",
            "000301",
            "2025-03-31",
            "2025-01-01",
            "MN",
        ],
        [
            "relacion",
            "banks",
            "statements",
            "numero",
            "000101",
            "000301",
            "2025-01-01",
            "2025-03-31",
            "EUR",
        ],
    ] {
        let expanded = args.map(|argument| match argument {
            "banks" => fixture.banks.to_str().unwrap(),
            "statements" => fixture.statements.to_str().unwrap(),
            value => value,
        });
        let output = fixture.run(&expanded);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}
