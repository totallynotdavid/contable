use std::{
    fs,
    path::Path,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture_dir() -> std::path::PathBuf {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory =
        std::env::temp_dir().join(format!("contable-ctmovi33-{}-{id}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    directory
}

fn write(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap();
}

#[test]
fn transfers_by_month_and_inclusive_subjournal_range_through_legacy_cli() {
    let directory = fixture_dir();
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let journal_output = directory.join("journal-transfer.csv");
    let states_output = directory.join("states-transfer.csv");

    write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-05-20,01,050001,P,\n",
            "2024-05-21,01,050002,P,\n",
            "2024-06-03,01,060001,P,\n",
        ),
    );
    write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-05-20,01,050001,MN,101,D,10.00\n",
            "2024-05-20,01,050001,MN,201,H,10.00\n",
            "2024-05-21,01,050002,MN,101,D,11.00\n",
            "2024-05-21,01,050002,MN,201,H,11.00\n",
            "2024-06-03,01,060001,MN,101,D,12.00\n",
            "2024-06-03,01,060001,MN,201,H,12.00\n",
        ),
    );

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi33", "transferir", "mes"])
        .arg(&states)
        .arg(&journal)
        .args(["2024-05"])
        .arg(&journal_output)
        .arg(&states_output)
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let transferred_journal = fs::read_to_string(&journal_output).unwrap();
    assert!(transferred_journal.contains("050001"));
    assert!(transferred_journal.contains("050002"));
    assert!(!transferred_journal.contains("060001"));
    let transferred_states = fs::read_to_string(&states_output).unwrap();
    assert!(transferred_states.contains("050001"));
    assert!(transferred_states.contains("050002"));
    assert!(!transferred_states.contains("060001"));

    let range_journal = directory.join("range-journal.csv");
    let range_states = directory.join("range-states.csv");
    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi33", "transferir", "subdiario"])
        .arg(&states)
        .arg(&journal)
        .args(["2024", "01", "050001", "050002"])
        .arg(&range_journal)
        .arg(&range_states)
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let transferred_range = fs::read_to_string(&range_journal).unwrap();
    assert!(transferred_range.contains("050001"));
    assert!(transferred_range.contains("050002"));
    assert!(!transferred_range.contains("060001"));

    fs::remove_dir_all(directory).unwrap();
}
