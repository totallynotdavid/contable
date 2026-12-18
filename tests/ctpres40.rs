use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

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
        let dir = std::env::temp_dir().join(format!(
            "contable-ctpres40-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let budget = dir.join("budget.csv");
        fs::write(
            &budget,
            concat!(
                "period,currency,basis,cost_center,statement,account,amount\n",
                "2025-01,MN,cost-center,10,,400,120.00\n",
                "2025-02,MN,cost-center,10,,400,130.00\n",
                "2025-01,MN,cost-center,10,,600,90.00\n",
                "2025-02,MN,cost-center,10,,600,60.00\n",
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
            ),
        )
        .unwrap();
        let states = dir.join("states.csv");
        let hash_jan = voucher_hash(&journal, "000001");
        let hash_feb = voucher_hash(&journal, "000002");
        fs::write(
            &states,
            format!(
                "date,subjournal,voucher,status,finalized_hash\n2025-01-15,01,000001,F,{hash_jan}\n2025-02-15,01,000002,F,{hash_feb}\n2025-02-20,01,000003,P,\n"
            ),
        )
        .unwrap();
        let accounts = dir.join("accounts.csv");
        fs::write(
            &accounts,
            concat!(
                "code,name,type,requires_cost_center,legacy_PINGEGR,_deleted\n",
                "400,Sales,P,true,I,false\n",
                "600,Operating expense,G,true,G,false\n",
                "101,Cash,A,false,,false\n",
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
                "10",
                "10",
            ])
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

fn voucher_hash(path: &Path, voucher: &str) -> String {
    let mut reader = csv::Reader::from_path(path).unwrap();
    let headers = reader.headers().unwrap().clone();
    let number = headers
        .iter()
        .position(|header| header == "voucher")
        .unwrap();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers).unwrap();
    for row in reader.records() {
        let row = row.unwrap();
        if &row[number] == voucher {
            writer.write_record(&row).unwrap();
        }
    }
    let bytes = writer.into_inner().unwrap();
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
