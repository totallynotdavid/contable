use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    subjournals: PathBuf,
}

fn fixture() -> Fixture {
    let directory = loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctvari04-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create fixture directory: {error}"),
        }
    };
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let subjournals = directory.join("subjournals.csv");
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description\n",
            "2025-01-02,01,000001,P,,January voucher\n",
            "2025-02-03,01,000002,P,,February voucher\n",
            "2025-02-04,02,000001,P,,Other subjournal\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2025-01-02,01,000001,MN,101,D,100.00,January debit\n",
            "2025-01-02,01,000001,MN,201,H,100.00,January credit\n",
            "2025-02-03,01,000002,US,101,D,25.00,February debit\n",
            "2025-02-03,01,000002,US,201,H,25.00,February credit\n",
            "2025-02-04,02,000001,MN,101,D,7.00,Other journal\n",
        ),
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n01,General\n02,Sales\n").unwrap();
    Fixture {
        directory,
        states,
        journal,
        subjournals,
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn run(fixture: &Fixture, start: &str, end: &str, spacing: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctvari04"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args([start, end, "01", "000001", "000002", spacing])
        .arg(&fixture.subjournals)
        .output()
        .unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn pdf_text(pdf: &Path) -> String {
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
fn selects_the_month_range_and_subjournal_and_renders_typst() {
    let fixture = fixture();
    let january = run(&fixture, "2025-01", "2025-01", "1");
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_text = String::from_utf8(january.stdout).unwrap();
    assert!(january_text.contains("voucher,partial,01,General,000001,000002,1,2025-01-02"));
    assert!(!january_text.contains("2025-02-03"));

    let output = run(&fixture, "2025-01", "2025-02", "1");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let record_type = index("record_type");
    let month_start = index("month_start");
    let month_end = index("month_end");
    let spacing = index("spacing");
    let voucher = index("voucher");
    let subjournal = index("subjournal");
    let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let criteria = records
        .iter()
        .find(|row| &row[record_type] == "criteria")
        .unwrap();
    assert_eq!(&criteria[month_start], "2025-01");
    assert_eq!(&criteria[month_end], "2025-02");
    assert_eq!(&criteria[spacing], "1");
    let vouchers = records
        .iter()
        .filter(|row| &row[record_type] == "voucher")
        .collect::<Vec<_>>();
    assert_eq!(vouchers.len(), 2);
    assert_eq!(&vouchers[0][voucher], "000001");
    assert_eq!(&vouchers[1][voucher], "000002");
    assert!(vouchers.iter().all(|row| &row[subjournal] == "01"));

    let two_line = run(&fixture, "2025-01", "2025-02", "2");
    assert!(
        two_line.status.success(),
        "{}",
        String::from_utf8_lossy(&two_line.stderr)
    );
    let mut reader = csv::Reader::from_reader(two_line.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let spacing = headers.iter().position(|name| name == "spacing").unwrap();
    let criteria = reader.records().next().unwrap().unwrap();
    assert_eq!(&criteria[spacing], "2");

    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF text check: typst and pdftotext are required");
        return;
    }
    let csv_path = fixture.directory.join("ctvari04.csv");
    let pdf_path = fixture.directory.join("ctvari04.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .arg(format!(
            "{}/reports/reporte-comprobantes.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf_path)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf_path);
    for expected in [
        "Meses: 2025-01 a 2025-02",
        "000001",
        "000002",
        "100.00",
        "25.00",
        "Paridad parcial",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
}

#[test]
fn rejects_reversed_month_ranges_and_invalid_argument_counts() {
    let fixture = fixture();
    let reversed = run(&fixture, "2025-02", "2025-01", "1");
    assert!(!reversed.status.success());
    assert!(
        String::from_utf8_lossy(&reversed.stderr)
            .contains("initial month must be on or before final month")
    );

    let malformed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctvari04", "only-one-argument"])
        .output()
        .unwrap();
    assert!(!malformed.status.success());
    assert!(String::from_utf8_lossy(&malformed.stderr).contains("YYYY-MM_START"));
}
