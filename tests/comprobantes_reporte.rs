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
        let path = std::env::temp_dir().join(format!(
            "contable-voucher-report-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create fixture directory: {error}"),
        }
    };
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,conversion,conversion_type,exchange_rate,exchange_date,observation\n",
            "2025-01-02,01,000001,P,,Venta de café,S,M,3.7000,2025-01-02,Revisar documento\n",
            "2025-01-10,01,000002,P,,Pendiente,N,,,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,memo\n",
            "2025-01-02,01,000001,MN,101,D,100.00,Glosa MN debe\n",
            "2025-01-02,01,000001,MN,201,H,100.00,Glosa MN haber\n",
            "2025-01-02,01,000001,US,101,D,25.00,Glosa US debe\n",
            "2025-01-02,01,000001,US,201,H,25.00,Glosa US haber\n",
            "2025-01-10,01,000002,MN,101,D,12.50,En espera MN\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General Journal\n").unwrap();
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();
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

fn reporte(fixture: &Fixture, start: &str, end: &str, spacing: &str, catalog: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["comprobantes", "reporte"])
        .arg(&fixture.states)
        .arg(&fixture.journal);
    command.args(["01", start, end, spacing]);
    if catalog {
        command.arg(&fixture.subjournals);
    }
    command.output().unwrap()
}

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/reporte-comprobantes.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn ctmovi06(fixture: &Fixture, start: &str, end: &str, spacing: &str, catalog: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctmovi06"])
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .args(["01", start, end, spacing]);
    if catalog {
        command.arg(&fixture.subjournals);
    }
    command.output().unwrap()
}

#[test]
fn selects_vouchers_with_metadata_details_currency_totals_and_typst_output() {
    let fixture = fixture();
    for spacing in ["1", "2"] {
        let output = reporte(&fixture, "000001", "000001", spacing, true);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let legacy_route = ctmovi06(&fixture, "000001", "000001", spacing, true);
        assert!(
            legacy_route.status.success(),
            "{}",
            String::from_utf8_lossy(&legacy_route.stderr)
        );
        assert_eq!(legacy_route.stdout, output.stdout);
        let text = String::from_utf8(output.stdout.clone()).unwrap();
        assert!(text.contains("criteria,partial,01,General Journal,000001,000001"));
        assert!(text.contains("voucher,partial,01,General Journal,000001,000001"));
        assert!(text.contains("Venta de café"));
        assert!(text.contains("3.7000"));
        assert!(text.contains("Revisar documento"));
        assert!(!text.contains("000002"));

        let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
        let headers = reader.headers().unwrap().clone();
        let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
        let record_type = index("record_type");
        let sequence = index("sequence");
        let currency = index("currency");
        let debit = index("debit");
        let credit = index("credit");
        let memo = index("memo");
        let records = reader.records().map(Result::unwrap).collect::<Vec<_>>();
        let details = records
            .iter()
            .filter(|row| &row[record_type] == "detail")
            .collect::<Vec<_>>();
        let totals = records
            .iter()
            .filter(|row| &row[record_type] == "total")
            .collect::<Vec<_>>();
        assert_eq!(details.len(), 4);
        assert_eq!(&details[0][sequence], "001");
        assert_eq!(&details[0][currency], "MN");
        assert_eq!(&details[0][debit], "100.00");
        assert_eq!(&details[0][credit], "");
        assert_eq!(&details[0][memo], "Glosa MN debe");
        assert_eq!(totals.len(), 2);

        let csv = fixture
            .directory
            .join(format!("reporte-comprobantes-{spacing}.csv"));
        fs::write(&csv, legacy_route.stdout).unwrap();
        let pdf = fixture
            .directory
            .join(format!("reporte-comprobantes-{spacing}.pdf"));
        let rendered = compile(&csv, &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        assert!(fs::metadata(pdf).unwrap().len() > 0);
    }
}

#[test]
fn handles_empty_ranges_and_rejects_invalid_spacing_or_changed_finalized_rows() {
    let fixture = fixture();
    let empty = ctmovi06(&fixture, "000003", "000004", "1", false);
    assert!(empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stdout).contains("criteria,partial"));

    let invalid = ctmovi06(&fixture, "000001", "000001", "3", true);
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());

    let journal = fs::read_to_string(&fixture.journal).unwrap();
    fs::write(
        &fixture.journal,
        journal.replace("MN,101,D,100.00", "MN,101,D,99.00"),
    )
    .unwrap();
    let changed = ctmovi06(&fixture, "000001", "000001", "1", true);
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("changed since finalization"));
    assert!(changed.stdout.is_empty());
}
