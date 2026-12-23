use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let fixture = Self {
            periods: directory.join("source-periods.csv"),
            states: directory.join("source-states.csv"),
            journal: directory.join("source-journal.csv"),
            accounts: directory.join("accounts.csv"),
            subjournals: directory.join("subjournals.csv"),
            directory,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2025-05-20,01,000001,P,\n",
                "2025-05-21,01,000002,P,\n",
                "2025-06-03,01,000003,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2025-05-20,01,000001,MN,101,D,10.00\n",
                "2025-05-20,01,000001,MN,201,H,10.00\n",
                "2025-05-21,01,000002,MN,101,D,11.00\n",
                "2025-05-21,01,000002,MN,201,H,11.00\n",
                "2025-06-03,01,000003,MN,101,D,12.00\n",
                "2025-06-03,01,000003,MN,201,H,12.00\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.accounts,
            "code,name,type\n101,Cash,A\n201,Payable,P\n",
        )
        .unwrap();
        fs::write(&fixture.subjournals, "code,name\n01,General\n").unwrap();
        fixture
    }

    fn finalize_first_voucher(&self) {
        let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .args(["01", "000001"])
            .output()
            .unwrap();
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&self.states, finalized.stdout).unwrap();
    }

    fn add_reused_voucher_number_across_years(&self) {
        let mut states = fs::OpenOptions::new()
            .append(true)
            .open(&self.states)
            .unwrap();
        states
            .write_all(b"2024-05-22,01,050001,P,\n2025-05-22,01,050001,P,\n")
            .unwrap();

        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&self.journal)
            .unwrap();
        journal
            .write_all(
                concat!(
                    "2024-05-22,01,050001,MN,101,D,19.00\n",
                    "2024-05-22,01,050001,MN,201,H,19.00\n",
                    "2025-05-22,01,050001,MN,101,D,20.00\n",
                    "2025-05-22,01,050001,MN,201,H,20.00\n",
                )
                .as_bytes(),
            )
            .unwrap();
    }

    fn source_bytes(&self) -> (Vec<u8>, Vec<u8>) {
        (
            fs::read(&self.states).unwrap(),
            fs::read(&self.journal).unwrap(),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctmovi37-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTMOVI37 test directory");
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn records(path: &Path) -> Vec<csv::StringRecord> {
    csv::Reader::from_path(path)
        .unwrap()
        .records()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn keys(rows: &[csv::StringRecord]) -> Vec<String> {
    rows.iter()
        .map(|row| format!("{}/{}", &row[1], &row[2]))
        .collect()
}

#[test]
fn ctmovi37_transfers_months_and_inclusive_voucher_ranges_through_its_cli() {
    let fixture = Fixture::new();
    fixture.finalize_first_voucher();
    fixture.add_reused_voucher_number_across_years();
    let source_bytes = fixture.source_bytes();

    let month_journal = fixture.directory.join("month-journal.csv");
    let month_states = fixture.directory.join("month-states.csv");
    let month = run([
        "ctmovi37",
        "transferir-csv",
        "mes",
        fixture.states.to_str().unwrap(),
        fixture.journal.to_str().unwrap(),
        "2025-05",
        month_journal.to_str().unwrap(),
        month_states.to_str().unwrap(),
    ]);
    assert!(
        month.status.success(),
        "{}",
        String::from_utf8_lossy(&month.stderr)
    );
    assert_eq!(
        keys(&records(&month_journal)),
        [
            "01/000001",
            "01/000001",
            "01/000002",
            "01/000002",
            "01/050001",
            "01/050001"
        ]
    );
    assert_eq!(
        keys(&records(&month_states)),
        ["01/000001", "01/000002", "01/050001"]
    );
    assert!(
        !fs::read_to_string(&month_journal)
            .unwrap()
            .contains("2024-05-22")
    );
    assert!(fs::read_to_string(&month_states).unwrap().contains(",F,"));

    let range_journal = fixture.directory.join("range-journal.csv");
    let range_states = fixture.directory.join("range-states.csv");
    let range = run([
        "ctmovi37",
        "transferir-csv",
        "subdiario",
        fixture.states.to_str().unwrap(),
        fixture.journal.to_str().unwrap(),
        "2025",
        "01",
        "000002",
        "000003",
        range_journal.to_str().unwrap(),
        range_states.to_str().unwrap(),
    ]);
    assert!(
        range.status.success(),
        "{}",
        String::from_utf8_lossy(&range.stderr)
    );
    assert_eq!(
        keys(&records(&range_journal)),
        ["01/000002", "01/000002", "01/000003", "01/000003"]
    );
    assert_eq!(keys(&records(&range_states)), ["01/000002", "01/000003"]);
    assert_eq!(fixture.source_bytes(), source_bytes);

    let changed_journal = fixture.directory.join("changed-journal.csv");
    fs::write(
        &changed_journal,
        fs::read_to_string(&fixture.journal).unwrap().replacen(
            "000001,MN,101,D,10.00",
            "000001,MN,101,D,11.00",
            1,
        ),
    )
    .unwrap();
    let rejected_journal = fixture.directory.join("rejected-journal.csv");
    let rejected_states = fixture.directory.join("rejected-states.csv");
    let rejected = run([
        "ctmovi37",
        "transferir-csv",
        "mes",
        fixture.states.to_str().unwrap(),
        changed_journal.to_str().unwrap(),
        "2025-05",
        rejected_journal.to_str().unwrap(),
        rejected_states.to_str().unwrap(),
    ]);
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("changed since finalization"));
    assert!(!rejected_journal.exists());
    assert!(!rejected_states.exists());
}

#[test]
fn ctmovi37_transferir_a_loads_vouchers_and_rejects_an_invalid_destination() {
    let fixture = Fixture::new();
    fixture.finalize_first_voucher();
    fixture.add_reused_voucher_number_across_years();
    let source_bytes = fixture.source_bytes();
    let target_periods = fixture.directory.join("target-periods.csv");
    let target_states = fixture.directory.join("target-states.csv");
    let target_journal = fixture.directory.join("target-journal.csv");
    fs::write(&target_periods, "month,status\n").unwrap();
    fs::write(
        &target_states,
        "date,subjournal,voucher,status,finalized_hash\n",
    )
    .unwrap();
    fs::write(
        &target_journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();

    let output_journal = fixture.directory.join("loaded-journal.csv");
    let output_states = fixture.directory.join("loaded-states.csv");
    let loaded = run([
        "ctmovi37",
        "transferir-a",
        "mes",
        fixture.states.to_str().unwrap(),
        fixture.journal.to_str().unwrap(),
        "2025-05",
        target_periods.to_str().unwrap(),
        target_states.to_str().unwrap(),
        target_journal.to_str().unwrap(),
        fixture.accounts.to_str().unwrap(),
        fixture.subjournals.to_str().unwrap(),
        output_journal.to_str().unwrap(),
        output_states.to_str().unwrap(),
        "-",
        "-",
        "-",
        "-",
    ]);
    assert!(
        loaded.status.success(),
        "{}",
        String::from_utf8_lossy(&loaded.stderr)
    );
    assert_eq!(
        keys(&records(&output_journal)),
        [
            "01/000001",
            "01/000001",
            "01/000002",
            "01/000002",
            "01/050001",
            "01/050001"
        ]
    );
    assert_eq!(
        keys(&records(&output_states)),
        ["01/000001", "01/000002", "01/050001"]
    );
    assert!(String::from_utf8_lossy(&loaded.stdout).contains("000001,2025-05-20,F,2"));
    assert_eq!(fixture.source_bytes(), source_bytes);

    let invalid_accounts = fixture.directory.join("invalid-accounts.csv");
    fs::write(&invalid_accounts, "code,name,type\n101,Cash,A\n").unwrap();
    let rejected_journal = fixture.directory.join("invalid-destination-journal.csv");
    let rejected_states = fixture.directory.join("invalid-destination-states.csv");
    let rejected = run([
        "ctmovi37",
        "transferir-a",
        "mes",
        fixture.states.to_str().unwrap(),
        fixture.journal.to_str().unwrap(),
        "2025-05",
        target_periods.to_str().unwrap(),
        target_states.to_str().unwrap(),
        target_journal.to_str().unwrap(),
        invalid_accounts.to_str().unwrap(),
        fixture.subjournals.to_str().unwrap(),
        rejected_journal.to_str().unwrap(),
        rejected_states.to_str().unwrap(),
        "-",
        "-",
        "-",
        "-",
    ]);
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(!rejected_journal.exists());
    assert!(!rejected_states.exists());
    assert_eq!(fixture.source_bytes(), source_bytes);
}
