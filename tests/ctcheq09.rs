use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const ANNEXES: &str = concat!(
    "type,code,name,reference,ruc,currency,status\n",
    "P,0001,Proveedor Uno,,,,V\n",
    "P,0002,Proveedor Dos,,,,V\n",
    "P,0003,Fuera de rango,,,,V\n",
    "C,0001,Cliente Uno,,,,V\n"
);
const REPORT_HEADERS: [&str; 20] = [
    "record_type",
    "annex_type",
    "annex_code",
    "annex_name",
    "cheque_date",
    "cheque_number",
    "subjournal",
    "voucher",
    "payee_name",
    "concept",
    "amount_us",
    "amount_mn",
    "cheque_count",
    "filter_date_start",
    "filter_date_end",
    "filter_annex_start_type",
    "filter_annex_start_code",
    "filter_annex_end_type",
    "filter_annex_end_code",
    "filter_state_excluded",
];
const CHEQUES: &str = concat!(
    "_deleted,CH_DFECCHE,CH_CNUMCHE,CH_CSUBDIA,CH_CNUMCOM,CH_CNOMCHE,CH_CCONCEP,CH_NIMPOCH,CH_CCODMON,CH_CVANEXO,CH_CCODIGO,CH_CESTADO\n",
    "false,20250101,0002,01,000002,Proveedor Uno,Factura A,125.00,MN,P,0001,P\n",
    "false,2025-01-02,0003,01,000003,Proveedor Dos,Factura B,25.50,US,P,0002,P\n",
    "false,2025-01-03,0004,01,000004,Proveedor Uno,Anulado,999.99,MN,P,0001,A\n",
    "false,2025-01-04,0008,01,000008,Proveedor Uno,Estado E,1.00,MN,P,0001,E\n",
    "true,2025-01-02,0005,01,000005,Proveedor Uno,Borrado,500.00,MN,P,0001,E\n",
    "false,2024-12-31,0006,01,000006,Proveedor Uno,Fuera de fecha,75.00,MN,P,0001,E\n",
    "false,2025-01-02,0007,01,000007,Cliente Uno,Cliente,80.00,MN,C,0001,E\n"
);

struct Fixture {
    directory: PathBuf,
    cheques: PathBuf,
    annexes: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn fixture() -> Fixture {
    let directory = loop {
        let candidate = std::env::temp_dir().join(format!(
            "contable-ctcheq09-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCHEQ09 fixture {}: {error}", candidate.display()),
        }
    };
    let fixture = Fixture {
        cheques: directory.join("PCH01.csv"),
        annexes: directory.join("annexes.csv"),
        directory,
    };
    fs::write(&fixture.cheques, CHEQUES).unwrap();
    fs::write(&fixture.annexes, ANNEXES).unwrap();
    fixture
}

fn run(
    fixture: &Fixture,
    date_start: &str,
    date_end: &str,
    annex_start_type: &str,
    annex_start_code: &str,
    annex_end_type: &str,
    annex_end_code: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctcheq09")
        .arg(&fixture.cheques)
        .arg(&fixture.annexes)
        .arg(date_start)
        .arg(date_end)
        .arg(annex_start_type)
        .arg(annex_start_code)
        .arg(annex_end_type)
        .arg(annex_end_code)
        .output()
        .unwrap()
}

fn output(fixture: &Fixture) -> Vec<u8> {
    let result = run(
        fixture,
        "2025-01-01",
        "2025-01-31",
        "P",
        "0001",
        "P",
        "0002",
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn records(bytes: &[u8]) -> Vec<csv::StringRecord> {
    csv::Reader::from_reader(bytes)
        .records()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn value(record: &csv::StringRecord, column: &str) -> String {
    let index = REPORT_HEADERS
        .iter()
        .position(|header| *header == column)
        .unwrap();
    record.get(index).unwrap().to_owned()
}

#[test]
fn filters_cheques_by_date_and_annex_range_and_totals_each_currency() {
    let fixture = fixture();
    let result = output(&fixture);
    let rows = records(&result);

    assert_eq!(value(&rows[0], "record_type"), "criteria");
    assert_eq!(value(&rows[0], "filter_state_excluded"), "EA");
    assert_eq!(value(&rows[1], "record_type"), "cheque");
    assert_eq!(value(&rows[1], "annex_code"), "0001");
    assert_eq!(value(&rows[1], "cheque_date"), "2025-01-01");
    assert_eq!(value(&rows[1], "cheque_number"), "0002");
    assert_eq!(value(&rows[1], "amount_mn"), "125.00");
    assert_eq!(value(&rows[2], "record_type"), "annex_total");
    assert_eq!(value(&rows[2], "cheque_count"), "1");
    assert_eq!(value(&rows[3], "record_type"), "cheque");
    assert_eq!(value(&rows[3], "annex_code"), "0002");
    assert_eq!(value(&rows[3], "amount_us"), "25.50");
    assert_eq!(value(&rows[4], "record_type"), "annex_total");
    assert_eq!(value(&rows[5], "record_type"), "grand_total");
    assert_eq!(value(&rows[5], "amount_us"), "25.50");
    assert_eq!(value(&rows[5], "amount_mn"), "125.00");
    assert_eq!(value(&rows[5], "cheque_count"), "2");
    let report = String::from_utf8(result).unwrap();
    assert!(!report.contains("Anulado"));
    assert!(!report.contains("Estado E"));
    assert_eq!(fs::read_to_string(&fixture.cheques).unwrap(), CHEQUES);
    assert_eq!(fs::read_to_string(&fixture.annexes).unwrap(), ANNEXES);
}

#[test]
fn rejects_invalid_ranges_and_unknown_annex_endpoints() {
    let fixture = fixture();
    let result = run(
        &fixture,
        "2025-02-01",
        "2025-01-01",
        "P",
        "0001",
        "P",
        "0002",
    );
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("date start must not be after"));

    let result = run(
        &fixture,
        "2025-01-01",
        "2025-01-31",
        "P",
        "0002",
        "P",
        "0001",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("annex start must not be after"));

    let result = run(
        &fixture,
        "2025-01-01",
        "2025-01-31",
        "P",
        "0099",
        "P",
        "0002",
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("unknown starting annex P/0099"));
}

fn report_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn renders_the_report_with_typst() {
    let fixture = fixture();
    let csv = fixture.directory.join("ctcheq09.csv");
    let pdf = fixture.directory.join("ctcheq09.pdf");
    fs::write(&csv, output(&fixture)).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctcheq09.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = report_text(&pdf);
    assert!(text.contains("Reporte de Cheques por Acreedor"));
    assert!(text.contains("Proveedor Uno"));
    assert!(text.contains("125.00"));
    assert!(text.contains("25.50"));
    let first_cheque = text.find("0002").expect("first cheque number is rendered");
    let second_cheque = text.find("0003").expect("second cheque number is rendered");
    assert!(
        first_cheque < second_cheque,
        "cheques render in annex order"
    );
    assert!(text.contains("Paridad parcial"));
}
