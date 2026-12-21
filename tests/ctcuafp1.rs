use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADERS: [&str; 13] = [
    "period",
    "employee_code",
    "afp",
    "cuspp",
    "document_type",
    "document_number",
    "paternal_surname",
    "maternal_surname",
    "names",
    "remuneration",
    "voluntary_with_pension",
    "voluntary_without_pension",
    "employer_contribution",
];

const EMPLOYEE_Z: [&str; 13] = [
    "201408",
    "20000000002",
    "HA",
    "451QEWQ485",
    "5",
    "25724195",
    "POSTIÑO",
    "SAAVEDRA",
    "HERNAN",
    "1000.00",
    "25.50",
    "40.00",
    "5.00",
];

const EMPLOYEE_A: [&str; 13] = [
    "201408",
    "10000000001",
    "RI",
    "QWERT12345",
    "5",
    "87654321",
    "RIVERA",
    "LOPEZ",
    "LUIS",
    "200.05",
    "0.00",
    "0.00",
    "1.20",
];

const OTHER_PERIOD: [&str; 13] = [
    "201409",
    "30000000003",
    "IN",
    "ASDF12345",
    "5",
    "11223344",
    "NUÑEZ",
    "PEREZ",
    "MARIA",
    "300.00",
    "0.00",
    "0.00",
    "0.00",
];

struct Fixture {
    directory: PathBuf,
    records: PathBuf,
    original_records: Vec<u8>,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcuafp1-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    let records = directory.join("afpnet.csv");
    write_records(&records, &[EMPLOYEE_Z, EMPLOYEE_A, OTHER_PERIOD]);
    let original_records = fs::read(&records).unwrap();
    Fixture {
        directory,
        records,
        original_records,
    }
}

