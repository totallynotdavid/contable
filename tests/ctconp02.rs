use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconp02-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn write_history(path: &PathBuf) {
    let headers = [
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
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(headers).unwrap();
    for (bank, month, run, statement) in [
        ("011", "2025-01", "0001", "000101"),
        ("011", "2025-02", "0002", "000102"),
    ] {
        let mut row = vec![String::new(); headers.len()];
        row[0] = "RUN".to_owned();
        row[1] = bank.to_owned();
        row[2] = month.to_owned();
        row[3] = run.to_owned();
        row[4] = statement.to_owned();
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

#[test]
fn public_sql_module_name_queries_next_run_and_selected_control_rows() {
    let directory = workdir();
    let history = directory.join("reconciliation-history.csv");
    write_history(&history);

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp02", "consultar"])
        .arg(&history)
        .arg("000102")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "bank,next_run,month,run,statement\n",
            "011,0003,2025-02,0002,000102\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}
