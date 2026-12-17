use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-totals-{}-{}",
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
        concat!(
            "_deleted,date,subjournal,voucher,status,finalized_hash\n",
            "false,2025-01-02,01,000001,P,\n",
            "false,2025-02-02,01,000002,P,\n",
            "false,2025-01-03,02,000001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "_deleted,date,subjournal,voucher,currency,account,side,amount\n",
            "false,2025-01-02,01,000001,MN,101,D,10.00\n",
            "false,2025-01-02,01,000001,MN,201,H,10.00\n",
            "false,2025-02-02,01,000002,MN,101,D,20.00\n",
            "false,2025-02-02,01,000002,MN,201,H,20.00\n",
            "true,2025-02-02,01,000002,MN,301,D,99.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "000002"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();

    Fixture {
        directory,
        states,
        journal,
    }
}

fn totals(fixture: &Fixture) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "totales"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .output()
        .unwrap()
}

#[test]
fn counts_pending_and_finalized_vouchers_and_lines_by_subjournal() {
    let fixture = fixture();
    let result = totals(&fixture);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "subjournal,voucher_count,line_count\n",
            "01,2,4\n",
            "02,1,0\n",
        )
    );

    let orphan_journal = fixture.directory.join("journal-orphan.csv");
    let journal = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &orphan_journal,
        format!("{journal}false,2025-01-04,03,000001,MN,101,D,5.00\n"),
    )
    .unwrap();
    let orphan = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "totales"])
        .arg(&fixture.states)
        .arg(orphan_journal)
        .output()
        .unwrap();
    assert!(!orphan.status.success());
    assert!(
        String::from_utf8_lossy(&orphan.stderr).contains("missing status for voucher 03/000001")
    );

    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn excludes_deleted_status_and_journal_rows_from_totals() {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-totals-deleted-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    fs::write(
        &states,
        concat!(
            "_deleted,date,subjournal,voucher,status,finalized_hash\n",
            "false,2025-01-02,01,000001,P,\n",
            "true,2025-01-03,01,000002,P,\n",
            "false,2025-01-04,02,000001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "_deleted,date,subjournal,voucher,currency,account,side,amount\n",
            "false,2025-01-02,01,000001,MN,101,D,10.00\n",
            "true,2025-01-02,01,000001,MN,201,H,10.00\n",
            "true,2025-01-03,01,000002,MN,101,D,3.00\n",
            "true,2025-01-05,03,000001,MN,101,D,4.00\n",
        ),
    )
    .unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "totales"])
        .arg(&states)
        .arg(&journal)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "subjournal,voucher_count,line_count\n",
            "01,1,1\n",
            "02,1,0\n",
        )
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn verifies_finalized_hash_and_supports_empty_inputs() {
    let fixture = fixture();
    let mut journal = fs::read_to_string(&fixture.journal).unwrap();
    journal = journal.replace("201,H,20.00", "201,H,19.00");
    fs::write(&fixture.journal, journal).unwrap();
    let changed = totals(&fixture);
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("changed since finalization"));

    let empty_states = fixture.directory.join("empty-states.csv");
    let empty_journal = fixture.directory.join("empty-journal.csv");
    fs::write(
        &empty_states,
        "date,subjournal,voucher,status,finalized_hash\n",
    )
    .unwrap();
    fs::write(
        &empty_journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    let empty = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "totales"])
        .arg(empty_states)
        .arg(empty_journal)
        .output()
        .unwrap();
    assert!(empty.status.success());
    assert_eq!(
        String::from_utf8(empty.stdout).unwrap(),
        "subjournal,voucher_count,line_count\n"
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}
