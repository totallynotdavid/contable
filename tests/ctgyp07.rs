use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    loop {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "contable-{prefix}-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&directory) {
            Ok(()) => return directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary fixture directory: {error}"),
        }
    }
}

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    formats: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = temp_dir("ctgyp07");
        let fixture = Self {
            periods: dir.join("periods.csv"),
            states: dir.join("states.csv"),
            journal: dir.join("journal.csv"),
            accounts: dir.join("accounts.csv"),
            rates: dir.join("rates.csv"),
            formats: dir.join("formats.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,income_function_format,income_nature_format\n",
                "101,Caja,A,,\n",
                "4010,Ventas,G,4000,\n",
                "6010,Gastos,G,6000,8000\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-15,01,000001,MN,101,D,50.00\n",
                "2024-01-15,01,000001,MN,4010,H,50.00\n",
                "2024-02-15,01,000002,MN,101,D,20.00\n",
                "2024-02-15,01,000002,MN,4010,H,20.00\n",
                "2024-02-20,01,000003,MN,6010,D,5.00\n",
                "2024-02-20,01,000003,MN,101,H,5.00\n",
                "2024-01-16,01,000004,US,101,D,10.00\n",
                "2024-01-16,01,000004,US,4010,H,10.00\n",
                "2024-02-16,01,000005,US,101,D,20.00\n",
                "2024-02-16,01,000005,US,4010,H,20.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-15,01,000001,P,\n",
                "2024-02-15,01,000002,P,\n",
                "2024-02-20,01,000003,P,\n",
                "2024-01-16,01,000004,P,\n",
                "2024-02-16,01,000005,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n",
        )
        .unwrap();
        fs::write(
            &fixture.formats,
            concat!(
                "table,code,name\n",
                "11,4000,Ventas\n",
                "11,6000,Gastos\n",
                "13,8000,Gastos por naturaleza\n",
            ),
        )
        .unwrap();
        fixture.consolidate();
        fixture
    }

    fn consolidate(&self) {
        for (subjournal, voucher) in [
            ("01", "000001"),
            ("01", "000002"),
            ("01", "000003"),
            ("01", "000004"),
            ("01", "000005"),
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
        for month in ["2024-01", "2024-02"] {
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

    fn emit(
        &self,
        command: &str,
        statement: &str,
        form: &str,
        initial: &str,
        final_month: &str,
        currency: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args([command])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .args([initial, final_month, currency, statement, form])
            .output()
            .unwrap()
    }

    fn source_snapshot(&self) -> Vec<Vec<u8>> {
        vec![
            fs::read(&self.periods).unwrap(),
            fs::read(&self.states).unwrap(),
            fs::read(&self.journal).unwrap(),
            fs::read(&self.accounts).unwrap(),
            fs::read(&self.rates).unwrap(),
            fs::read(&self.formats).unwrap(),
        ]
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn compile_report(data: &Path, from: &str, to: &str, form: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("from={from}"))
        .arg("--input")
        .arg(format!("to={to}"))
        .args(["--input", "currency=MN", "--input", "statement=funcion"])
        .arg("--input")
        .arg(format!("form={form}"))
        .arg(format!(
            "{}/reports/ctgyp07.typ",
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
        .expect("run pdftotext");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn compares_monthly_function_and_nature_movements_and_renders_both_forms() {
    let fixture = Fixture::new();
    let source_snapshot = fixture.source_snapshot();
    let function = fixture.emit("ctgyp07", "funcion", "80", "2024-01", "2024-02", "MN");
    assert_success(&function);
    let function_csv = String::from_utf8(function.stdout).unwrap();
    assert_eq!(
        function_csv,
        concat!(
            "scope,format_table,format_code,format_name,account,account_name,type,currency,2024-01_debit,2024-01_credit,2024-02_debit,2024-02_credit\n",
            "partial,11,4000,Ventas,4010,Ventas,G,MN,0.00,50.00,0.00,20.00\n",
            "partial,11,6000,Gastos,6010,Gastos,G,MN,0.00,0.00,5.00,0.00\n",
        )
    );

    let alias = fixture.emit("ctgyp03", "funcion", "80", "2024-01", "2024-02", "MN");
    assert_success(&alias);
    assert_eq!(alias.stdout, function_csv.as_bytes());

    let nature = fixture.emit("ctgyp07", "naturaleza", "132", "2024-01", "2024-02", "MN");
    assert_success(&nature);
    assert!(
        String::from_utf8(nature.stdout)
            .unwrap()
            .contains("partial,13,8000,Gastos por naturaleza,6010,Gastos,G,MN,0.00,0.00,5.00,0.00")
    );

    let us = fixture.emit("ctgyp07", "funcion", "132", "2024-01", "2024-02", "US");
    assert_success(&us);
    assert!(
        String::from_utf8(us.stdout)
            .unwrap()
            .contains("partial,11,4000,Ventas,4010,Ventas,G,US,0.00,10.00,0.00,20.00")
    );

    let csv_path = fixture.dir.join("ctgyp07.csv");
    fs::write(&csv_path, function_csv).unwrap();
    for form in ["80", "132"] {
        let pdf = fixture.dir.join(format!("ctgyp07-{form}.pdf"));
        let rendered = compile_report(&csv_path, "2024-01", "2024-02", form, &pdf);
        assert_success(&rendered);
        assert!(pdf.exists());
        let text = pdf_text(&pdf);
        for expected in ["2024-01", "2024-02", "Ventas", "4010", "Trabajo parcial"] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }
    assert_eq!(fixture.source_snapshot(), source_snapshot);
}

#[test]
fn splits_the_eighty_column_report_after_six_months() {
    let dir = temp_dir("ctgyp07-report");
    let mut header = String::from(
        "scope,format_table,format_code,format_name,account,account_name,type,currency",
    );
    let mut row = String::from("partial,11,4000,Ventas,4010,Ventas,G,MN");
    for month in 1..=12 {
        header.push_str(&format!(",2024-{month:02}_debit,2024-{month:02}_credit"));
        row.push_str(",1.00,2.00");
    }
    let csv = dir.join("ctgyp07.csv");
    fs::write(&csv, format!("{header}\n{row}\n")).unwrap();
    let pdf = dir.join("ctgyp07-80.pdf");
    let rendered = compile_report(&csv, "2024-01", "2024-12", "80", &pdf);
    assert_success(&rendered);
    let text = pdf_text(&pdf);
    for month in ["2024-01", "2024-06", "2024-07", "2024-12"] {
        assert!(text.contains(month), "missing {month} in {text}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_reversed_or_cross_year_month_ranges() {
    let fixture = Fixture::new();
    let reversed = fixture.emit("ctgyp07", "funcion", "80", "2024-02", "2024-01", "MN");
    assert!(!reversed.status.success());
    assert!(String::from_utf8_lossy(&reversed.stderr).contains("on or before"));

    let cross_year = fixture.emit("ctgyp07", "funcion", "80", "2024-12", "2025-01", "MN");
    assert!(!cross_year.status.success());
    assert!(String::from_utf8_lossy(&cross_year.stderr).contains("same year"));
}

#[test]
fn rejects_a_changed_finalized_voucher_outside_the_selected_month() {
    let fixture = Fixture::new();
    let original = fs::read_to_string(&fixture.journal).unwrap();
    let changed = original.replace(
        "2024-01-15,01,000001,MN,101,D,50.00",
        "2024-01-15,01,000001,MN,101,D,51.00",
    );
    assert_ne!(changed, original);
    fs::write(&fixture.journal, &changed).unwrap();

    let report = fixture.emit("ctgyp07", "funcion", "80", "2024-02", "2024-02", "MN");
    assert!(!report.status.success());
    assert!(report.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&report.stderr).contains("changed since finalization"),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    assert_eq!(fs::read_to_string(&fixture.journal).unwrap(), changed);
}
