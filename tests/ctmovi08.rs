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
}

fn fixture() -> Fixture {
    let directory = loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctmovi08-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create fixture directory: {error}"),
        }
    };
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,source_currency\n",
            "2025-01-02,01,000001,P,,Bimonetary,US\n",
            "2025-01-03,01,000002,P,,Single currency,\n",
            "2025-01-04,01,000003,P,,Ambiguous,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,sequence,memo\n",
            "2025-01-02,01,000001,MN,101,D,100.00,001,MN debit\n",
            "2025-01-02,01,000001,MN,201,H,100.00,002,MN credit\n",
            "2025-01-02,01,000001,US,101,D,27.03,003,US debit\n",
            "2025-01-02,01,000001,US,201,H,27.03,004,US credit\n",
            "2025-01-03,01,000002,MN,101,D,50.00,001,Manual MN debit\n",
            "2025-01-03,01,000002,MN,201,H,50.00,002,Manual MN credit\n",
            "2025-01-04,01,000003,MN,101,D,25.00,001,Ambiguous MN debit\n",
            "2025-01-04,01,000003,US,101,D,6.75,002,Ambiguous US debit\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        states,
        journal,
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn emitir(fixture: &Fixture, start: &str, end: &str, mode: &str, glosa: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi08"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["01", start, end, "2", mode, glosa])
        .output()
        .unwrap()
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctmovi08.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn prints_only_the_recorded_or_unambiguous_source_currency() {
    let fixture = fixture();
    let output = emitir(&fixture, "000001", "000002", "media", "S");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|field| field == name).unwrap();
    let record_type = index("record_type");
    let voucher = index("voucher");
    let currency = index("source_currency");
    let account = index("account");
    let memo = index("memo");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let criteria = rows
        .iter()
        .find(|row| &row[record_type] == "criteria")
        .unwrap();
    assert_eq!(&criteria[index("subjournal")], "01");
    assert_eq!(&criteria[index("signatures")], "2");
    assert_eq!(&criteria[index("page_mode")], "media");
    assert_eq!(&criteria[index("print_glosa")], "S");
    let details = rows
        .iter()
        .filter(|row| &row[record_type] == "detail")
        .collect::<Vec<_>>();
    assert_eq!(details.len(), 4);
    assert_eq!(&details[0][voucher], "000001");
    assert_eq!(&details[0][currency], "US");
    assert_eq!(&details[0][memo], "US debit");
    assert_eq!(&details[1][currency], "US");
    assert_eq!(&details[2][voucher], "000002");
    assert_eq!(&details[2][currency], "MN");
    assert_eq!(&details[2][memo], "Manual MN debit");
    assert_eq!(&details[3][account], "201");

    let csv = fixture.directory.join("conditional.csv");
    fs::write(&csv, output.stdout).unwrap();
    let pdf = fixture.directory.join("conditional.pdf");
    let rendered = compile(&csv, &pdf);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    assert!(fs::metadata(pdf).unwrap().len() > 0);
}

#[test]
fn rejects_ambiguous_legacy_currency_and_bad_options_and_hides_glosa_when_disabled() {
    let fixture = fixture();
    let hidden_glosa = emitir(&fixture, "000001", "000001", "completa", "N");
    assert!(hidden_glosa.status.success());
    assert!(!String::from_utf8_lossy(&hidden_glosa.stdout).contains("US debit"));

    let ambiguous = emitir(&fixture, "000003", "000003", "completa", "S");
    assert!(!ambiguous.status.success());
    assert!(ambiguous.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&ambiguous.stderr)
            .contains("multiple currencies but no recorded source currency")
    );

    for (signatures, mode, glosa) in [
        ("0", "completa", "S"),
        ("1", "media", "yes"),
        ("1", "full", "N"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctmovi08"])
            .arg(&fixture.states)
            .arg(&fixture.journal)
            .args(["01", "000001", "000001", signatures, mode, glosa])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }

    let empty = emitir(&fixture, "000004", "000005", "media", "N");
    assert!(empty.status.success());
    let csv = fixture.directory.join("empty.csv");
    fs::write(&csv, &empty.stdout).unwrap();
    let pdf = fixture.directory.join("empty.pdf");
    let rendered = compile(&csv, &pdf);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
}
