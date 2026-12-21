use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const HEADER: &str =
    "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n";

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp06-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

#[test]
fn public_sql_module_name_selects_and_removes_manual_match_pairs() {
    let directory = workdir();
    let manual_pairs = directory.join("manual-pairs.csv");

    let first = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp06", "seleccionar", "-"])
        .args(["011", "000101", "1", "01", "000001", "0001"])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        String::from_utf8(first.stdout.clone()).unwrap(),
        concat!(
            "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n",
            "011,000101,1,01,000001,0001\n",
        )
    );
    fs::write(&manual_pairs, &first.stdout).unwrap();
    let original = fs::read(&manual_pairs).unwrap();

    let added = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp06", "seleccionar"])
        .arg(&manual_pairs)
        .args(["011", "000101", "2", "01", "000002", "0001"])
        .output()
        .unwrap();
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    assert_eq!(fs::read(&manual_pairs).unwrap(), original);
    let expected_added = concat!(
        "bank,statement,statement_item,accounting_subjournal,accounting_voucher,accounting_sequence\n",
        "011,000101,1,01,000001,0001\n",
        "011,000101,2,01,000002,0001\n",
    );
    assert_eq!(String::from_utf8(added.stdout).unwrap(), expected_added);
    let manual_pairs_with_two = directory.join("manual-pairs-with-two.csv");
    fs::write(&manual_pairs_with_two, expected_added).unwrap();

    let removed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp06", "deseleccionar"])
        .arg(&manual_pairs_with_two)
        .args(["011", "000101", "1"])
        .output()
        .unwrap();
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    assert_eq!(
        String::from_utf8(removed.stdout).unwrap(),
        format!("{HEADER}011,000101,2,01,000002,0001\n")
    );

    fs::remove_dir_all(directory).unwrap();
}
