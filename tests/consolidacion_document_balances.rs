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
    annexes: PathBuf,
    areas: PathBuf,
}

impl Fixture {
    fn new(dfeccom2_dates: Option<[&str; 2]>) -> Self {
        let journal = match dfeccom2_dates {
            Some([future, past]) => format!(
                concat!(
                    "date,dfeccom2,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,legacy_dfecdoc2,legacy_dfecven2\n",
                    "2024-01-31,{future},00,000001,MN,101,D,100.00,,FA,FUTURE,2024-01-31,2024-01-15 00:00:00.000,2024-02-15 00:00:00.000\n",
                    "2024-01-31,{future},00,000001,MN,201,H,100.00,,,,,,\n",
                    "2024-01-31,{past},00,000002,MN,101,D,50.00,,FA,PAST,2024-01-31,15/12/2023,\n",
                    "2024-01-31,{past},00,000002,MN,201,H,50.00,,,,,,\n",
                ),
                future = future,
                past = past,
            ),
            None => concat!(
                "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,legacy_dfecdoc2,legacy_dfecven2\n",
                "2024-01-31,00,000001,MN,101,D,100.00,,FA,FUTURE,2024-01-31,2024-01-15 00:00:00.000,2024-02-15 00:00:00.000\n",
                "2024-01-31,00,000001,MN,201,H,100.00,,,,,,\n",
                "2024-01-31,00,000002,MN,101,D,50.00,,FA,PAST,2024-01-31,15/12/2023,\n",
                "2024-01-31,00,000002,MN,201,H,50.00,,,,,,\n",
            )
            .to_owned(),
        };
        Self::with_journal(journal)
    }

    fn with_journal(journal: String) -> Self {
        Self::with_journal_and_vouchers(journal, &[("00", "000001"), ("00", "000002")])
    }

    fn with_journal_and_vouchers(journal: String, vouchers: &[(&str, &str)]) -> Self {
        Self::with_journal_and_vouchers_and_accounts(
            journal,
            vouchers,
            concat!(
                "code,name,type,balance_level,annex_type\n",
                "101,Receivables,A,3,\n",
                "201,Offset,P,,\n",
            ),
        )
    }

    fn with_journal_and_vouchers_and_accounts(
        journal: String,
        vouchers: &[(&str, &str)],
        accounts: &str,
    ) -> Self {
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
            annexes: directory.join("annexes.csv"),
            areas: directory.join("areas.csv"),
            directory,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        let mut states = String::from("date,subjournal,voucher,status,finalized_hash\n");
        for (subjournal, voucher) in vouchers {
            states.push_str(&format!("2024-01-31,{subjournal},{voucher},P,\n"));
        }
        fs::write(&fixture.states, states).unwrap();
        fs::write(&fixture.journal, journal).unwrap();
        fs::write(&fixture.accounts, accounts).unwrap();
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
        fs::write(
            &fixture.annexes,
            "type,code,name,reference,ruc,currency,status\nH,H001,Worker,,20123456789,MN,V\n",
        )
        .unwrap();
        fs::write(&fixture.areas, "code,name\n001,Office\n002,Warehouse\n").unwrap();
        for (subjournal, voucher) in vouchers {
            fixture.finalize(subjournal, voucher);
        }
        fs::write(&fixture.periods, "month,status\n2024-01,D\n").unwrap();
        fixture
    }

    fn rebuild_document_balances(&self) -> String {
        self.rebuild_snapshots().1
    }

    fn rebuild_snapshots(&self) -> (String, String) {
        let output = self.run_rebuild_snapshots();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let output_directory = self.directory.join("rebuild");
        (
            fs::read_to_string(output_directory.join("balances.csv")).unwrap(),
            fs::read_to_string(output_directory.join("document-balances.csv")).unwrap(),
        )
    }

    fn run_rebuild_snapshots(&self) -> std::process::Output {
        let output_directory = self.directory.join("rebuild");
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctmovi25", "reconstruir-saldos"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg("2024-01")
            .arg(&output_directory)
            .arg("-")
            .arg(&self.annexes)
            .arg(&self.document_types)
            .output()
            .unwrap()
    }

