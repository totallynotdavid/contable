use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctmayo04-{}-{}",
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
            directory,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type\n",
                "10,Activo,X\n",
                "101,Efectivo,X\n",
                "101001,Caja chica,A\n",
                "101002,Fondo fijo,A\n",
                "20,Pasivo,X\n",
                "201,Pasivo corriente,X\n",
                "201001,Saldo proveedor,P\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-02,01,000001,MN,101001,D,100.00\n",
                "2024-01-02,01,000001,MN,201001,H,100.00\n",
                "2024-01-04,01,000002,MN,101002,D,20.00\n",
                "2024-01-04,01,000002,MN,201001,H,20.00\n",
                "2024-02-02,01,000003,MN,101001,D,10.00\n",
                "2024-02-02,01,000003,MN,201001,H,10.00\n",
                "2024-02-04,01,000004,MN,101001,H,5.00\n",
                "2024-02-04,01,000004,MN,201001,D,5.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-02,01,000001,P,\n",
                "2024-01-04,01,000002,P,\n",
                "2024-02-02,01,000003,P,\n",
                "2024-02-04,01,000004,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            concat!(
                "date,currency,buy,sell\n",
                "2024-01-01,US,3.70,3.80\n",
                "2024-02-01,US,3.70,3.80\n",
            ),
        )
        .unwrap();
        for voucher in ["000001", "000002", "000003", "000004"] {
            let result = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&fixture.periods)
                .arg(&fixture.states)
                .arg(&fixture.journal)
                .arg(&fixture.accounts)
                .arg("01")
                .arg(voucher)
                .output()
                .unwrap();
            assert_success(&result);
            fs::write(&fixture.states, result.stdout).unwrap();
        }
        for month in ["2024-01", "2024-02"] {
            let result = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "definitivo"])
                .arg(&fixture.periods)
                .arg(&fixture.states)
                .arg(&fixture.journal)
                .arg(&fixture.accounts)
                .arg(&fixture.rates)
                .arg(month)
                .output()
                .unwrap();
            assert_success(&result);
            fs::write(&fixture.periods, result.stdout).unwrap();
        }
        fixture
    }

    fn report(&self, digits: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctmayo04"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args(["2024-01", "2024-02", digits, "MN"])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn emits_monthly_account_prefix_balances_and_renders_typst() {
    let fixture = Fixture::new();
    let result = fixture.report("2");
    assert_success(&result);

    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = index("record_type");
    let account = index("account");
    let name = index("account_name");
    let month = index("month");
    let previous = index("previous_balance");
    let debit = index("debit");
    let credit = index("credit");
    let current = index("current_balance");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 7);
    assert_eq!(rows[0].get(kind), Some("criteria"));
    assert_eq!(rows[1].get(account), Some("10"));
    assert_eq!(rows[1].get(name), Some("Activo"));
    assert_eq!(rows[1].get(month), Some("2024-01"));
    assert_eq!(rows[1].get(previous), Some("0.00"));
    assert_eq!(rows[1].get(debit), Some("120.00"));
    assert_eq!(rows[1].get(credit), Some("0.00"));
    assert_eq!(rows[1].get(current), Some("120.00"));
    assert_eq!(rows[2].get(month), Some("2024-02"));
    assert_eq!(rows[2].get(previous), Some("120.00"));
    assert_eq!(rows[2].get(debit), Some("10.00"));
    assert_eq!(rows[2].get(credit), Some("5.00"));
    assert_eq!(rows[2].get(current), Some("125.00"));
    assert_eq!(rows[3].get(account), Some("20"));
    assert_eq!(rows[3].get(name), Some("Pasivo"));
    assert_eq!(rows[3].get(previous), Some("0.00"));
    assert_eq!(rows[3].get(current), Some("-120.00"));
    assert_eq!(rows[4].get(previous), Some("-120.00"));
    assert_eq!(rows[4].get(current), Some("-125.00"));
    assert_eq!(rows[5].get(kind), Some("period_total"));
    assert_eq!(rows[5].get(month), Some("2024-01"));
    assert_eq!(rows[5].get(current), Some("0.00"));
    assert_eq!(rows[6].get(kind), Some("period_total"));
    assert_eq!(rows[6].get(month), Some("2024-02"));
    assert_eq!(rows[6].get(current), Some("0.00"));

    if !available("typst", &["--version"]) {
        eprintln!("skipping Typst/PDF check: typst is not installed");
        return;
    }
    let csv_path = fixture.directory.join("ctmayo04.csv");
    let pdf = fixture.directory.join("ctmayo04.pdf");
    fs::write(&csv_path, result.stdout).unwrap();
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .args([
            "--input",
            "month-start=2024-01",
            "--input",
            "month-end=2024-02",
        ])
        .args(["--input", "digits=2", "--input", "currency=MN"])
        .arg(format!(
            "{}/reports/ctmayo04.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert_success(&compiled);
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    if available("pdftotext", &["-v"]) {
        assert_success(&text);
        let text = String::from_utf8(text.stdout).unwrap();
        for expected in [
            "Libro Mayor resumido",
            "Paridad parcial",
            "Activo",
            "Pasivo",
            "2024-01",
            "2024-02",
            "125.00",
            "-125.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    let full_account = fixture.report("8");
    assert_success(&full_account);
    assert!(String::from_utf8_lossy(&full_account.stdout).contains("101001"));

    let three_digits = fixture.report("3");
    assert_success(&three_digits);
    let three_digits = String::from_utf8(three_digits.stdout).unwrap();
    assert!(three_digits.contains(",101,Efectivo,"));
    assert!(three_digits.contains(",201,Pasivo corriente,"));

    let invalid_digits = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo04"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.rates)
        .args(["2024-01", "2024-02", "4", "MN"])
        .output()
        .unwrap();
    assert!(!invalid_digits.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_digits.stderr).contains("2, 3, or 8"),
        "{}",
        String::from_utf8_lossy(&invalid_digits.stderr)
    );
}
