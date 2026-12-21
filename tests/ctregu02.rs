use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

const CANDIDATE_HEADER: &str = "subjournal,account,account_name,balance_level,annex_type,annex,reference_annex,document_type,document_number,document_date,due_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,original_currency,original_balance,other_currency,other_balance";

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctregu02-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create {}: {error}", path.display()),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn candidate_rows(output: &Output) -> Vec<csv::StringRecord> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        CANDIDATE_HEADER.split(',').collect::<Vec<_>>()
    );
    reader.records().map(Result::unwrap).collect()
}

fn candidates() -> String {
    let mut data = String::from(CANDIDATE_HEADER);
    data.push('\n');
    data.push_str(concat!(
        "55,120101,Receivable,3,C,C001,,FA,INV-01,2024-03-02,,NA,ALT-1,2024-03-03,US,0.00,MN,10.00\n",
        "55,120101,Receivable,3,C,C002,,FA,INV-01,2024-03-02,,NA,ALT-2,2024-03-03,US,0.00,MN,20.00\n",
        "55,120101,Receivable,3,C,C001,,ND,INV-01,2024-03-02,,,,,US,0.00,MN,30.00\n",
        "55,120101,Receivable,3,C,C001,,FA,INV-02,2024-03-02,,,,,US,0.00,MN,40.00\n",
        "55,120102,Other,3,C,C001,,FA,INV-01,2024-03-02,,,,,US,0.00,MN,50.00\n"
    ));
    data
}

#[test]
fn ctregu02_consults_and_removes_only_the_matching_candidate() {
    let dir = temp_dir();
    let source = dir.join("candidates.csv");
    fs::write(&source, candidates()).unwrap();
    let original = fs::read(&source).unwrap();

    let selected = cli(&[
        "ctregu02",
        "consultar",
        source.to_str().unwrap(),
        "120101",
        "C001",
        "FA",
        "INV-01",
    ]);
    let selected_rows = candidate_rows(&selected);
    assert_eq!(selected_rows.len(), 1);
    assert_eq!(selected_rows[0].get(1), Some("120101"));
    assert_eq!(selected_rows[0].get(5), Some("C001"));
    assert_eq!(selected_rows[0].get(7), Some("FA"));
    assert_eq!(selected_rows[0].get(8), Some("INV-01"));
    assert_eq!(selected_rows[0].get(17), Some("10.00"));
    assert_eq!(fs::read(&source).unwrap(), original);

    let removed = cli(&[
        "ctregu02",
        "eliminar",
        source.to_str().unwrap(),
        "120101",
        "C001",
        "FA",
        "INV-01",
    ]);
    let remaining_rows = candidate_rows(&removed);
    assert_eq!(remaining_rows.len(), 4);
    assert!(remaining_rows.iter().all(|row| {
        row.get(1) != Some("120101")
            || row.get(5) != Some("C001")
            || row.get(7) != Some("FA")
            || row.get(8) != Some("INV-01")
    }));
    assert_eq!(remaining_rows[0].get(17), Some("20.00"));
    assert_eq!(remaining_rows[1].get(17), Some("30.00"));
    assert_eq!(remaining_rows[2].get(17), Some("40.00"));
    assert_eq!(remaining_rows[3].get(17), Some("50.00"));
    assert_eq!(fs::read(&source).unwrap(), original);
}

#[test]
fn ctregu02_rejects_duplicate_candidate_keys_without_output() {
    let dir = temp_dir();
    let source = dir.join("candidates.csv");
    let duplicate_rows = format!(
        "{CANDIDATE_HEADER}\n55,120101,Receivable,3,C,C001,,FA,INV-01,2024-03-02,,,,,US,0.00,MN,10.00\n55,120101,Receivable,3,C,C001,,FA,INV-01,2024-03-03,,,,,US,0.00,MN,20.00\n"
    );
    fs::write(&source, duplicate_rows).unwrap();
    let original = fs::read(&source).unwrap();

    for operation in ["consultar", "eliminar"] {
        let output = cli(&[
            "ctregu02",
            operation,
            source.to_str().unwrap(),
            "120101",
            "C001",
            "FA",
            "INV-01",
        ]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("candidate key is ambiguous"));
        assert!(output.stdout.is_empty());
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}
