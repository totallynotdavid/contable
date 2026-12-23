use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-ctbaex08-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary fixture directory: {error}"),
        }
    }
}

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    external_accounts: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            rates: directory.join("rates.csv"),
            external_accounts: directory.join("external-accounts.csv"),
            directory,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-15,01,000001,P,\n",
                "2024-02-15,01,000002,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format,legacy_PCTAEXT\n",
                "10100001,Cash,A,10,,,,110\n",
                "10100002,Bank,A,10,,,,110\n",
                "20100001,Payable,P,20,,,,210\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-15,01,000001,MN,10100001,D,50.00\n",
                "2024-01-15,01,000001,MN,10100002,D,20.00\n",
                "2024-01-15,01,000001,MN,20100001,H,70.00\n",
                "2024-01-15,01,000001,US,10100001,D,5.00\n",
                "2024-01-15,01,000001,US,10100002,D,5.00\n",
                "2024-01-15,01,000001,US,20100001,H,10.00\n",
                "2024-02-15,01,000002,MN,10100001,D,100.00\n",
                "2024-02-15,01,000002,MN,10100001,H,20.00\n",
                "2024-02-15,01,000002,MN,10100002,D,25.00\n",
                "2024-02-15,01,000002,MN,20100001,H,105.00\n",
                "2024-02-15,01,000002,US,10100001,D,10.00\n",
                "2024-02-15,01,000002,US,10100001,H,2.00\n",
                "2024-02-15,01,000002,US,10100002,D,2.00\n",
                "2024-02-15,01,000002,US,20100001,H,10.00\n",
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
        fs::write(
            &fixture.external_accounts,
            "code,description,account_type\n110,Cash and bank,A\n210,Payables,P\n",
        )
        .unwrap();

        for voucher in ["000001", "000002"] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&fixture.periods)
                .arg(&fixture.states)
                .arg(&fixture.journal)
                .arg(&fixture.accounts)
                .args(["01", voucher])
                .output()
                .unwrap();
            assert!(
                finalized.status.success(),
                "{}",
                String::from_utf8_lossy(&finalized.stderr)
            );
            fs::write(&fixture.states, finalized.stdout).unwrap();
        }

        for month in ["2024-01", "2024-02"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&fixture.periods)
                .arg(&fixture.states)
                .arg(&fixture.journal)
                .arg(&fixture.accounts)
                .arg(&fixture.rates)
                .arg(month)
                .output()
                .unwrap();
            assert!(
                consolidated.status.success(),
                "{}",
                String::from_utf8_lossy(&consolidated.stderr)
            );
            fs::write(&fixture.periods, consolidated.stdout).unwrap();
        }
        fixture
    }

    fn report(&self, currency: &str, net: &str, spacing: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbaex08"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.external_accounts)
            .args(["2024-02", currency, net, spacing])
            .output()
            .unwrap()
    }

    fn snapshot(&self) -> Vec<Vec<u8>> {
        [
            &self.periods,
            &self.states,
            &self.journal,
            &self.accounts,
            &self.rates,
            &self.external_accounts,
        ]
        .into_iter()
        .map(|path| fs::read(path).unwrap())
        .collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.directory).unwrap();
    }
}

fn rows(output: &Output) -> Vec<csv::StringRecord> {
    csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect()
}

fn row<'a>(
    rows: &'a [csv::StringRecord],
    record_type: &str,
    account: &str,
) -> &'a csv::StringRecord {
    let code_column = if record_type == "account" { 8 } else { 6 };
    rows.iter()
        .find(|row| row.get(0) == Some(record_type) && row.get(code_column) == Some(account))
        .unwrap_or_else(|| panic!("missing {record_type} row for {account}"))
}

fn assert_amounts(row: &csv::StringRecord, expected: [&str; 7]) {
    for (column, expected) in (10..17).zip(expected) {
        assert_eq!(row.get(column), Some(expected));
    }
}

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-02", "--input", "currency=MN"])
        .arg(format!(
            "{}/reports/ctbaex08.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn exact_ctbaex08_route_groups_external_balances_by_currency_and_net_option() {
    let fixture = Fixture::new();
    let source_snapshot = fixture.snapshot();

    let mn_net = fixture.report("MN", "S", "1");
    assert!(
        mn_net.status.success(),
        "{}",
        String::from_utf8_lossy(&mn_net.stderr)
    );
    let net_rows = rows(&mn_net);
    assert_eq!(net_rows[0].get(1), Some("partial"));
    assert_eq!(net_rows[0].get(2), Some("2024-02"));
    assert_eq!(net_rows[0].get(3), Some("MN"));
    assert_eq!(net_rows[0].get(4), Some("S"));
    assert_amounts(
        row(&net_rows, "external", "110"),
        [
            "125.00", "20.00", "105.00", "105.00", "0.00", "70.00", "175.00",
        ],
    );
    assert_amounts(
        row(&net_rows, "account", "10100001"),
        [
            "100.00", "20.00", "80.00", "80.00", "0.00", "50.00", "130.00",
        ],
    );
    assert_amounts(
        row(&net_rows, "account", "10100002"),
        ["25.00", "0.00", "25.00", "25.00", "0.00", "20.00", "45.00"],
    );

    let mn_gross = fixture.report("MN", "N", "2");
    assert!(
        mn_gross.status.success(),
        "{}",
        String::from_utf8_lossy(&mn_gross.stderr)
    );
    assert_amounts(
        row(&rows(&mn_gross), "external", "110"),
        [
            "125.00", "20.00", "105.00", "125.00", "20.00", "70.00", "175.00",
        ],
    );

    let us = fixture.report("US", "S", "1");
    assert!(
        us.status.success(),
        "{}",
        String::from_utf8_lossy(&us.stderr)
    );
    assert_amounts(
        row(&rows(&us), "external", "110"),
        ["12.00", "2.00", "10.00", "10.00", "0.00", "10.00", "20.00"],
    );
    assert_amounts(
        row(&rows(&us), "external", "210"),
        [
            "0.00", "10.00", "-10.00", "0.00", "10.00", "-10.00", "-20.00",
        ],
    );

    let csv_path = fixture.directory.join("ctbaex08.csv");
    let pdf_path = fixture.directory.join("ctbaex08.pdf");
    fs::write(&csv_path, &mn_net.stdout).unwrap();
    let rendered = compile_report(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    for expected in [
        "Comprobación Exterior · CTBAEX08",
        "Reporte parcial",
        "Cash and bank",
        "Payables",
        "175.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    let invalid_month = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbaex08"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .arg(&fixture.rates)
        .arg(&fixture.external_accounts)
        .args(["2024-13", "MN", "S", "1"])
        .output()
        .unwrap();
    assert!(!invalid_month.status.success());
    assert!(invalid_month.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid_month.stderr).contains("YYYY-MM"));
    assert_eq!(fixture.snapshot(), source_snapshot);
}
