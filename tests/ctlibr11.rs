use std::{
    fs,
    path::{Path, PathBuf},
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
            "contable-ctlibr11-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            rates: directory.join("rates.csv"),
            directory,
        };
        fixture.write_inputs();
        fixture.finalize_and_consolidate();
        fixture
    }

    fn write_inputs(&self) {
        fs::write(&self.periods, "month,status\n").unwrap();
        fs::write(
            &self.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash,description\n",
                "2023-12-31,01,000001,P,,Saldo de apertura\n",
                "2024-01-10,01,000002,P,,Cobro de cliente\n",
                "2024-01-15,01,000003,P,,Pago a proveedor\n",
                "2024-01-20,01,000004,P,,Cobro en dólares\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type,balance_sheet_format,income_function_format,income_nature_format\n",
                "100,Caja,A,1101,,\n",
                "101,Bancos,A,1101,,\n",
                "201,Proveedores,P,2101,,\n",
                "601,Gastos,G,,1201,6101\n",
                "701,Ventas,G,,1301,7101\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,memo\n",
                "2023-12-31,01,000001,MN,100,D,1000.00,Saldo previo\n",
                "2023-12-31,01,000001,MN,201,H,1000.00,Contrapartida apertura\n",
                "2024-01-10,01,000002,MN,100,D,150.00,Ingreso caja\n",
                "2024-01-10,01,000002,MN,701,H,150.00,Venta\n",
                "2024-01-15,01,000003,MN,101,H,25.00,Egreso banco\n",
                "2024-01-15,01,000003,MN,601,D,25.00,Gasto\n",
                "2024-01-20,01,000004,US,100,D,300.00,Ingreso dólares\n",
                "2024-01-20,01,000004,US,201,H,300.00,Contrapartida dólares\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.rates,
            "date,currency,buy,sell\n2023-12-01,US,3.70,3.80\n2024-01-01,US,3.70,3.80\n",
        )
        .unwrap();
    }

    fn finalize_and_consolidate(&self) {
        for (subjournal, voucher) in [
            ("01", "000001"),
            ("01", "000002"),
            ("01", "000003"),
            ("01", "000004"),
        ] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args([subjournal, voucher])
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }

        for month in ["2023-12", "2024-01"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .arg(&self.rates)
                .arg(month)
                .output()
                .unwrap();
            assert_success(&consolidated);
            fs::write(&self.periods, consolidated.stdout).unwrap();
        }
    }

    fn emit(&self, glosa: &str, contra_summary: &str, start: &str, end: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctlibr11"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .args([
                "2024-01",
                start,
                end,
                "MN",
                glosa,
                "S",
                "S",
                "2024-01-31",
                contra_summary,
            ])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("company=Example Company")
        .arg("--input")
        .arg("company_extended=Example Company SAC")
        .arg(format!(
            "{}/reports/ctlibr11.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_monthly_cash_movements_balances_and_optional_contra_summary() {
    let fixture = Fixture::new();
    let output = fixture.emit("principal", "S", "100", "101");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let account = index("account");
    let contra_account = index("contra_account");
    let debit = index("debit");
    let credit = index("credit");
    let memo = index("memo");
    let opening = index("opening_balance");
    let closing = index("closing_balance");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let cash_opening = rows
        .iter()
        .find(|row| &row[record_type] == "opening_balance" && &row[account] == "100")
        .unwrap();
    assert_eq!(&cash_opening[opening], "1000.00");
    let movements = rows
        .iter()
        .filter(|row| &row[record_type] == "movement")
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 2);
    assert_eq!(&movements[0][memo], "Cobro de cliente");
    assert_eq!(&movements[0][debit], "150.00");
    assert_eq!(&movements[1][account], "101");
    assert_eq!(&movements[1][credit], "25.00");

    let cash_total = rows
        .iter()
        .find(|row| &row[record_type] == "account_total" && &row[account] == "100")
        .unwrap();
    assert_eq!(&cash_total[closing], "1150.00");
    let bank_total = rows
        .iter()
        .find(|row| &row[record_type] == "account_total" && &row[account] == "101")
        .unwrap();
    assert_eq!(&bank_total[closing], "-25.00");
    let contra = rows
        .iter()
        .filter(|row| &row[record_type] == "contra_account_total")
        .collect::<Vec<_>>();
    assert_eq!(contra.len(), 2);
    assert!(
        contra
            .iter()
            .any(|row| &row[contra_account] == "601" && &row[debit] == "25.00")
    );
    assert!(
        contra
            .iter()
            .any(|row| &row[contra_account] == "701" && &row[credit] == "150.00")
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Ingreso dólares"));

    if available("typst", &["--version"]) && available("pdftotext", &["-v"]) {
        let report = fixture.directory.join("ledger.csv");
        let pdf = fixture.directory.join("ledger.pdf");
        fs::write(&report, &output.stdout).unwrap();
        let rendered = compile(&report, &pdf);
        assert_success(&rendered);
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&text);
        let text = String::from_utf8(text.stdout).unwrap();
        for expected in [
            "Formato 1.1",
            "Caja",
            "Cobro de cliente",
            "Resumen por contra cuenta",
            "Paridad parcial",
            "1150.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    let movement_glosa = fixture.emit("movimientos", "N", "100", "101");
    assert_success(&movement_glosa);
    assert!(String::from_utf8_lossy(&movement_glosa.stdout).contains("Ingreso caja"));
    assert!(!String::from_utf8_lossy(&movement_glosa.stdout).contains("contra_account_total"));
}

#[test]
fn rejects_non_cash_ranges_and_invalid_report_options() {
    let fixture = Fixture::new();
    for output in [
        fixture.emit("principal", "S", "201", "201"),
        fixture.emit("principal", "yes", "100", "101"),
    ] {
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}
