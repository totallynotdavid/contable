use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: PathBuf,
    budget: PathBuf,
    journal: PathBuf,
    states: PathBuf,
    accounts: PathBuf,
    centers: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "contable-ctpres40-{}-{}-{fixture_id}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture directory: {error}"),
            }
        };
        let budget = dir.join("budget.csv");
        fs::write(
            &budget,
            concat!(
                "period,currency,basis,cost_center,statement,account,amount\n",
                "2025-01,MN,cost-center,10,,400,120.00\n",
                "2025-02,MN,cost-center,10,,400,130.00\n",
                "2025-01,MN,cost-center,10,,600,90.00\n",
                "2025-02,MN,cost-center,10,,600,60.00\n",
                "2025-01,MN,cost-center,20,,400,55.00\n",
            ),
        )
        .unwrap();
        let journal = dir.join("journal.csv");
        fs::write(
            &journal,
            concat!(
                "date,subjournal,voucher,account,side,currency,amount,cost_center,_deleted\n",
                "2025-01-15,01,000001,600,D,MN,80.00,10,false\n",
                "2025-01-15,01,000001,400,H,MN,100.00,10,false\n",
                "2025-01-15,01,000001,101,D,MN,20.00,,false\n",
                "2025-02-15,01,000002,600,D,MN,40.00,10,false\n",
                "2025-02-15,01,000002,400,H,MN,50.00,10,false\n",
                "2025-02-15,01,000002,101,D,MN,10.00,,false\n",
                "2025-02-20,01,000003,400,H,MN,900.00,10,false\n",
                "2025-02-20,01,000003,101,D,MN,900.00,,false\n",
                "2025-01-20,01,000004,400,H,MN,55.00,20,false\n",
                "2025-01-20,01,000004,101,D,MN,55.00,,false\n",
            ),
        )
        .unwrap();
        let states = dir.join("states.csv");
        let hash_jan = voucher_hash(&journal, "2025-01-15", "01", "000001");
        let hash_feb = voucher_hash(&journal, "2025-02-15", "01", "000002");
        let hash_selected_center = voucher_hash(&journal, "2025-01-20", "01", "000004");
        fs::write(
            &states,
            format!(
                "date,subjournal,voucher,status,finalized_hash\n2025-01-15,01,000001,F,{hash_jan}\n2025-02-15,01,000002,F,{hash_feb}\n2025-02-20,01,000003,P,\n2025-01-20,01,000004,F,{hash_selected_center}\n"
            ),
        )
        .unwrap();
        let accounts = dir.join("accounts.csv");
        fs::write(
            &accounts,
            concat!(
                "code,name,type,requires_cost_center,legacy_PINGEGR,cost_format,alternate_costs_format,_deleted\n",
                "400,Sales,P,true,I,C1,A1,false\n",
                "600,Operating expense,G,true,G,C2,A2,false\n",
                "101,Cash,A,false,,,,false\n",
            ),
        )
        .unwrap();
        let centers = dir.join("centers.csv");
        fs::write(&centers, "code,name\n10,Main center\n20,Other center\n").unwrap();
        Self {
            dir,
            budget,
            journal,
            states,
            accounts,
            centers,
        }
    }

    fn run(&self) -> Output {
        self.run_with(&[])
    }

    fn run_with(&self, options: &[&str]) -> Output {
        let center_range = if options.contains(&"--selected-centers") {
            ["-", "-"]
        } else {
            ["10", "10"]
        };
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args([
                "ctpres40",
                self.budget.to_str().unwrap(),
                self.journal.to_str().unwrap(),
                self.states.to_str().unwrap(),
                self.accounts.to_str().unwrap(),
                self.centers.to_str().unwrap(),
                "-",
                "MN",
                "2025-02",
                "-",
                center_range[0],
                center_range[1],
            ])
            .args(options)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn voucher_hash(path: &Path, date: &str, subjournal: &str, voucher: &str) -> String {
    let mut reader = csv::Reader::from_path(path).unwrap();
    let headers = reader.headers().unwrap().clone();
    let date_column = headers.iter().position(|header| header == "date").unwrap();
    let subjournal_column = headers
        .iter()
        .position(|header| header == "subjournal")
        .unwrap();
    let number = headers
        .iter()
        .position(|header| header == "voucher")
        .unwrap();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers).unwrap();
    for row in reader.records() {
        let row = row.unwrap();
        if &row[date_column] == date
            && &row[subjournal_column] == subjournal
            && &row[number] == voucher
        {
            writer.write_record(&row).unwrap();
        }
    }
    let bytes = writer.into_inner().unwrap();
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn reused_voucher_number_in_another_year_does_not_change_selected_execution() {
    let fixture = Fixture::new();
    let prior_year_rows = concat!(
        "2024-01-15,01,000001,600,D,MN,15.00,10,false\n",
        "2024-01-15,01,000001,400,H,MN,20.00,10,false\n",
        "2024-01-15,01,000001,101,D,MN,5.00,,false\n",
    );
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &fixture.journal,
        format!("{journal_before}{prior_year_rows}"),
    )
    .unwrap();
    let prior_year_hash = voucher_hash(&fixture.journal, "2024-01-15", "01", "000001");
    let states_before = fs::read_to_string(&fixture.states).unwrap();
    let expected_states = format!("{states_before}2024-01-15,01,000001,F,{prior_year_hash}\n");
    fs::write(&fixture.states, &expected_states).unwrap();

    let output = fixture.run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let income_ytd = rows
        .iter()
        .find(|row| &row[column("record_type")] == "detail_ytd" && &row[column("account")] == "400")
        .unwrap();
    assert_eq!(&income_ytd[column("ytd_execution")], "150.00");
    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        format!("{journal_before}{prior_year_rows}")
    );
    assert_eq!(
        fs::read_to_string(&fixture.states).unwrap(),
        expected_states
    );
}

