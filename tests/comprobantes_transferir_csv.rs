use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-transferir-csv-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

#[test]
fn transferir_csv_month_scopes_reused_voucher_numbers_before_grouping() {
    let directory = temp_dir();
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let journal_output = directory.join("journal-out.csv");
    let states_output = directory.join("states-out.csv");
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-05-22,01,050001,P,\n",
            "2025-05-22,01,050001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-05-22,01,050001,MN,101,D,19.00\n",
            "2025-05-22,01,050001,MN,101,D,20.00\n",
        ),
    )
    .unwrap();
    let source_states = fs::read(&states).unwrap();
    let source_journal = fs::read(&journal).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "transferir-csv", "mes"])
        .arg(&states)
        .arg(&journal)
        .arg("2025-05")
        .arg(&journal_output)
        .arg(&states_output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let journal_rows = csv::Reader::from_path(&journal_output)
        .unwrap()
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(journal_rows.len(), 1);
    assert_eq!(journal_rows[0].get(0), Some("2025-05-22"));
    assert_eq!(journal_rows[0].get(6), Some("20.00"));
    let state_rows = csv::Reader::from_path(&states_output)
        .unwrap()
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(state_rows.len(), 1);
    assert_eq!(state_rows[0].get(0), Some("2025-05-22"));
    assert_eq!(fs::read(&states).unwrap(), source_states);
    assert_eq!(fs::read(&journal).unwrap(), source_journal);

    fs::remove_dir_all(directory).unwrap();
}
