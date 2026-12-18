use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    formats: PathBuf,
    adjustments: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ganancias-perdidas-historico-ajustado-{}-{}",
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
            adjustments: dir.join("adjustments.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,income_function_format,income_nature_format,alternate_income_function_format,alternate_income_nature_format,inflation_adjustment\n",
                "101,Caja,A,,,,,N\n",
                "4010,Ventas,G,4000,,9000,,S\n",
                "6010,Gastos,G,6000,8000,10000,13000,N\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-15,01,000001,MN,101,D,100.00\n",
                "2024-01-15,01,000001,MN,4010,H,100.00\n",
                "2024-02-15,01,000002,MN,101,D,20.00\n",
                "2024-02-15,01,000002,MN,4010,H,20.00\n",
                "2024-02-20,01,000003,MN,6010,D,5.00\n",
                "2024-02-20,01,000003,MN,101,H,5.00\n",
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
            &fixture.formats,
            concat!(
                "table,code,name\n",
                "11,4000,Ventas netas\n",
                "11,6000,Gastos administrativos\n",
                "11,7000,Otros ingresos\n",
                "13,8000,Gastos por naturaleza\n",
                "21,9000,Ventas alternas\n",
                "23,13000,Gastos alternos\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.adjustments,
            concat!(
                "month,currency,account,side,amount\n",
                "2024-01,MN,4010,D,10.00\n",
                "2024-02,MN,4010,H,3.00\n",
            ),
        )
        .unwrap();
        fixture.consolidate();
        fixture
    }

    fn consolidate(&self) {
        for (subjournal, voucher) in [("01", "000001"), ("01", "000002"), ("01", "000003")] {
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

    fn emit(&self, table: &str, columns: &str, include_zero: &str, language: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ganancias-perdidas", "historico-ajustado"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .arg(&self.adjustments)
            .args(["2024-02", "MN", table, columns, include_zero, language])
            .output()
            .unwrap()
    }

    fn emit_ctgyp02(
        &self,
        table: &str,
        columns: &str,
        include_zero: &str,
        language: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctgyp02", "historico-ajustado"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .arg(&self.adjustments)
            .args(["2024-02", "MN", table, columns, include_zero, language])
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

#[test]
fn sql_menu_ctgyp02_reuses_the_historical_adjusted_workpaper() {
    let fixture = Fixture::new();
    let expected = fixture.emit("11", "ambos", "S", "es");
    let alias = fixture.emit_ctgyp02("11", "ambos", "S", "es");
    assert_success(&expected);
    assert_success(&alias);
    assert_eq!(alias.stdout, expected.stdout);
}

fn compile_report(
    data: &Path,
    table: &str,
    columns: &str,
    include_zero: &str,
    language: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-02", "--input", "currency=MN"])
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("columns={columns}"))
        .arg("--input")
        .arg(format!("include-zero={include_zero}"))
        .arg("--input")
        .arg(format!("language={language}"))
        .arg(format!(
            "{}/reports/ganancias-perdidas-historico-ajustado.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_historical_adjusted_monthly_and_accumulated_workpaper_and_report() {
    let fixture = Fixture::new();
    let output = fixture.emit("11", "ambos", "S", "es");
    assert_success(&output);
    let csv = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        csv,
        concat!(
            "scope,parity,month,currency,statement,format_table,format_code,format_name,historical_debit,historical_credit,adjustment_debit,adjustment_credit,adjusted_debit,adjusted_credit\n",
            "mes,partial,2024-02,MN,funcion,11,4000,Ventas netas,0.00,20.00,0.00,3.00,0.00,23.00\n",
            "mes,partial,2024-02,MN,funcion,11,6000,Gastos administrativos,5.00,0.00,0.00,0.00,5.00,0.00\n",
            "mes,partial,2024-02,MN,funcion,11,7000,Otros ingresos,0.00,0.00,0.00,0.00,0.00,0.00\n",
            "acumulado,partial,2024-02,MN,funcion,11,4000,Ventas netas,0.00,120.00,10.00,3.00,10.00,123.00\n",
            "acumulado,partial,2024-02,MN,funcion,11,6000,Gastos administrativos,5.00,0.00,0.00,0.00,5.00,0.00\n",
            "acumulado,partial,2024-02,MN,funcion,11,7000,Otros ingresos,0.00,0.00,0.00,0.00,0.00,0.00\n",
        )
    );

    let without_zeroes = fixture.emit("11", "mes", "N", "en");
    assert_success(&without_zeroes);
    let without_zeroes = String::from_utf8(without_zeroes.stdout).unwrap();
    assert!(without_zeroes.contains("mes,partial,2024-02,MN,funcion,11,4000"));
    assert!(without_zeroes.contains("mes,partial,2024-02,MN,funcion,11,6000"));
    assert!(!without_zeroes.contains("7000"));

    if Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        let data = fixture.dir.join("historical-adjusted.csv");
        fs::write(&data, csv).unwrap();
        let pdf = fixture.dir.join("historical-adjusted.pdf");
        let rendered = compile_report(&data, "11", "ambos", "S", "es", &pdf);
        assert_success(&rendered);
        assert!(pdf.exists());
    }

    fs::write(
        &fixture.adjustments,
        "month,currency,account,side,amount\n2024-02,MN,6010,D,1.00\n",
    )
    .unwrap();
    let invalid_adjustment = fixture.emit("11", "mes", "N", "es");
    assert!(!invalid_adjustment.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_adjustment.stderr)
            .contains("inflation_adjustment is not S")
    );
}
