use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADERS: [&str; 16] = [
    "X58NROREG",
    "X58IDENT",
    "X58PERIODO",
    "X58FECHA",
    "X58TIPO",
    "X58SERIE",
    "X58NUMERO",
    "X58BASE",
    "X58IGV",
    "X58CODIGO",
    "X58FLAGMON",
    "X58NORDEN",
    "X58TIPDOC",
    "X58SUBDIA",
    "X58COMPRO",
    "X58ESTADO",
];

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcoa04-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn invoice(id: &str, identity: &str, series: &str, number: &str, base: &str) -> Vec<String> {
    [
        id, identity, "202502", "20250210", "01", series, number, base, "18.00", "001", "M",
        "000001", "01", "08", "000001", "P",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn public_ctcoa04_route_emits_active_x58_rows_and_partial_pdf() {
    let directory = fixture_dir();
    let exported = directory.join("X58CPCOA-export.csv");
    let archive = directory.join("X58CPCOA.csv");
    let report_csv = directory.join("ctcoa04.csv");
    let report_pdf = directory.join("ctcoa04.pdf");

    let mut writer = csv::Writer::from_path(&exported).unwrap();
    let mut export_headers = HEADERS.to_vec();
    export_headers.push("_deleted");
    writer.write_record(export_headers).unwrap();
    let mut first = invoice("1", "P001", "F001", "000001", "100.00");
    first.push("false".to_owned());
    writer.write_record(first).unwrap();
    let mut second = invoice("2", "P002", "F002", "000002", "250.00");
    second.push("false".to_owned());
    writer.write_record(second).unwrap();
    let mut deleted = invoice("9", "P009", "F009", "000009", "900.00");
    deleted.push("true".to_owned());
    writer.write_record(deleted).unwrap();
    writer.flush().unwrap();
    let exported_before = fs::read(&exported).unwrap();

    let imported = cli(&["ctcoa02", "importar", exported.to_str().unwrap()]);
    assert_success(&imported);
    assert!(!String::from_utf8_lossy(&imported.stdout).contains("P009"));
    fs::write(&archive, imported.stdout).unwrap();
    let archive_before = fs::read(&archive).unwrap();

    let report = cli(&["ctcoa04", archive.to_str().unwrap()]);
    assert_success(&report);
    fs::write(&report_csv, &report.stdout).unwrap();

    let mut csv_reader = csv::Reader::from_reader(report.stdout.as_slice());
    let mut expected_headers = vec!["record_type", "parity"];
    expected_headers.extend(HEADERS);
    assert_eq!(
        csv_reader.headers().unwrap().iter().collect::<Vec<_>>(),
        expected_headers
    );
    let rows = csv_reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(&rows[0][0], "criteria");
    assert_eq!(&rows[0][1], "partial");
    assert_eq!(&rows[1][0], "invoice");
    assert_eq!(&rows[1][1], "partial");
    assert_eq!(&rows[1][2], "1");
    assert_eq!(&rows[1][3], "P001");
    assert_eq!(&rows[1][9], "100.00");
    assert_eq!(&rows[2][2], "2");
    assert_eq!(&rows[2][3], "P002");
    assert_eq!(&rows[2][9], "250.00");
    assert!(!String::from_utf8_lossy(&report.stdout).contains("P009"));

    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report_csv.display()))
        .arg(format!(
            "{}/reports/ctcoa04.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&report_pdf)
        .output()
        .unwrap();
    assert_success(&rendered);
    let text = pdf_text(&report_pdf);
    for expected in [
        "Consulta de archivo X58CPCOA",
        "Vista parcial",
        "F001",
        "000001",
        "100.00",
        "F002",
        "000002",
        "250.00",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    assert!(!text.contains("P009"));
    assert_eq!(fs::read(&exported).unwrap(), exported_before);
    assert_eq!(fs::read(&archive).unwrap(), archive_before);
    fs::remove_dir_all(directory).unwrap();
}
