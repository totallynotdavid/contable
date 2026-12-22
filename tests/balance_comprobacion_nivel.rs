use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const REPORT_HEADERS: &str =
    "account,name,level,currency,debit,credit,debit_balance,credit_balance\n";

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-balance-level-{}-{}",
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
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type\n",
                "10,Activo,X\n",
                "101,Efectivo,X\n",
                "1010,Caja chica,X\n",
                "101001,Caja principal,A\n",
                "101002,Fondo fijo,A\n",
                "20,Pasivo,X\n",
                "201,Pasivo corriente,X\n",
                "2010,Cuentas por pagar,X\n",
                "201001,Saldo proveedor,P\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-02,01,000001,MN,101001,D,100.00\n",
                "2024-01-02,01,000001,MN,101002,H,20.00\n",
                "2024-01-02,01,000001,MN,201001,H,80.00\n",
                "2024-01-02,01,000002,US,101001,D,5.00\n",
                "2024-01-02,01,000002,US,201001,H,5.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-02,01,000001,P,\n",
                "2024-01-02,01,000002,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n",
        )
        .unwrap();

        for voucher in ["000001", "000002"] {
            let result = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&fixture.periods)
                .arg(&fixture.states)
                .arg(&fixture.journal)
                .arg(&fixture.accounts)
                .args(["01", voucher])
                .output()
                .unwrap();
            assert_success(&result);
            fs::write(&fixture.states, result.stdout).unwrap();
        }

        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "definitivo"])
            .arg(&fixture.periods)
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .arg(&fixture.accounts)
            .arg(&fixture.rates)
            .arg("2024-01")
            .output()
            .unwrap();
        assert_success(&result);
        fs::write(&fixture.periods, result.stdout).unwrap();
        fixture
    }

    fn report(&self, level: &str, currency: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["balance-comprobacion", "nivel"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args(["2024-01", level, currency])
            .output()
            .unwrap()
    }

    fn ctbala02_report(&self, level: &str, currency: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("ctbala02")
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args(["2024-01", level, currency])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn compile(data: &Path, digits: &str, currency: &str, spacing: Option<&str>, pdf: &Path) -> Output {
    let mut command = Command::new("typst");
    command
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-01", "--input"])
        .arg(format!("digits={digits}"))
        .args(["--input"])
        .arg(format!("currency={currency}"));
    if let Some(spacing) = spacing {
        command.arg("--input").arg(format!("spacing={spacing}"));
    }
    command
        .arg(format!(
            "{}/reports/balance-comprobacion-nivel.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    String::from_utf8(text.stdout).unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn groups_cumulative_balances_by_title_account_prefix() {
    let fixture = Fixture::new();
    for (level, expected) in [
        (
            "2",
            concat!(
                "10,Activo,2,MN,100.00,20.00,80.00,0.00\n",
                "20,Pasivo,2,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
        (
            "3",
            concat!(
                "101,Efectivo,3,MN,100.00,20.00,80.00,0.00\n",
                "201,Pasivo corriente,3,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
        (
            "4",
            concat!(
                "1010,Caja chica,4,MN,100.00,20.00,80.00,0.00\n",
                "2010,Cuentas por pagar,4,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
    ] {
        let result = fixture.report(level, "MN");
        assert_success(&result);
        let csv = String::from_utf8(result.stdout).unwrap();
        assert_eq!(csv, format!("{REPORT_HEADERS}{expected}"));
    }

    let foreign_currency = fixture.report("2", "US");
    assert_success(&foreign_currency);
    assert_eq!(
        String::from_utf8(foreign_currency.stdout).unwrap(),
        concat!(
            "account,name,level,currency,debit,credit,debit_balance,credit_balance\n",
            "10,Activo,2,US,5.00,0.00,5.00,0.00\n",
            "20,Pasivo,2,US,0.00,5.00,0.00,5.00\n",
        )
    );

    for level in ["5", "02"] {
        let invalid_level = fixture.report(level, "MN");
        assert!(!invalid_level.status.success());
        assert!(String::from_utf8_lossy(&invalid_level.stderr).contains("2, 3, or 4"));
    }
}

#[test]
fn renders_grouped_balance_with_typst() {
    if !available("typst", &["--version"]) {
        eprintln!("skipping PDF check: typst is not installed");
        return;
    }

    let fixture = Fixture::new();
    let result = fixture.report("2", "MN");
    assert_success(&result);
    let data = fixture.dir.join("balance-level.csv");
    let pdf = fixture.dir.join("balance-level.pdf");
    fs::write(&data, result.stdout).unwrap();
    let compiled = compile(&data, "2", "MN", None, &pdf);
    assert_success(&compiled);
    if available("pdftotext", &["-v"]) {
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&text);
        let text = String::from_utf8(text.stdout).unwrap();
        for expected in ["Balance de comprobación", "2 dígitos", "Activo", "Pasivo"] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }
}

#[test]
fn ctbala02_exact_route_emits_grouped_balances_and_uses_the_form_spacing_default() {
    let fixture = Fixture::new();
    let source_files = [
        &fixture.periods,
        &fixture.states,
        &fixture.journal,
        &fixture.accounts,
        &fixture.rates,
    ];
    let snapshots = source_files
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    for (level, expected) in [
        (
            "2",
            concat!(
                "10,Activo,2,MN,100.00,20.00,80.00,0.00\n",
                "20,Pasivo,2,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
        (
            "3",
            concat!(
                "101,Efectivo,3,MN,100.00,20.00,80.00,0.00\n",
                "201,Pasivo corriente,3,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
        (
            "4",
            concat!(
                "1010,Caja chica,4,MN,100.00,20.00,80.00,0.00\n",
                "2010,Cuentas por pagar,4,MN,0.00,80.00,0.00,80.00\n",
            ),
        ),
    ] {
        let result = fixture.ctbala02_report(level, "MN");
        assert_success(&result);
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!("{REPORT_HEADERS}{expected}")
        );
    }

    let us = fixture.ctbala02_report("2", "US");
    assert_success(&us);
    assert_eq!(
        String::from_utf8(us.stdout).unwrap(),
        concat!(
            "account,name,level,currency,debit,credit,debit_balance,credit_balance\n",
            "10,Activo,2,US,5.00,0.00,5.00,0.00\n",
            "20,Pasivo,2,US,0.00,5.00,0.00,5.00\n",
        )
    );

    let data = fixture.dir.join("ctbala02.csv");
    fs::write(&data, fixture.ctbala02_report("2", "MN").stdout).unwrap();
    for (spacing, input) in [("one-line default", None), ("two-line", Some("2"))] {
        let pdf = fixture.dir.join(format!("ctbala02-{spacing}.pdf"));
        let compiled = compile(&data, "2", "MN", input, &pdf);
        assert_success(&compiled);
        let text = pdf_text(&pdf);
        for expected in [
            "Balance de comprobación",
            "2 dígitos",
            "Activo",
            "Pasivo",
            "80.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    let missing_args = Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctbala02")
        .output()
        .unwrap();
    assert!(!missing_args.status.success());
    assert!(String::from_utf8_lossy(&missing_args.stderr).contains("usage: contable ctbala02"));

    for (path, expected) in source_files.iter().zip(snapshots) {
        assert_eq!(
            fs::read(path).unwrap(),
            expected,
            "{} changed",
            path.display()
        );
    }
}
