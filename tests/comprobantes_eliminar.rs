use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-delete-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2025-01-02,01,000001,P,\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,100.00\n",
            "2025-01-02,01,000001,MN,201,H,100.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    Fixture {
        directory,
        periods,
        states,
        journal,
        accounts,
    }
}

fn delete(
    fixture: &Fixture,
    subjournal: &str,
    voucher: &str,
    journal_output: &Path,
    states_output: &Path,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "eliminar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(subjournal)
        .arg(voucher)
        .arg(journal_output)
        .arg(states_output)
        .output()
        .unwrap()
}

#[test]
fn deletes_pending_details_and_status_to_separate_new_files() {
    let fixture = fixture();
    let journal_output = fixture.directory.join("journal-deleted.csv");
    let states_output = fixture.directory.join("states-deleted.csv");
    let original_journal = fs::read(&fixture.journal).unwrap();
    let original_states = fs::read(&fixture.states).unwrap();

    let result = delete(&fixture, "01", "000001", &journal_output, &states_output);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(&journal_output).unwrap(),
        "date,subjournal,voucher,currency,account,side,amount\n"
    );
    assert_eq!(
        fs::read_to_string(&states_output).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n"
    );
    assert_eq!(fs::read(&fixture.journal).unwrap(), original_journal);
    assert_eq!(fs::read(&fixture.states).unwrap(), original_states);
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn deletes_finalized_voucher_after_checking_hash_and_balance() {
    let fixture = fixture();
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.accounts)
        .args(["01", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&fixture.states, finalized.stdout).unwrap();

    let changed_journal = fixture.directory.join("journal-changed.csv");
    let journal_text = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &changed_journal,
        journal_text.replace("101,D,100.00", "101,D,99.00"),
    )
    .unwrap();
    let changed_fixture = Fixture {
        journal: changed_journal,
        ..fixture.clone()
    };
    let rejected_journal_output = changed_fixture.directory.join("journal-rejected.csv");
    let rejected_states_output = changed_fixture.directory.join("states-rejected.csv");
    let rejected = delete(
        &changed_fixture,
        "01",
        "000001",
        &rejected_journal_output,
        &rejected_states_output,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("changed since finalization"));
    assert!(!rejected_journal_output.exists());
    assert!(!rejected_states_output.exists());

    let valid_fixture = fixture.clone();
    let journal_output = valid_fixture.directory.join("journal-deleted.csv");
    let states_output = valid_fixture.directory.join("states-deleted.csv");
    let deleted = delete(
        &valid_fixture,
        "01",
        "000001",
        &journal_output,
        &states_output,
    );
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
    assert_eq!(
        fs::read_to_string(&journal_output).unwrap(),
        "date,subjournal,voucher,currency,account,side,amount\n"
    );
    assert_eq!(
        fs::read_to_string(&states_output).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n"
    );
    fs::remove_dir_all(valid_fixture.directory).unwrap();
}

#[test]
fn deletes_pending_status_without_details_and_protects_input_output_collisions() {
    let fixture = fixture();
    fs::write(
        &fixture.states,
        "date,subjournal,voucher,status,finalized_hash\n2025-01-02,01,000001,P,\n2025-01-03,01,000002,P,\n",
    )
    .unwrap();
    let journal_output = fixture.directory.join("journal-deleted.csv");
    let states_output = fixture.directory.join("states-deleted.csv");
    let result = delete(&fixture, "01", "000002", &journal_output, &states_output);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(&states_output).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n2025-01-02,01,000001,P,\n"
    );

    let collision = delete(
        &fixture,
        "01",
        "000001",
        &fixture.journal,
        &fixture.directory.join("states-collision.csv"),
    );
    assert!(!collision.status.success());
    assert!(String::from_utf8_lossy(&collision.stderr).contains("output file already exists"));
    assert!(fixture.journal.exists());
    assert!(!fixture.directory.join("states-collision.csv").exists());
    fs::remove_dir_all(fixture.directory).unwrap();
}
