use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    document_types: PathBuf,
}

impl Fixture {
    fn new(dfeccom2_dates: Option<[&str; 2]>) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-document-balances-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            rates: directory.join("rates.csv"),
            document_types: directory.join("document-types.csv"),
            directory,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-31,00,000001,P,\n",
                "2024-01-31,00,000002,P,\n",
            ),
        )
        .unwrap();
        let journal = match dfeccom2_dates {
            Some([future, past]) => format!(
                concat!(
                    "date,dfeccom2,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date\n",
                    "2024-01-31,{future},00,000001,MN,101,D,100.00,,FA,FUTURE,2024-01-31\n",
                    "2024-01-31,{future},00,000001,MN,201,H,100.00,,,,\n",
                    "2024-01-31,{past},00,000002,MN,101,D,50.00,,FA,PAST,2024-01-31\n",
                    "2024-01-31,{past},00,000002,MN,201,H,50.00,,,,\n",
                ),
                future = future,
                past = past,
            ),
            None => concat!(
                "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date\n",
                "2024-01-31,00,000001,MN,101,D,100.00,,FA,FUTURE,2024-01-31\n",
                "2024-01-31,00,000001,MN,201,H,100.00,,,,\n",
                "2024-01-31,00,000002,MN,101,D,50.00,,FA,PAST,2024-01-31\n",
                "2024-01-31,00,000002,MN,201,H,50.00,,,,\n",
            )
            .to_owned(),
        };
        fs::write(&fixture.journal, journal).unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,balance_level,annex_type\n",
                "101,Receivables,A,3,\n",
                "201,Offset,P,,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n",
        )
        .unwrap();
        fs::write(
            &fixture.document_types,
            "table,code,name,side\n06,FA,Invoice,\n",
        )
        .unwrap();
        fixture.finalize("000001");
        fixture.finalize("000002");
        fs::write(&fixture.periods, "month,status\n2024-01,D\n").unwrap();
        fixture
    }

    fn rebuild_document_balances(&self) -> String {
        let output_directory = self.directory.join("rebuild");
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctmovi25", "reconstruir-saldos"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg("2024-01")
            .arg(&output_directory)
            .args(["-", "-"])
            .arg(&self.document_types)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::read_to_string(output_directory.join("document-balances.csv")).unwrap()
    }

    fn finalize(&self, voucher: &str) {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .args([
                "00",
                voucher,
                "-",
                "-",
                self.document_types.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&self.states, output.stdout).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[test]
fn document_balances_cut_off_on_dfeccom2_when_available() {
    let fixture = Fixture::new(Some(["2024-02-01", "2024-01-31"]));
    let balances = fixture.rebuild_document_balances();
    assert!(balances.contains("PAST"), "{balances}");
    assert!(!balances.contains("FUTURE"), "{balances}");
    assert!(balances.contains(",50.00,0.00,"), "{balances}");
}

#[test]
fn document_balances_fall_back_to_journal_date_when_dfeccom2_is_missing() {
    let fixture = Fixture::new(None);
    let balances = fixture.rebuild_document_balances();
    assert!(balances.contains("FUTURE"), "{balances}");
    assert!(balances.contains("PAST"), "{balances}");
}

#[test]
fn document_balances_fall_back_to_journal_date_when_dfeccom2_is_blank() {
    let fixture = Fixture::new(Some(["", "2024-01-31"]));
    let balances = fixture.rebuild_document_balances();
    assert!(balances.contains("FUTURE"), "{balances}");
    assert!(balances.contains("PAST"), "{balances}");
}
