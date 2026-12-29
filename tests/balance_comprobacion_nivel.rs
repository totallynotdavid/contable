use std::{
    fmt::Write as _,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const REPORT_HEADERS: &str =
    "account,name,level,currency,debit,credit,debit_balance,credit_balance\n";
const MONTHLY_HEADERS: &str = concat!(
    "account,name,level,currency,debit,credit,debit_balance,credit_balance,",
    "prior_debit_balance,prior_credit_balance,month_debit,month_credit\n",
);
static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    month: &'static str,
}

impl Fixture {
    fn empty(month: &'static str) -> Self {
        let dir = loop {
            let path = std::env::temp_dir().join(format!(
                "contable-balance-level-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", path.display()),
            }
        };
        let fixture = Self {
            periods: dir.join("periods.csv"),
            states: dir.join("states.csv"),
            journal: dir.join("journal.csv"),
            accounts: dir.join("accounts.csv"),
            rates: dir.join("rates.csv"),
            dir,
            month,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fixture
    }

    fn new() -> Self {
        let fixture = Self::empty("2024-01");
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

        fixture.close(&[("01", "000001"), ("01", "000002")]);
        fixture
    }

    fn close(&self, vouchers: &[(&str, &str)]) {
        for &(subjournal, voucher) in vouchers {
            let result = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args([subjournal, voucher])
                .output()
                .unwrap();
            assert_success(&result);
            fs::write(&self.states, result.stdout).unwrap();
        }

        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "definitivo"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(self.month)
            .output()
            .unwrap();
        assert_success(&result);
        fs::write(&self.periods, result.stdout).unwrap();
    }

    fn report(&self, level: &str, currency: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["balance-comprobacion", "nivel"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args([self.month, level, currency])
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
            .args([self.month, level, currency])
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

fn compile(
    data: &Path,
    month: &str,
    digits: &str,
    currency: &str,
    spacing: Option<&str>,
    pdf: &Path,
) -> Output {
    let mut command = Command::new("typst");
    command
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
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
    let compiled = compile(&data, fixture.month, "2", "MN", None, &pdf);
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
                "10,Activo,2,MN,100.00,20.00,80.00,0.00,0.00,0.00,100.00,20.00\n",
                "20,Pasivo,2,MN,0.00,80.00,0.00,80.00,0.00,0.00,0.00,80.00\n",
            ),
        ),
        (
            "3",
            concat!(
                "101,Efectivo,3,MN,100.00,20.00,80.00,0.00,0.00,0.00,100.00,20.00\n",
                "201,Pasivo corriente,3,MN,0.00,80.00,0.00,80.00,0.00,0.00,0.00,80.00\n",
            ),
        ),
        (
            "4",
            concat!(
                "1010,Caja chica,4,MN,100.00,20.00,80.00,0.00,0.00,0.00,100.00,20.00\n",
                "2010,Cuentas por pagar,4,MN,0.00,80.00,0.00,80.00,0.00,0.00,0.00,80.00\n",
            ),
        ),
    ] {
        let result = fixture.ctbala02_report(level, "MN");
        assert_success(&result);
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            format!("{MONTHLY_HEADERS}{expected}")
        );
    }

    let us = fixture.ctbala02_report("2", "US");
    assert_success(&us);
    assert_eq!(
        String::from_utf8(us.stdout).unwrap(),
        format!(
            "{MONTHLY_HEADERS}{}",
            concat!(
                "10,Activo,2,US,5.00,0.00,5.00,0.00,0.00,0.00,5.00,0.00\n",
                "20,Pasivo,2,US,0.00,5.00,0.00,5.00,0.00,0.00,0.00,5.00\n",
            )
        )
    );

