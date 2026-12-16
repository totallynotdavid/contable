use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    formats: PathBuf,
    selections: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctgraf01-{}-{}",
            std::process::id(),
            NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            rates: directory.join("rates.csv"),
            formats: directory.join("formats.csv"),
            selections: directory.join("graph-series.csv"),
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
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-01,00,000001,P,\n",
                "2024-01-15,01,000002,P,\n",
                "2024-01-20,01,000003,P,\n",
                "2024-02-10,01,000004,P,\n",
                "2024-02-15,01,000005,P,\n",
                "2024-02-16,01,000006,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type,balance_sheet_format,income_function_format,income_nature_format\n",
                "101,Cash,A,1101,,\n",
                "201,Capital,P,2101,,\n",
                "601,Expense,G,,1201,6101\n",
                "701,Revenue,G,,1301,7101\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2024-01-01,00,000001,MN,101,D,100.00\n",
                "2024-01-01,00,000001,MN,201,H,100.00\n",
                "2024-01-15,01,000002,MN,101,D,20.00\n",
                "2024-01-15,01,000002,MN,201,H,20.00\n",
                "2024-01-20,01,000003,MN,601,D,10.00\n",
                "2024-01-20,01,000003,MN,701,H,10.00\n",
                "2024-02-10,01,000004,MN,101,H,5.00\n",
                "2024-02-10,01,000004,MN,201,D,5.00\n",
                "2024-02-15,01,000005,MN,601,D,40.00\n",
                "2024-02-15,01,000005,MN,701,H,40.00\n",
                "2024-02-16,01,000006,US,601,D,15.00\n",
                "2024-02-16,01,000006,US,701,H,15.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.rates,
            concat!(
                "date,currency,buy,sell\n",
                "2024-01-01,US,3.70,3.80\n",
                "2024-02-01,US,3.70,3.80\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.formats,
            concat!(
                "table,code,name\n",
                "10,1101,Assets\n",
                "10,2101,Equity\n",
                "10,3101,Other assets\n",
                "10,4101,Other liabilities\n",
                "10,5101,Current assets\n",
                "10,6101,Current liabilities\n",
                "10,7101,Equity reserves\n",
                "11,1201,Expenses by function\n",
                "11,1301,Revenue by function\n",
                "13,6101,Expenses by nature\n",
                "13,7101,Revenue by nature\n",
            ),
        )
        .unwrap();
        self.write_selections("code,invert\n101,N\n");
    }

    fn write_selections(&self, data: &str) {
        fs::write(&self.selections, data).unwrap();
    }

    fn finalize_and_consolidate(&self) {
        for (subjournal, voucher) in [
            ("00", "000001"),
            ("01", "000002"),
            ("01", "000003"),
            ("01", "000004"),
            ("01", "000005"),
            ("01", "000006"),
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
        start: &str,
        end: &str,
        currency: &str,
        statement: &str,
        selection_mode: &str,
        period_mode: &str,
        chart_type: &str,
        scale: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctgraf01"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .arg(&self.selections)
            .args([
                start,
                end,
                currency,
                statement,
                selection_mode,
                period_mode,
                chart_type,
                "Selected financial values",
                "Period",
                "Amount",
                scale,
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

fn records(output: &Output) -> Vec<csv::StringRecord> {
    csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect()
}

fn column(output: &Output, name: &str) -> usize {
    csv::Reader::from_reader(output.stdout.as_slice())
        .headers()
        .unwrap()
        .iter()
        .position(|header| header == name)
        .unwrap()
}

fn point<'a>(
    rows: &'a [csv::StringRecord],
    record_type: usize,
    period: usize,
    series: usize,
    value: usize,
    period_value: &str,
    series_value: &str,
) -> &'a str {
    &rows
        .iter()
        .find(|row| {
            &row[record_type] == "point"
                && &row[period] == period_value
                && &row[series] == series_value
        })
        .unwrap()[value]
}

#[test]
fn plots_selected_balance_accounts_with_cumulative_monthly_values() {
    let fixture = Fixture::new();
    fixture.write_selections("code,invert\n101,N\n201,S\n");
    let output = fixture.emit(
        "2024-01", "2024-02", "MN", "balance", "account", "monthly", "bar", "none",
    );
    assert_success(&output);
    let rows = records(&output);
    let record_type = column(&output, "record_type");
    let period = column(&output, "period");
    let series = column(&output, "series_code");
    let value = column(&output, "value");
    let bar = column(&output, "bar");
    assert_eq!(&rows[0][record_type], "criteria");
    assert_eq!(&rows[0][column(&output, "parity")], "partial");
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-01", "101"),
        "120.00"
    );
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-02", "101"),
        "115.00"
    );
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-01", "201"),
        "120.00"
    );
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-02", "201"),
        "115.00"
    );
    assert!(rows.iter().any(|row| row[bar].contains('█')));
}