    fn finalize(&self, subjournal: &str, voucher: &str) {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(subjournal)
            .arg(voucher)
            .arg("-")
            .arg(&self.annexes)
            .arg(self.document_types.to_str().unwrap())
            .arg(&self.areas)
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

#[test]
fn document_balances_emit_document_and_due_dates_with_due_date_fallback() {
    let fixture = Fixture::new(None);
    let balances = fixture.rebuild_document_balances();
    let mut reader = csv::Reader::from_reader(balances.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let row = rows
        .iter()
        .find(|row| row.get(field("document_number")) == Some("PAST"))
        .unwrap();
    assert_eq!(row.get(field("document_date")), Some("2023-12-15"));
    assert_eq!(row.get(field("first_commit_date")), Some("2024-01-31"));
    assert_eq!(row.get(field("last_commit_date")), Some("2024-01-31"));
    assert_eq!(row.get(field("due_date")), Some("2023-12-15"));
    let row = rows
        .iter()
        .find(|row| row.get(field("document_number")) == Some("FUTURE"))
        .unwrap();
    assert_eq!(row.get(field("document_date")), Some("2024-01-15"));
    assert_eq!(row.get(field("due_date")), Some("2024-02-15"));
}

#[test]
fn document_balances_emit_first_and_last_included_commit_dates() {
    let fixture = Fixture::with_journal(concat!(
        "date,dfeccom2,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,legacy_dfecdoc2,legacy_dfecven2\n",
        "2024-01-31,2024-01-15,00,000001,MN,101,D,40.00,,FA,SHARED,2024-01-31,2024-01-10 00:00:00.000,\n",
        "2024-01-31,2024-01-15,00,000001,MN,201,H,40.00,,,,,,\n",
        "2024-01-31,2024-01-31,00,000002,MN,101,D,60.00,,FA,SHARED,2024-01-31,2024-01-11 00:00:00.000,2024-02-15\n",
        "2024-01-31,2024-01-31,00,000002,MN,201,H,60.00,,,,,,\n",
    ).to_owned());
    let balances = fixture.rebuild_document_balances();
    let mut reader = csv::Reader::from_reader(balances.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let row = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(field("document_number")) == Some("SHARED"))
        .unwrap();
    assert_eq!(row.get(field("document_date")), Some("2024-01-10"));
    assert_eq!(row.get(field("first_commit_date")), Some("2024-01-15"));
    assert_eq!(row.get(field("last_commit_date")), Some("2024-01-31"));
    assert_eq!(row.get(field("due_date")), Some("2024-01-10"));
    assert_eq!(row.get(field("mn_balance")), Some("100.00"));
}

#[test]
fn document_balances_emit_recovered_metadata_from_first_document_row() {
    let fixture = Fixture::with_journal_and_vouchers_and_accounts(
        concat!(
            "date,dfeccom2,subjournal,voucher,currency,mn_amount,us_amount,account,side,annex,document_type,document_number,area,memo,legacy_dcodmon,legacy_dfecdoc2,legacy_dfecven2,document_date\n",
            "2024-01-31,2024-01-15,10,000001,MN,100.00,10.00,101,D,H001,FA,SHARED,001,First glosa,MN,2024-01-10,2024-02-10,2024-01-10\n",
            "2024-01-31,2024-01-15,10,000001,MN,100.00,10.00,201,H,,,,,,,,,\n",
            "2024-01-31,2024-01-31,10,000002,MN,30.00,3.00,101,D,H001,FA,SHARED,002,Later glosa,US,2024-01-11,2024-02-11,2024-01-11\n",
            "2024-01-31,2024-01-31,10,000002,MN,30.00,3.00,201,H,,,,,,,,,\n",
        )
        .to_owned(),
        &[("10", "000001"), ("10", "000002")],
        concat!(
            "code,name,type,balance_level,annex_type,requires_area\n",
            "101,Receivables,A,3,H,S\n",
            "201,Offset,P,,,\n",
        ),
    );
    let balances = fixture.rebuild_document_balances();
    let mut reader = csv::Reader::from_reader(balances.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let row = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(field("document_number")) == Some("SHARED"))
        .unwrap();

    assert_eq!(row.get(field("first_glosa")), Some("First glosa"));
    assert_eq!(row.get(field("first_detail_currency")), Some("MN"));
    assert_eq!(row.get(field("first_area")), Some("001"));
    assert_eq!(row.get(field("account_annex_type")), Some("H"));
    assert_eq!(row.get(field("first_subjournal")), Some("10"));
    assert_eq!(row.get(field("first_voucher")), Some("000001"));
    assert_eq!(row.get(field("first_us_amount")), Some("10.00"));
    assert_eq!(row.get(field("first_mn_amount")), Some("100.00"));
}

#[test]
fn document_balances_separate_prior_and_monthly_debit_credit_by_currency() {
    let fixture = Fixture::with_journal_and_vouchers(
        concat!(
            "date,dfeccom2,subjournal,voucher,mn_amount,us_amount,te_amount,account,side,annex,document_type,document_number,document_date,legacy_dfecdoc2,legacy_dfecven2\n",
            "2024-01-31,2023-12-31,10,000001,100.00,10.00,1.00,101,D,,FA,SHARED,2023-12-31,2023-12-31,2024-01-31\n",
            "2024-01-31,2023-12-31,10,000001,100.00,10.00,1.00,201,H,,,,,,\n",
            "2024-01-31,2024-01-02,00,000002,20.00,2.00,0.20,101,H,,FA,SHARED,2023-12-31,2024-01-02,2024-01-31\n",
            "2024-01-31,2024-01-02,00,000002,20.00,2.00,0.20,201,D,,,,,,\n",
            "2024-01-31,2024-01-15,10,000003,30.00,3.00,0.30,101,D,,FA,SHARED,2023-12-31,2024-01-15,2024-01-31\n",
            "2024-01-31,2024-01-15,10,000003,30.00,3.00,0.30,201,H,,,,,,\n",
            "2024-01-31,2024-01-20,10,000004,5.00,0.50,0.05,101,H,,FA,SHARED,2023-12-31,2024-01-20,2024-01-31\n",
            "2024-01-31,2024-01-20,10,000004,5.00,0.50,0.05,201,D,,,,,,\n",
        )
        .to_owned(),
        &[
            ("10", "000001"),
            ("00", "000002"),
            ("10", "000003"),
            ("10", "000004"),
        ],
    );
    let balances = fixture.rebuild_document_balances();
    let mut reader = csv::Reader::from_reader(balances.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let field = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let row = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(field("document_number")) == Some("SHARED"))
        .unwrap();

    assert_eq!(row.get(field("mn_prior_balance")), Some("80.00"));
    assert_eq!(row.get(field("mn_debit")), Some("30.00"));
    assert_eq!(row.get(field("mn_credit")), Some("5.00"));
    assert_eq!(row.get(field("mn_balance")), Some("105.00"));
    assert_eq!(row.get(field("us_prior_balance")), Some("8.00"));
    assert_eq!(row.get(field("us_debit")), Some("3.00"));
    assert_eq!(row.get(field("us_credit")), Some("0.50"));
    assert_eq!(row.get(field("us_balance")), Some("10.50"));
    assert_eq!(row.get(field("te_prior_balance")), Some("0.80"));
    assert_eq!(row.get(field("te_debit")), Some("0.30"));
    assert_eq!(row.get(field("te_credit")), Some("0.05"));
    assert_eq!(row.get(field("te_balance")), Some("1.05"));
    assert_eq!(row.get(field("legacy_te_initial_amount")), Some("0.00"));
    assert_eq!(row.get(field("te_currency")), Some(""));
}

#[test]
fn account_and_document_snapshots_preserve_terminal_currency_identity() {
    let fixture = Fixture::with_journal(concat!(
        "date,subjournal,voucher,mn_amount,us_amount,te_amount,te_currency,account,side,annex,document_type,document_number,document_date,_deleted\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,UZ,101,D,,FA,INV-1,2024-01-31,false\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,UZ,201,H,,,,,false\n",
        "2024-01-31,00,000001,20.00,2.00,0.20,,101,D,,FA,REMOVED,2024-01-31,true\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,UZ,101,D,,FA,INV-2,2024-01-31,false\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,UZ,201,H,,,,,false\n",
    )
    .to_owned());
    let (account_balances, document_balances) = fixture.rebuild_snapshots();

    for balances in [account_balances, document_balances] {
        let mut reader = csv::Reader::from_reader(balances.as_bytes());
        let headers = reader.headers().unwrap().clone();
        let currency = headers
            .iter()
            .position(|header| header == "te_currency")
            .unwrap();
        assert!(
            reader
                .records()
                .map(Result::unwrap)
                .any(|row| row.get(currency) == Some("UZ"))
        );
    }
}

#[test]
fn terminal_amount_requires_a_currency_when_nonzero() {
    let fixture = Fixture::with_journal(concat!(
        "date,subjournal,voucher,mn_amount,us_amount,te_amount,te_currency,account,side,annex,document_type,document_number,document_date\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,,101,D,,FA,INV-1,2024-01-31\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,,201,H,,,,\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,,101,D,,FA,INV-2,2024-01-31\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,,201,H,,,,\n",
    )
    .to_owned());
    let output = fixture.run_rebuild_snapshots();
    let output_directory = fixture.directory.join("rebuild");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("te_currency is required when te_amount is nonzero")
    );
    assert!(!output_directory.exists());
}

#[test]
fn terminal_currency_requires_a_terminal_amount_column() {
    let fixture = Fixture::with_journal(concat!(
        "date,subjournal,voucher,mn_amount,us_amount,te_currency,account,side,annex,document_type,document_number,document_date\n",
        "2024-01-31,00,000001,100.00,10.00,UZ,101,D,,FA,INV-1,2024-01-31\n",
        "2024-01-31,00,000001,100.00,10.00,UZ,201,H,,,,\n",
        "2024-01-31,00,000002,50.00,5.00,UZ,101,D,,FA,INV-2,2024-01-31\n",
        "2024-01-31,00,000002,50.00,5.00,UZ,201,H,,,,\n",
    )
    .to_owned());
    let output = fixture.run_rebuild_snapshots();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("journal te_currency requires a te_amount column")
    );
    assert!(!fixture.directory.join("rebuild").exists());
}

#[test]
fn terminal_amount_rejects_conflicting_currency_codes() {
    let fixture = Fixture::with_journal(concat!(
        "date,subjournal,voucher,mn_amount,us_amount,te_amount,te_currency,account,side,annex,document_type,document_number,document_date\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,UZ,101,D,,FA,INV-1,2024-01-31\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,EUR,201,H,,,,\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,UZ,101,D,,FA,INV-2,2024-01-31\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,UZ,201,H,,,,\n",
    )
    .to_owned());
    let output = fixture.run_rebuild_snapshots();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("te_currency EUR conflicts with UZ"));
    assert!(!fixture.directory.join("rebuild").exists());
}

#[test]
fn terminal_amount_rejects_mn_and_us_as_terminal_currency() {
    let fixture = Fixture::with_journal(concat!(
        "date,subjournal,voucher,mn_amount,us_amount,te_amount,te_currency,account,side,annex,document_type,document_number,document_date\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,MN,101,D,,FA,INV-1,2024-01-31\n",
        "2024-01-31,00,000001,100.00,10.00,1.00,MN,201,H,,,,\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,MN,101,D,,FA,INV-2,2024-01-31\n",
        "2024-01-31,00,000002,50.00,5.00,0.50,MN,201,H,,,,\n",
    )
    .to_owned());
    let output = fixture.run_rebuild_snapshots();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("te_currency must be distinct from MN and US")
    );
    assert!(!fixture.directory.join("rebuild").exists());
}