    let data = fixture.dir.join("ctbala02.csv");
    fs::write(&data, fixture.ctbala02_report("2", "MN").stdout).unwrap();
    for (spacing, input) in [("one-line default", None), ("two-line", Some("2"))] {
        let pdf = fixture.dir.join(format!("ctbala02-{spacing}.pdf"));
        let compiled = compile(&data, fixture.month, "2", "MN", input, &pdf);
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

#[test]
fn ctbala02_matches_the_january_trial_balance_in_the_concar_manual() {
    // Concar CB v2.2, page 200. Reconstruct vouchers from the printed
    // opening balances and monthly movements. Blanks in the report are zero.
    let printed_rows = [
        (
            "10",
            ["15800.00", "0.00", "0.00", "0.00", "15800.00", "0.00"],
        ),
        ("12", ["2627.20", "0.00", "0.00", "0.00", "2627.20", "0.00"]),
        ("20", ["2400.00", "0.00", "0.00", "0.00", "2400.00", "0.00"]),
        ("33", ["7160.00", "0.00", "0.00", "0.00", "7160.00", "0.00"]),
        ("39", ["0.00", "1099.17", "0.00", "0.00", "0.00", "1099.17"]),
        (
            "40",
            ["0.00", "2332.00", "198.00", "0.00", "0.00", "2134.00"],
        ),
        ("41", ["0.00", "750.00", "0.00", "0.00", "0.00", "750.00"]),
        (
            "42",
            ["0.00", "2835.80", "0.00", "1298.00", "0.00", "4133.80"],
        ),
        (
            "50",
            ["0.00", "15000.00", "0.00", "0.00", "0.00", "15000.00"],
        ),
        ("59", ["0.00", "5970.23", "0.00", "0.00", "0.00", "5970.23"]),
        ("63", ["0.00", "0.00", "1100.00", "0.00", "1100.00", "0.00"]),
        ("79", ["0.00", "0.00", "0.00", "1100.00", "0.00", "1100.00"]),
        ("91", ["0.00", "0.00", "700.00", "0.00", "700.00", "0.00"]),
        ("94", ["0.00", "0.00", "200.00", "0.00", "200.00", "0.00"]),
        ("95", ["0.00", "0.00", "200.00", "0.00", "200.00", "0.00"]),
    ];
    let fixture = Fixture::empty("2013-01");
    let mut accounts = String::from("code,name,type\n");
    let mut journal = String::from("date,subjournal,voucher,currency,account,side,amount\n");
    for (title, [prior_debit, prior_credit, debit, credit, ..]) in printed_rows {
        let account = format!("{title}0001");
        writeln!(
            accounts,
            "{title},Título {title},X\n{account},Cuenta {account},A"
        )
        .unwrap();
        for (date, subjournal, side, amount) in [
            ("2013-01-01", "00", "D", prior_debit),
            ("2013-01-01", "00", "H", prior_credit),
            ("2013-01-31", "01", "D", debit),
            ("2013-01-31", "01", "H", credit),
        ] {
            if amount != "0.00" {
                writeln!(
                    journal,
                    "{date},{subjournal},000001,MN,{account},{side},{amount}"
                )
                .unwrap();
            }
        }
    }
    fs::write(&fixture.accounts, accounts).unwrap();
    fs::write(&fixture.journal, &journal).unwrap();
    fs::write(
        &fixture.rates,
        "date,currency,buy,sell\n2013-01-01,US,2.50,2.60\n",
    )
    .unwrap();
    fs::write(
        &fixture.states,
        "date,subjournal,voucher,status,finalized_hash\n2013-01-01,00,000001,P,\n2013-01-31,01,000001,P,\n",
    )
    .unwrap();
    fixture.close(&[("00", "000001"), ("01", "000001")]);

    let result = fixture.ctbala02_report("2", "MN");
    assert_success(&result);
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let amounts = [
        "prior_debit_balance",
        "prior_credit_balance",
        "month_debit",
        "month_credit",
        "debit_balance",
        "credit_balance",
    ];
    let columns = amounts.map(|name| headers.iter().position(|header| header == name).unwrap());
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), printed_rows.len());
    for (row, (title, expected)) in rows.iter().zip(printed_rows) {
        assert_eq!(&row[0], title);
        assert_eq!(columns.map(|column| &row[column]), expected, "{title}");
    }
    assert_eq!(fs::read_to_string(&fixture.journal).unwrap(), journal);

    let data = fixture.dir.join("manual-balance.csv");
    let pdf = fixture.dir.join("manual-balance.pdf");
    fs::write(&data, result.stdout).unwrap();
    assert_success(&compile(&data, fixture.month, "2", "MN", None, &pdf));
    let text = pdf_text(&pdf);
    for expected in [
        "Saldo anterior",
        "Movimiento del mes",
        "Saldo actual",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    let footer = text
        .lines()
        .find(|line| line.trim_start().starts_with("Total"))
        .unwrap();
    assert_eq!(
        footer.split_whitespace().collect::<Vec<_>>(),
        [
            "Total", "27987.20", "27987.20", "2398.00", "2398.00", "30187.20", "30187.20"
        ],
    );
}
