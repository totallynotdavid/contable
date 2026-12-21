use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const REPORT_HEADERS: [&str; 11] = [
    "bank",
    "description",
    "ledger_account",
    "currency",
    "month",
    "prior_debit_balance",
    "prior_credit_balance",
    "period_debit",
    "period_credit",
    "current_debit_balance",
    "current_credit_balance",
];

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    banks: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-movimiento-bancario-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self {
            periods: dir.join("periods.csv"),
            states: dir.join("states.csv"),
            journal: dir.join("journal.csv"),
            accounts: dir.join("accounts.csv"),
            rates: dir.join("rates.csv"),
            banks: dir.join("bank-accounts.csv"),
            dir,
        };
        fixture.write_inputs();
        fixture
    }

    fn write_inputs(&self) {
        fs::write(&self.periods, "month,status\n").unwrap();
        fs::write(
            &self.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-10,01,000001,P,\n",
                "2024-01-11,01,000002,P,\n",
                "2024-02-10,01,000003,P,\n",
                "2024-03-10,01,000004,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type\n",
                "10401,Cuenta corriente MN,A\n",
                "10402,Cuenta corriente US,A\n",
                "301,Contrapartida,P\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-10,01,000001,MN,10401,D,100.00\n",
                "2024-01-10,01,000001,MN,301,H,100.00\n",
                "2024-01-11,01,000002,US,10402,D,50.00\n",
                "2024-01-11,01,000002,US,301,H,50.00\n",
                "2024-02-10,01,000003,MN,10401,H,20.00\n",
                "2024-02-10,01,000003,MN,301,D,20.00\n",
                "2024-03-10,01,000004,MN,10401,D,5.00\n",
                "2024-03-10,01,000004,MN,301,H,5.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.rates,
            concat!(
                "date,currency,buy,sell\n",
                "2024-01-01,US,3.70,3.80\n",
                "2024-02-01,US,3.70,3.80\n",
                "2024-03-01,US,3.70,3.80\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.banks,
            concat!(
                "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
                "011,Cuenta corriente MN,Banco Sol,111,MN,002,1,,10401\n",
                "022,Cuenta corriente US,Banco Dollar,222,US,002,1,,10402\n",
            ),
        )
        .unwrap();
    }

    fn finalize(&self, voucher: &str) {
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .args(["01", voucher])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        fs::write(&self.states, result.stdout).unwrap();
    }

    fn consolidate(&self, command: &str, month: &str) {
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", command])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(month)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        fs::write(&self.periods, result.stdout).unwrap();
    }

    fn report(&self, currency: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("ctconr02")
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.banks)
            .arg(currency)
            .output()
            .unwrap()
    }

    fn prepare(&self) {
        for voucher in ["000001", "000002", "000003", "000004"] {
            self.finalize(voucher);
        }
        self.consolidate("definitivo", "2024-01");
        self.consolidate("definitivo", "2024-02");
        self.consolidate("previo", "2024-03");
    }
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn reports_prior_period_movements_and_current_balances_for_latest_period() {
    let fixture = Fixture::new();
    fixture.prepare();
    let original: Vec<_> = [
        &fixture.periods,
        &fixture.states,
        &fixture.journal,
        &fixture.accounts,
        &fixture.rates,
        &fixture.banks,
    ]
    .into_iter()
    .map(|path| (path.to_owned(), fs::read(path).unwrap()))
    .collect();

    let mn = fixture.report("MN");
    assert!(
        mn.status.success(),
        "{}",
        String::from_utf8_lossy(&mn.stderr)
    );
    let mut reader = csv::Reader::from_reader(mn.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        REPORT_HEADERS
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].iter().collect::<Vec<_>>(),
        [
            "011",
            "Cuenta corriente MN",
            "10401",
            "MN",
            "2024-03",
            "80.00",
            "0.00",
            "5.00",
            "0.00",
            "85.00",
            "0.00",
        ]
    );

    let us = fixture.report("US");
    assert!(
        us.status.success(),
        "{}",
        String::from_utf8_lossy(&us.stderr)
    );
    let us_rows: Vec<_> = csv::Reader::from_reader(us.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect();
    assert_eq!(us_rows.len(), 1);
    assert_eq!(us_rows[0].get(0), Some("022"));
    assert_eq!(us_rows[0].get(4), Some("2024-03"));
    assert_eq!(us_rows[0].get(5), Some("50.00"));
    assert_eq!(us_rows[0].get(7), Some("0.00"));
    assert_eq!(us_rows[0].get(9), Some("50.00"));

    let invalid = fixture.report("EUR");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("currency must be MN or US"));
    for (path, before) in original {
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "{} changed",
            path.display()
        );
    }

    fs::remove_dir_all(fixture.dir).unwrap();
}

#[test]
fn renders_bank_movements_and_balances_with_typst() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF check: typst and pdftotext are required");
        return;
    }

    let fixture = Fixture::new();
    fixture.prepare();
    let report = fixture.report("MN");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let data = fixture.dir.join("movement.csv");
    let pdf = fixture.dir.join("movement.pdf");
    fs::write(&data, report.stdout).unwrap();
    let compile = Command::new("typst")
        .args([
            "compile",
            "--root",
            "/",
            "--input",
            &format!("data={}", data.display()),
            "--input",
            "currency=MN",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/reports/movimiento-contable-bancario.typ"
            ),
        ])
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
        "Movimiento contable bancario",
        "Periodo: 2024-03",
        "Moneda: MN",
        "Cuenta corriente MN",
        "10401",
        "80.00",
        "5.00",
        "85.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    fs::remove_dir_all(fixture.dir).unwrap();
}