#[test]
fn rejects_one_voucher_number_with_two_dates_in_a_selected_year() {
    let fixture = Fixture::new();
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    let states_before = fs::read_to_string(&fixture.states).unwrap();
    let journal_addition = concat!(
        "2025-01-20,01,000001,600,D,MN,10.00,10,false\n",
        "2025-01-20,01,000001,400,H,MN,10.00,10,false\n",
    );
    let states_addition = "2025-01-20,01,000001,P,\n";
    fs::write(
        &fixture.journal,
        format!("{journal_before}{journal_addition}"),
    )
    .unwrap();
    fs::write(&fixture.states, format!("{states_before}{states_addition}")).unwrap();

    let output = fixture.run();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("voucher 01/000001 has different dates within accounting year 2025")
    );
    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        format!("{journal_before}{journal_addition}")
    );
    assert_eq!(
        fs::read_to_string(&fixture.states).unwrap(),
        format!("{states_before}{states_addition}")
    );
}

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctpres40.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn reports_finalized_monthly_execution_and_budget_then_renders_typst() {
    let fixture = Fixture::new();
    let output = fixture.run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let csv_text = String::from_utf8(output.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(csv_text.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(&rows[0][column("record_type")], "criteria");
    assert_eq!(&rows[0][column("parity")], "partial");
    let jan_income = rows
        .iter()
        .find(|row| {
            &row[column("record_type")] == "detail_month"
                && &row[column("period")] == "2025-01"
                && &row[column("account")] == "400"
        })
        .unwrap();
    assert_eq!(&jan_income[column("execution")], "100.00");
    assert_eq!(&jan_income[column("budget")], "120.00");
    assert_eq!(&jan_income[column("variance_percent")], "16.67");
    let feb_expense = rows
        .iter()
        .find(|row| {
            &row[column("record_type")] == "detail_month"
                && &row[column("period")] == "2025-02"
                && &row[column("account")] == "600"
        })
        .unwrap();
    assert_eq!(&feb_expense[column("execution")], "40.00");
    let income_ytd = rows
        .iter()
        .find(|row| &row[column("record_type")] == "detail_ytd" && &row[column("account")] == "400")
        .unwrap();
    assert_eq!(&income_ytd[column("ytd_execution")], "150.00");
    assert_eq!(&income_ytd[column("ytd_budget")], "250.00");
    assert_eq!(&income_ytd[column("ytd_variance")], "-100.00");
    assert_eq!(&income_ytd[column("ytd_percent_variance")], "-40.00");

    let csv_path = fixture.dir.join("ctpres40.csv");
    fs::write(&csv_path, csv_text).unwrap();
    let pdf_path = fixture.dir.join("ctpres40.pdf");
    let rendered = compile_report(&csv_path, &pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
}

#[test]
fn refuses_to_guess_the_legacy_income_expense_classification() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.accounts,
        "code,name,type,requires_cost_center\n400,Sales,P,true\n",
    )
    .unwrap();
    let output = fixture.run();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("legacy_PINGEGR"));
}

