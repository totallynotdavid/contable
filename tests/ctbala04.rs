use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: std::path::PathBuf,
    periods: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    accounts: std::path::PathBuf,
    rates: std::path::PathBuf,
    formats: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctbala04-{}-{}",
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
            formats: dir.join("formats.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,balance_sheet_format,alternate_balance_sheet_format\n",
                "101,Caja,A,1100,2100\n",
                "201,Capital,P,2100,2200\n",
                "901,Orden debe,O,9000,2900\n",
                "902,Orden haber,O,9000,2900\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-15,01,000001,MN,101,D,100.00\n",
                "2024-01-15,01,000001,MN,201,H,100.00\n",
                "2024-01-15,01,000001,MN,901,D,10.00\n",
                "2024-01-15,01,000001,MN,902,H,10.00\n",
                "2024-02-15,01,000002,MN,101,D,25.00\n",
                "2024-02-15,01,000002,MN,201,H,25.00\n",
            ),
        )
        .unwrap();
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
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n",
        )
        .unwrap();
        fs::write(
            &fixture.formats,
            concat!(
                "table,code,name\n",
                "10,1100,Activo corriente\n",
                "10,1200,Activo no corriente\n",
                "10,2100,Pasivo y patrimonio\n",
                "10,9000,Cuentas de orden\n",
                "20,2100,Activo alterno\n",
                "20,2200,Pasivo alterno\n",
                "20,2900,Orden alterno\n",
            ),
        )
        .unwrap();
        fixture.process();
        fixture
    }

    fn process(&self) {
        for voucher in ["000001", "000002"] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args(["01", voucher])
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
        table: &str,
        include_zero: &str,
        include_order: &str,
        mode: &str,
        page_break: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctbala04"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .args([
                "2024-02",
                "MN",
                table,
                include_zero,
                include_order,
                mode,
                page_break,
                "es",
            ])
            .output()
            .unwrap()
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

fn compile_report(
    data: &Path,
    table: &str,
    mode: &str,
    include_zero: &str,
    include_order: &str,
    page_break: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-02", "--input", "currency=MN"])
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("mode={mode}"))
        .arg("--input")
        .arg(format!("include-zero={include_zero}"))
        .arg("--input")
        .arg(format!("include-order={include_order}"))
        .arg("--input")
        .arg(format!("page-break-passive={page_break}"))
        .args(["--input", "language=es"])
        .arg(format!(
            "{}/reports/ctbala04.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn groups_balance_rubrics_and_honors_report_options() {
    let fixture = Fixture::new();
    let compact = fixture.emit("10", "N", "N", "dos-columnas", "N");
    assert_success(&compact);
    let compact_csv = String::from_utf8(compact.stdout).unwrap();
    assert_eq!(
        compact_csv,
        concat!(
            "scope,month,currency,format_table,account_type,format_code,format_name,debit_balance,credit_balance\n",
            "partial,2024-02,MN,10,A,1100,Activo corriente,125.00,0.00\n",
            "partial,2024-02,MN,10,P,2100,Pasivo y patrimonio,0.00,125.00\n",
        )
    );

    let alternate = fixture.emit("20", "N", "N", "dos-columnas", "N");
    assert_success(&alternate);
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert!(alternate_csv.contains("partial,2024-02,MN,20,A,2100,Activo alterno,125.00,0.00"));
    assert!(alternate_csv.contains("partial,2024-02,MN,20,P,2200,Pasivo alterno,0.00,125.00"));

    let complete = fixture.emit("10", "S", "S", "continuo", "S");
    assert_success(&complete);
    let complete_csv = String::from_utf8(complete.stdout).unwrap();
    assert!(complete_csv.contains("partial,2024-02,MN,10,A,1200,Activo no corriente,0.00,0.00"));
    assert!(complete_csv.contains("partial,2024-02,MN,10,O,9000,Cuentas de orden,10.00,10.00"));

    let csv = fixture.dir.join("ctbala04.csv");
    fs::write(&csv, complete_csv).unwrap();
    let pdf = fixture.dir.join("ctbala04.pdf");
    let rendered = compile_report(&csv, "10", "continuo", "S", "S", "S", &pdf);
    assert_success(&rendered);
    assert!(pdf.exists());
}

#[test]
fn rejects_a_passive_page_break_in_two_column_mode() {
    let fixture = Fixture::new();
    let output = fixture.emit("10", "N", "N", "dos-columnas", "S");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("only in continuous mode"));
}
