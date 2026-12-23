use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
    centers: PathBuf,
    tables: PathBuf,
}

fn temp_dir() -> PathBuf {
    for _ in 0..128 {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("contable-ctanac02-{}-{id}", std::process::id()));
        match fs::create_dir(&directory) {
            Ok(()) => return directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("cannot create CTANAC02 fixture: {error}"),
        }
    }
    panic!("could not create a unique CTANAC02 fixture directory")
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let periods = directory.join("periods.csv");
        let states = directory.join("states.csv");
        let journal = directory.join("journal.csv");
        let accounts = directory.join("accounts.csv");
        let annexes = directory.join("annexes.csv");
        let centers = directory.join("centers.csv");
        let tables = directory.join("tables.csv");
        let document_types = directory.join("document-types.csv");
        fs::write(&periods, "month,status\n").unwrap();
        fs::write(
            &states,
            "date,subjournal,voucher,status,finalized_hash,description\n2025-01-15,01,000001,P,,Current invoice\n",
        )
        .unwrap();
        fs::write(
            &journal,
            concat!(
                "date,subjournal,voucher,sequence,currency,account,side,amount,annex,document_type,document_number,document_date,cost_center,memo\n",
                "2025-01-15,01,000001,001,MN,120101,D,10.00,A1,FA,INV-1,2025-01-15,010,Current invoice\n",
                "2025-01-15,01,000001,002,MN,401,H,10.00,,,,,,Current invoice\n",
            ),
        )
        .unwrap();
        fs::write(
            &accounts,
            concat!(
                "code,name,type,annex_type,requires_cost_center\n",
                "120101,Receivables,A,C,true\n",
                "401,Revenue,P,,false\n",
            ),
        )
        .unwrap();
        fs::write(
            &annexes,
            "type,code,name,reference,ruc,currency,status\nC,A1,Customer,,20100000001,MN,V\n",
        )
        .unwrap();
        fs::write(&centers, "code,name\n010,Sales\n").unwrap();
        fs::write(&tables, "table,code,name\n04,01,Cost title\n").unwrap();
        fs::write(&document_types, "table,code,name,side\n06,FA,Invoice,\n").unwrap();

        let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .args(["01", "000001"])
            .arg(&centers)
            .arg(&annexes)
            .arg(&document_types)
            .output()
            .unwrap();
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&states, finalized.stdout).unwrap();

        Self {
            directory,
            states,
            journal,
            accounts,
            annexes,
            centers,
            tables,
        }
    }

    fn append_prior_year_reused_voucher(&self) -> (String, String) {
        let journal_before = fs::read_to_string(&self.journal).unwrap();
        let prior_year_rows = concat!(
            "2024-01-15,01,000001,001,MN,120101,D,7.00,A1,FA,INV-0,2024-01-15,010,Old invoice\n",
            "2024-01-15,01,000001,002,MN,401,H,7.00,,,,,,Old invoice\n",
        );
        fs::write(&self.journal, format!("{journal_before}{prior_year_rows}")).unwrap();
        let states_before = fs::read_to_string(&self.states).unwrap();
        let prior_year_state = "2024-01-15,01,000001,P,,Old invoice\n";
        fs::write(&self.states, format!("{states_before}{prior_year_state}")).unwrap();
        (
            format!("{journal_before}{prior_year_rows}"),
            format!("{states_before}{prior_year_state}"),
        )
    }

    fn report(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctanac02"])
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.annexes)
            .arg(&self.centers)
            .arg(&self.tables)
            .args([
                "C",
                "A1",
                "01",
                "010",
                "010",
                "120101",
                "120101",
                "2025-01-01",
                "2025-01-31",
                "principal",
            ])
            .current_dir(&self.directory)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn column(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

#[test]
fn date_range_keeps_reused_voucher_numbers_from_other_years_separate() {
    let fixture = Fixture::new();
    let (journal_before, states_before) = fixture.append_prior_year_reused_voucher();

    let output = fixture.report();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let record_type = column(&headers, "record_type");
    let voucher_date = column(&headers, "voucher_date");
    let voucher = column(&headers, "voucher");
    let amount = column(&headers, "mn_amount");
    let details: Vec<_> = rows
        .iter()
        .filter(|row| &row[record_type] == "detail")
        .collect();
    assert_eq!(details.len(), 1);
    assert_eq!(&details[0][voucher_date], "2025-01-15");
    assert_eq!(&details[0][voucher], "000001");
    assert_eq!(&details[0][amount], "10.00");
    assert_eq!(
        fs::read_to_string(&fixture.journal).unwrap(),
        journal_before
    );
    assert_eq!(fs::read_to_string(&fixture.states).unwrap(), states_before);
}

#[test]
fn date_range_rejects_two_dates_for_one_voucher_within_an_accounting_year() {
    let fixture = Fixture::new();
    let journal_before = fs::read_to_string(&fixture.journal).unwrap();
    let states_before = fs::read_to_string(&fixture.states).unwrap();
    let journal_addition = concat!(
        "2025-01-20,01,000001,001,MN,120101,D,7.00,A1,FA,INV-7,2025-01-20,010,Duplicate number\n",
        "2025-01-20,01,000001,002,MN,401,H,7.00,,,,,,Duplicate number\n",
    );
    let state_addition = "2025-01-20,01,000001,P,,Duplicate number\n";
    fs::write(
        &fixture.journal,
        format!("{journal_before}{journal_addition}"),
    )
    .unwrap();
    fs::write(&fixture.states, format!("{states_before}{state_addition}")).unwrap();

    let output = fixture.report();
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
        format!("{states_before}{state_addition}")
    );
}
