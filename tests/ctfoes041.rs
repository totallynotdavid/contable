use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const BANKS: &str = "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n011,Main account,Example Bank,001234567890,MN,001,1,,10401\n";
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000001,2025-02-28,2025-02-28,2025-02-28,,,100.00\n",
    "011,000101,2025-02-28,2025-02-28,2025-02-28,20.00,3.00,100.00\n",
    "011,000100,2025-02-28,2025-02-28,2025-02-28,10.00,4.00,100.00\n",
    "011,000102,2025-03-31,2025-03-31,2025-03-31,30.00,2.00,80.00\n",
    "011,000103,2024-02-29,2024-02-29,2024-02-29,5.00,1.00,30.00\n",
);

struct Fixture {
    directory: PathBuf,
    banks: PathBuf,
    statements: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctfoes041-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let banks = directory.join("bank-accounts.csv");
        let statements = directory.join("statements.csv");
        fs::write(&banks, BANKS).unwrap();
        fs::write(&statements, STATEMENTS).unwrap();
        Self {
            directory,
            banks,
            statements,
        }
    }

    fn list(&self, period: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfoes041", "listar"])
            .arg(&self.banks)
            .arg(&self.statements)
            .arg("011")
            .arg(period)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn lists_only_end_date_month_in_statement_order_with_recovered_balance() {
    let fixture = Fixture::new();
    let result = fixture.list("2025-02");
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
            "currency",
            "start_date",
            "end_date",
            "opening_balance",
            "charges",
            "credits",
            "grid_balance",
            "accounting_period",
            "parity_status",
        ]
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].get(1), Some("000001"));
    assert_eq!(rows[0].get(8), Some("100.00"));
    assert_eq!(rows[0].get(9), Some("2025-02"));
    assert_eq!(rows[1].get(1), Some("000100"));
    assert_eq!(rows[1].get(8), Some("94.00"));
    assert_eq!(rows[2].get(1), Some("000101"));
    assert_eq!(rows[2].get(8), Some("83.00"));
}

#[test]
fn rejects_invalid_accounting_period() {
    let fixture = Fixture::new();
    let result = fixture.list("2025-13");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("month 01-12"));
}