fn write_records(path: &Path, rows: &[[&str; 13]]) {
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(HEADERS).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

fn write_entry(path: &Path, row: [&str; 13]) {
    write_records(path, &[row]);
}

fn run(args: &[&str]) -> Output {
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

fn records(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        HEADERS
    );
    reader.records().map(Result::unwrap).collect()
}

#[test]
fn legacy_named_route_maintains_lists_and_exports_afpnet_records() {
    let fixture = fixture();
    let initialized = run(&["ctcuafp1", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(
        String::from_utf8(initialized.stdout).unwrap(),
        format!("{}\n", HEADERS.join(","))
    );

    let listed = run(&[
        "ctcuafp1",
        "listar",
        fixture.records.to_str().unwrap(),
        "201408",
    ]);
    assert_success(&listed);
    let listed_rows = records(&listed);
    assert_eq!(listed_rows.len(), 2);
    assert_eq!(listed_rows[0].get(1), Some("20000000002"));
    assert_eq!(listed_rows[1].get(1), Some("10000000001"));

    let consulted = run(&[
        "ctcuafp1",
        "consultar",
        fixture.records.to_str().unwrap(),
        "201408",
        "10000000001",
    ]);
    assert_success(&consulted);
    let consulted_rows = records(&consulted);
    assert_eq!(consulted_rows.len(), 1);
    assert_eq!(consulted_rows[0].get(8), Some("LUIS"));

    let added_entry = fixture.directory.join("added.csv");
    write_entry(
        &added_entry,
        [
            "201408",
            "40000000004",
            "PR",
            "ZXCVB12345",
            "5",
            "99887766",
            "LOPEZ",
            "DIAZ",
            "SARA",
            "25.00",
            "0.00",
            "0.00",
            "0.00",
        ],
    );
    let added = run(&[
        "ctcuafp1",
        "agregar",
        fixture.records.to_str().unwrap(),
        added_entry.to_str().unwrap(),
    ]);
    assert_success(&added);
    assert_eq!(records(&added).len(), 4);
    assert_eq!(
        fs::read(&fixture.records).unwrap(),
        fixture.original_records
    );

    let modified_entry = fixture.directory.join("modified.csv");
    write_entry(
        &modified_entry,
        [
            "201408",
            "20000000002",
            "HA",
            "451QEWQ485",
            "5",
            "25724195",
            "POSTIGO",
            "SAAVEDRA",
            "HERNAN",
            "1100.00",
            "25.50",
            "40.00",
            "5.00",
        ],
    );
    let modified = run(&[
        "ctcuafp1",
        "modificar",
        fixture.records.to_str().unwrap(),
        "201408",
        "20000000002",
        modified_entry.to_str().unwrap(),
    ]);
    assert_success(&modified);
    let modified_rows = records(&modified);
    assert_eq!(modified_rows.len(), 3);
    assert_eq!(modified_rows[0].get(9), Some("1100.00"));
    assert_eq!(
        fs::read(&fixture.records).unwrap(),
        fixture.original_records
    );

    let removed = run(&[
        "ctcuafp1",
        "eliminar",
        fixture.records.to_str().unwrap(),
        "201408",
        "10000000001",
    ]);
    assert_success(&removed);
    let removed_rows = records(&removed);
    assert_eq!(removed_rows.len(), 2);
    assert!(
        removed_rows
            .iter()
            .all(|row| row.get(1) != Some("10000000001"))
    );
    assert_eq!(
        fs::read(&fixture.records).unwrap(),
        fixture.original_records
    );

    let report_csv = fixture.directory.join("afpnet-201408.csv");
    fs::write(&report_csv, &listed.stdout).unwrap();
    if Command::new("typst").arg("--version").output().is_ok() {
        let template = fixture.directory.join("ctcuafp01.typ");
        let pdf = fixture.directory.join("afpnet-201408.pdf");
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ctcuafp01.typ"),
            &template,
        )
        .unwrap();
        let rendered = Command::new("typst")
            .args(["compile", "--root", ".", "--input"])
            .arg("data=afpnet-201408.csv")
            .arg("--input")
            .arg("period=201408")
            .arg("ctcuafp01.typ")
            .arg("afpnet-201408.pdf")
            .current_dir(&fixture.directory)
            .output()
            .unwrap();
        assert_success(&rendered);
        assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
        let extracted = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&extracted);
        let text = String::from_utf8_lossy(&extracted.stdout);
        assert!(text.contains("CTCUAFP01"));
        assert!(text.contains("POSTIÑO"));
        assert!(text.contains("1000.00"));
        assert!(text.contains("Reporte de revisión"));
    }

    let output_dir = fixture.directory.join("export");
    fs::create_dir(&output_dir).unwrap();
    let generated = run(&[
        "ctcuafp1",
        "generar",
        "201408",
        "20435412311",
        fixture.records.to_str().unwrap(),
        output_dir.to_str().unwrap(),
    ]);
    assert_success(&generated);
    assert!(String::from_utf8_lossy(&generated.stdout).contains("2 independent workers"));
    let path = output_dir.join("AFP_20435412311M_201408.txt");
    let bytes = fs::read(&path).unwrap();
    let lines = bytes.split(|byte| *byte == b'\n').collect::<Vec<_>>();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].ends_with(b"\r"));
    assert!(lines[1].ends_with(b"\r"));
    let first = &lines[0][..lines[0].len() - 1];
    let second = &lines[1][..lines[1].len() - 1];
    assert_eq!(first.len(), 137);
    assert_eq!(second.len(), 137);
    assert_eq!(&first[0..5], b"00001");
    assert_eq!(&first[5..17], b"QWERT12345  ");
    assert_eq!(&first[18..38], b"87654321            ");
    assert_eq!(&first[98..107], b"000020005");
    assert_eq!(&first[125..137], b"000000120IRI");
    assert_eq!(&second[0..5], b"00002");
    assert_eq!(&second[38..45], b"POSTI\xD1O");
    assert_eq!(&second[78..98], b"HERNAN              ");
    assert_eq!(&second[98..107], b"000100000");
    assert_eq!(&second[107..116], b"000002550");
    assert_eq!(&second[116..125], b"000004000");
    assert_eq!(&second[125..137], b"000000500IHA");

    let protected = fs::read(&path).unwrap();
    let overwrite = run(&[
        "ctcuafp1",
        "generar",
        "201408",
        "20435412311",
        fixture.records.to_str().unwrap(),
        output_dir.to_str().unwrap(),
    ]);
    assert!(!overwrite.status.success());
    assert_eq!(fs::read(path).unwrap(), protected);
    assert_eq!(fs::read(fixture.records).unwrap(), fixture.original_records);
    fs::remove_dir_all(fixture.directory).unwrap();
}
