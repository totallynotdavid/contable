use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

const MOVEMENT_HEADERS: [&str; 13] = [
    "bank",
    "month",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "currency",
    "side",
    "document_type",
    "document_number",
    "document_date",
    "amount",
];

const HISTORY_HEADERS: [&str; 24] = [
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

const REPORT_HEADERS: [&str; 8] = [
    "bank",
    "document_date",
    "document",
    "voucher_date",
    "currency",
    "side",
    "amount",
    "situation",
];

fn workdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctconc01-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    dir
}

fn write_inputs(dir: &PathBuf) -> (PathBuf, PathBuf) {
    let movements = dir.join("bank-movements.csv");
    let mut writer = csv::Writer::from_path(&movements).unwrap();
    writer.write_record(MOVEMENT_HEADERS).unwrap();
    writer
        .write_record([
            "011",
            "2025-01",
            "2025-01-02",
            "01",
            "000002",
            "0001",
            "10401",
            "MN",
            "H",
            "CH",
            "1234",
            "2025-01-01",
            "50.00",
        ])
        .unwrap();
    writer.flush().unwrap();

    let history = dir.join("reconciliation-history.csv");
    let mut writer = csv::Writer::from_path(&history).unwrap();
    writer.write_record(HISTORY_HEADERS).unwrap();
    let mut run = vec![String::new(); HISTORY_HEADERS.len()];
    run[0] = "RUN".to_owned();
    run[1] = "011".to_owned();
    run[2] = "2025-01".to_owned();
    run[3] = "0001".to_owned();
    run[4] = "000101".to_owned();
    writer.write_record(run).unwrap();

    let mut row = vec![String::new(); HISTORY_HEADERS.len()];
    row[0] = "ROW".to_owned();
    row[1] = "011".to_owned();
    row[2] = "2025-01".to_owned();
    row[3] = "0001".to_owned();
    row[4] = "000101".to_owned();
    row[5] = "CONCILIADO".to_owned();
    row[6] = "1".to_owned();
    row[7] = "2025-01-02".to_owned();
    row[8] = "H".to_owned();
    row[9] = "CH".to_owned();
    row[10] = "1234".to_owned();
    row[11] = "50.00".to_owned();
    row[12] = "01".to_owned();
    row[13] = "000002".to_owned();
    row[14] = "0001".to_owned();
    row[15] = "2025-01-02".to_owned();
    row[16] = "H".to_owned();
    row[17] = "CH".to_owned();
    row[18] = "1234".to_owned();
    row[19] = "2025-01-01".to_owned();
    row[20] = "50.00".to_owned();
    row[21] = "CANCELADO".to_owned();
    row[22] = "COINCIDE".to_owned();
    row[23] = "P".to_owned();
    writer.write_record(row).unwrap();
    writer.flush().unwrap();
    (movements, history)
}

fn query(
    legacy_alias: bool,
    movements: &PathBuf,
    history: &PathBuf,
    search: Option<&str>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    if legacy_alias {
        command.arg("ctconc01");
    } else {
        command.args(["conciliacion", "consultas", "movimiento-contable-banco"]);
    }
    command.arg(movements).arg(history);
    if let Some(search) = search {
        command.arg(search);
    }
    command.output().unwrap()
}

#[test]
fn ctconc01_runs_the_bank_movement_query_without_changing_inputs() {
    let dir = workdir();
    let (movements, history) = write_inputs(&dir);
    let movements_before = fs::read(&movements).unwrap();
    let history_before = fs::read(&history).unwrap();

    let generic = query(false, &movements, &history, None);
    let alias = query(true, &movements, &history, None);
    assert!(
        generic.status.success(),
        "{}",
        String::from_utf8_lossy(&generic.stderr)
    );
    assert!(
        alias.status.success(),
        "{}",
        String::from_utf8_lossy(&alias.stderr)
    );
    assert_eq!(alias.stdout, generic.stdout);
    let mut reader = csv::Reader::from_reader(alias.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        REPORT_HEADERS
    );
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].iter().collect::<Vec<_>>(),
        [
            "011",
            "2025-01-01",
            "CH-1234",
            "2025-01-02",
            "MN",
            "H",
            "50.00",
            "C",
        ]
    );

    let search = query(true, &movements, &history, Some("ch-1234"));
    assert!(search.status.success());
    assert_eq!(search.stdout, alias.stdout);
    let no_match = query(true, &movements, &history, Some("missing"));
    assert!(no_match.status.success());
    assert_eq!(
        csv::Reader::from_reader(no_match.stdout.as_slice())
            .records()
            .count(),
        0
    );

    assert_eq!(fs::read(&movements).unwrap(), movements_before);
    assert_eq!(fs::read(&history).unwrap(), history_before);
    fs::remove_dir_all(dir).unwrap();
}
