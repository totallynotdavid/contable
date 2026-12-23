use std::{
    fs,
    path::Path,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("contable-ctmovi33-{}-{id}", std::process::id()));
        match fs::create_dir(&directory) {
            Ok(()) => return directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", directory.display()),
        }
    }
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
            "2025-05-20,01,050001,P,\n",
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
            "2025-05-20,01,050001,MN,101,D,20.00\n",
            "2025-05-20,01,050001,MN,201,H,20.00\n",
        ),
    );
    let states_before = fs::read(&states).unwrap();
    let journal_before = fs::read(&journal).unwrap();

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
    let transferred_journal = csv::Reader::from_path(&journal_output)
        .unwrap()
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(transferred_journal.len(), 4);
    assert!(
        transferred_journal
            .iter()
            .all(|row| row[0].starts_with("2024-05"))
    );
    assert_eq!(
        transferred_journal
            .iter()
            .map(|row| row.get(2).unwrap())
            .collect::<Vec<_>>(),
        ["050001", "050001", "050002", "050002"]
    );
    let transferred_states = csv::Reader::from_path(&states_output)
        .unwrap()
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(transferred_states.len(), 2);
    assert!(
        transferred_states
            .iter()
            .all(|row| row[0].starts_with("2024-05"))
    );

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
    let transferred_range = csv::Reader::from_path(&range_journal)
        .unwrap()
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(transferred_range.len(), 4);
    assert!(
        transferred_range
            .iter()
            .all(|row| row[0].starts_with("2024-05"))
    );
    assert_eq!(
        transferred_range
            .iter()
            .map(|row| row.get(2).unwrap())
            .collect::<Vec<_>>(),
        ["050001", "050001", "050002", "050002"]
    );
    assert_eq!(fs::read(&states).unwrap(), states_before);
    assert_eq!(fs::read(&journal).unwrap(), journal_before);

    fs::remove_dir_all(directory).unwrap();
}
