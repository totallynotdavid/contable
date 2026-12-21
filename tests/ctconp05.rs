use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

const HEADERS: [&str; 24] = [
    "record",
    "bank",
    "month",
    "run",
    "statement",
    "comparison_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "comparison_status",
    "match_result",
    "statement_situation",
];

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp05-{}-{}-{}",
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

fn write_history(path: &PathBuf) {
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(HEADERS).unwrap();
    for (month, run, statement) in [("2025-01", "0001", "000101"), ("2025-02", "0002", "000102")] {
        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = "RUN".to_owned();
        row[1] = "011".to_owned();
        row[2] = month.to_owned();
        row[3] = run.to_owned();
        row[4] = statement.to_owned();
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

#[test]
fn public_sql_module_name_undoes_only_the_latest_definitive_run() {
    let directory = workdir();
    let history = directory.join("reconciliation-history.csv");
    write_history(&history);
    let original = fs::read(&history).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp05", "desconciliar"])
        .arg(&history)
        .args(["011", "ultima", "N"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&history).unwrap(), original);

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        HEADERS
    );
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].iter().take(5).collect::<Vec<_>>(),
        ["RUN", "011", "2025-01", "0001", "000101"]
    );

    fs::remove_dir_all(directory).unwrap();
}