#[test]
fn plots_function_rubric_in_us_thousands_with_a_line_trend() {
    let fixture = Fixture::new();
    fixture.write_selections("code,invert\n1301,S\n");
    let output = fixture.emit(
        "2024-01",
        "2024-02",
        "US",
        "function",
        "rubric",
        "monthly",
        "line",
        "thousands",
    );
    assert_success(&output);
    let rows = records(&output);
    let record_type = column(&output, "record_type");
    let period = column(&output, "period");
    let series = column(&output, "series_code");
    let value = column(&output, "value");
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-01", "1301"),
        "0.00000"
    );
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024-02", "1301"),
        "0.01500"
    );
    let trend = column(&output, "trend");
    assert!(
        rows.iter()
            .any(|row| row.get(record_type) == Some("series") && row.get(trend) == Some("▁█"))
    );
}

#[test]
fn plots_nature_accounts_as_annual_profit_and_loss_movements() {
    let fixture = Fixture::new();
    fixture.write_selections("code,invert\n601,N\n701,S\n");
    let output = fixture.emit(
        "2024-01", "2024-02", "MN", "nature", "account", "annual", "line", "none",
    );
    assert_success(&output);
    let rows = records(&output);
    let record_type = column(&output, "record_type");
    let period = column(&output, "period");
    let series = column(&output, "series_code");
    let value = column(&output, "value");
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024", "601"),
        "50.00"
    );
    assert_eq!(
        point(&rows, record_type, period, series, value, "2024", "701"),
        "50.00"
    );
}

#[test]
fn balance_daily_mode_emits_each_calendar_day_in_the_month_range() {
    let fixture = Fixture::new();
    let output = fixture.emit(
        "2024-02", "2024-02", "MN", "balance", "account", "daily", "line", "none",
    );
    assert_success(&output);
    let rows = records(&output);
    let record_type = column(&output, "record_type");
    let period = column(&output, "period");
    let series = column(&output, "series_code");
    let value = column(&output, "value");
    let daily_points = rows
        .iter()
        .filter(|row| row.get(record_type) == Some("point") && row.get(series) == Some("101"))
        .count();
    assert_eq!(daily_points, 29);
    assert_eq!(
        point(
            &rows,
            record_type,
            period,
            series,
            value,
            "2024-02-10",
            "101"
        ),
        "115.00"
    );
}

#[test]
fn rejects_daily_profit_and_loss_and_invalid_series_flags() {
    let fixture = Fixture::new();
    let daily = fixture.emit(
        "2024-01", "2024-02", "MN", "function", "account", "daily", "line", "none",
    );
    assert!(!daily.status.success());
    assert!(
        String::from_utf8_lossy(&daily.stderr)
            .contains("daily periods are supported only for the balance statement")
    );

    fixture.write_selections("code,invert\n601,invalid\n");
    let invalid = fixture.emit(
        "2024-01", "2024-02", "MN", "function", "account", "monthly", "bar", "none",
    );
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invert must be S or N"));
}

#[test]
fn accepts_six_rubric_series_and_rejects_a_seventh() {
    let fixture = Fixture::new();
    fixture.write_selections(concat!(
        "code,invert\n",
        "1101,N\n",
        "2101,N\n",
        "3101,N\n",
        "4101,N\n",
        "5101,N\n",
        "6101,N\n",
    ));
    let accepted = fixture.emit(
        "2024-01", "2024-02", "MN", "balance", "rubric", "monthly", "bar", "none",
    );
    assert_success(&accepted);
    let rows = records(&accepted);
    let record_type = column(&accepted, "record_type");
    assert_eq!(
        rows.iter()
            .filter(|row| row.get(record_type) == Some("series"))
            .count(),
        6
    );

    fixture.write_selections(concat!(
        "code,invert\n",
        "1101,N\n",
        "2101,N\n",
        "3101,N\n",
        "4101,N\n",
        "5101,N\n",
        "6101,N\n",
        "7101,N\n",
    ));
    let rejected = fixture.emit(
        "2024-01", "2024-02", "MN", "balance", "rubric", "monthly", "bar", "none",
    );
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("select between one and six accounts or rubrics")
    );
}

#[test]
fn renders_the_workpaper_as_pdf_when_typst_is_installed() {
    if !Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        return;
    }
    let fixture = Fixture::new();
    let csv_path = fixture.directory.join("ctgraf01.csv");
    let pdf_path = fixture.directory.join("ctgraf01.pdf");
    fixture.write_selections("code,invert\n101,N\n201,N\n");
    for chart_type in [
        "bar",
        "pie",
        "line-2d",
        "line-3d",
        "area-3d",
        "step-3d",
        "combination-3d",
    ] {
        let output = fixture.emit(
            "2024-01", "2024-02", "MN", "balance", "account", "monthly", chart_type, "none",
        );
        assert_success(&output);
        fs::write(&csv_path, output.stdout).unwrap();
        let rendered = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", csv_path.display()))
            .arg(format!(
                "{}/reports/ctgraf01.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(&pdf_path)
            .output()
            .unwrap();
        assert_success(&rendered);
        assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));
    }
}