#[test]
fn rejects_finalized_journal_rows_changed_after_their_hash_was_saved() {
    let fixture = Fixture::new();
    let journal = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(&fixture.journal, journal.replacen("100.00", "101.00", 1)).unwrap();
    let output = fixture.run();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("voucher changed since finalization"));
}

#[test]
fn selected_center_checklist_filters_budget_and_records_the_selection() {
    let fixture = Fixture::new();
    let selected = fixture.dir.join("selected-centers.csv");
    fs::write(&selected, "code,name\n20,Other center\n").unwrap();
    let output = fixture.run_with(&["--selected-centers", selected.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(&rows[0][column("center_selection")], "selected");
    assert_eq!(&rows[0][column("selected_centers")], "20");
    let sales = rows
        .iter()
        .find(|row| {
            &row[column("record_type")] == "detail_month"
                && &row[column("period")] == "2025-01"
                && &row[column("account")] == "400"
        })
        .unwrap();
    assert_eq!(&sales[column("budget")], "55.00");
    assert_eq!(&sales[column("execution")], "55.00");
}

#[test]
fn include_unclassified_uses_the_recovered_account_prefix_rule() {
    let fixture = Fixture::new();
    fs::write(
        &fixture.accounts,
        concat!(
            "code,name,type,requires_cost_center,cost_format,alternate_costs_format,_deleted\n",
            "400,Sales,P,true,C1,A1,false\n",
            "600,Operating expense,G,true,C2,A2,false\n",
            "700,Other income,P,true,C3,A3,false\n",
            "101,Cash,A,false,,,false\n",
        ),
    )
    .unwrap();
    let budget = fs::read_to_string(&fixture.budget).unwrap();
    fs::write(
        &fixture.budget,
        format!("{budget}2025-01,MN,cost-center,10,,700,44.00\n"),
    )
    .unwrap();
    let output = fixture.run_with(&["--include-unclassified"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(&rows[0][column("account_mode")], "all-cost-center-accounts");
    assert!(rows.iter().any(|row| {
        &row[column("record_type")] == "detail_month"
            && &row[column("period")] == "2025-01"
            && &row[column("account")] == "700"
    }));
}

#[test]
fn rubric_table_modes_emit_grouped_monthly_and_ytd_totals() {
    let fixture = Fixture::new();
    let general_tables = fixture.dir.join("general-tables.csv");
    fs::write(
        &general_tables,
        "table,code,name\n12,C1,Cost rubric one\n12,C2,Cost rubric two\n72,A1,Alternate rubric one\n72,A2,Alternate rubric two\n",
    )
    .unwrap();
    for (table, code, name) in [
        ("12", "C1", "COST RUBRIC ONE"),
        ("72", "A1", "ALTERNATE RUBRIC ONE"),
    ] {
        let output = fixture.run_with(&["--rubric-table", table, general_tables.to_str().unwrap()]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
        let headers = reader.headers().unwrap().clone();
        let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
        let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
        assert_eq!(&rows[0][column("rubric_table")], table);
        let monthly_rubric = rows
            .iter()
            .find(|row| {
                &row[column("record_type")] == "rubric_total_month"
                    && &row[column("rubric_code")] == code
                    && &row[column("rubric_name")] == name
                    && &row[column("period")] == "2025-01"
            })
            .unwrap();
        assert_eq!(&monthly_rubric[column("execution")], "100.00");
        assert_eq!(&monthly_rubric[column("budget")], "120.00");
        let ytd_rubric = rows
            .iter()
            .find(|row| {
                &row[column("record_type")] == "rubric_total_ytd"
                    && &row[column("rubric_code")] == code
                    && &row[column("rubric_name")] == name
            })
            .unwrap();
        assert_eq!(&ytd_rubric[column("ytd_execution")], "150.00");
        assert_eq!(&ytd_rubric[column("ytd_budget")], "250.00");
        if table == "12" {
            let csv_path = fixture.dir.join("ctpres40-rubrics.csv");
            fs::write(&csv_path, &output.stdout).unwrap();
            let pdf_path = fixture.dir.join("ctpres40-rubrics.pdf");
            let rendered = compile_report(&csv_path, &pdf_path);
            assert!(
                rendered.status.success(),
                "{}",
                String::from_utf8_lossy(&rendered.stderr)
            );
        }
    }
}
