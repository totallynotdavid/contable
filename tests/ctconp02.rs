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

fn write_inputs(next: &PathBuf, history: &PathBuf) {
    fs::write(next, "next_reconciliation\n17\n").unwrap();
    fs::write(
        history,
        concat!(
            "operation,number,closing_date,process_date,start_time,end_time,user\n",
            "P,00013,012026,2026-01-06,08:15,08:30,alice\n",
            "D,00014,022026,2026-02-01,09:00,09:07,bob\n",
        ),
    )
    .unwrap();
}

#[test]
fn public_sql_module_name_emits_next_number_and_matching_control_grid_rows() {
    let directory = workdir();
    let next = directory.join("next-control.csv");
    let history = directory.join("control-history.csv");
    write_inputs(&next, &history);
    let next_before = fs::read(&next).unwrap();
    let history_before = fs::read(&history).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp02", "consultar"])
        .arg(&next)
        .arg(&history)
        .arg("bob")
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
            "record,next_reconciliation,operation,number,closing_date,process_date,start_time,end_time,user\n",
            "NEXT,17,,,,,,,\n",
            "HISTORY,,D,00014,022026,2026-02-01,09:00,09:07,bob\n",
        )
    );
    assert_eq!(fs::read(next).unwrap(), next_before);
    assert_eq!(fs::read(history).unwrap(), history_before);

    let no_match = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp02", "consultar"])
        .arg(directory.join("next-control.csv"))
        .arg(directory.join("control-history.csv"))
        .arg("no-match")
        .output()
        .unwrap();
    assert!(
        no_match.status.success(),
        "{}",
        String::from_utf8_lossy(&no_match.stderr)
    );
    assert_eq!(
        String::from_utf8(no_match.stdout).unwrap(),
        concat!(
            "record,next_reconciliation,operation,number,closing_date,process_date,start_time,end_time,user\n",
            "NEXT,17,,,,,,,\n",
        )
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn public_sql_module_name_rejects_multiple_next_number_rows() {
    let directory = workdir();
    let next = directory.join("next-control.csv");
    let history = directory.join("control-history.csv");
    fs::write(&next, "next_reconciliation\n17\n18\n").unwrap();
    fs::write(
        &history,
        "operation,number,closing_date,process_date,start_time,end_time,user\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctconp02", "consultar"])
        .arg(&next)
        .arg(&history)
        .output()
        .unwrap();

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("CTCONP02 next-control must contain exactly one row")
    );

    fs::remove_dir_all(directory).unwrap();
}
