use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn legacy_module_route_deletes_voucher_to_new_csv_files() {
    let directory = std::env::temp_dir().join(format!(
        "contable-ctmovi05-{}-{}",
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
    let journal_output = directory.join("journal-deleted.csv");
    let states_output = directory.join("states-deleted.csv");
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
    let original_states = fs::read(&states).unwrap();
    let original_journal = fs::read(&journal).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi05"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .args(["01", "000001"])
        .arg(&journal_output)
        .arg(&states_output)
        .output()
        .unwrap();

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
    assert_eq!(fs::read(&states).unwrap(), original_states);
    assert_eq!(fs::read(&journal).unwrap(), original_journal);

    fs::remove_dir_all(directory).unwrap();
}
