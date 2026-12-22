use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    records: PathBuf,
    journal: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctrgnd02-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTRGND02 fixture directory: {error}"),
            }
        };
        let fixture = Self {
            records: directory.join("CTGND.csv"),
            journal: directory.join("journal.csv"),
            directory,
        };
        fixture.write_records();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,description\n",
                "2025-01-15,01,000001,MN,101,D,100.00,Selected debit\n",
                "2025-01-15,01,000001,MN,201,H,100.00,Selected credit\n",
                "2025-01-15,01,000002,MN,102,D,200.00,Other voucher\n",
                "2025-01-15,02,000001,MN,103,D,300.00,Other subjournal\n",
            ),
        )
        .unwrap();
        fixture
    }

    fn write_records(&self) {
        let template = cli(&["ctrgnd01", "plantilla"]);
        assert_success(&template);
        let mut reader = csv::Reader::from_reader(template.stdout.as_slice());
        let headers = reader.headers().unwrap().clone();
        let mut row = vec![String::new(); headers.len()];
        for (name, value) in [
            ("ND_CSUBDIA", "01"),
            ("ND_CCOMPRO", "000001"),
            ("ND_TIPREG", "B"),
            ("ND_FECCOM", "2025-01-15"),
            ("ND_CODMON", "MN"),
            ("ND_CCODANE", "P0001"),
            ("ND_TIPDOC", "91"),
            ("ND_NUMDOC", "F001-123"),
            ("ND_FECDOC", "2025-01-15"),
            ("ND_CNUMIDP", "FOREIGN-01"),
            ("ND_CRAZSOP", "Foreign provider"),
            ("ND_CNACIOP", "US01"),
            ("ND_CTIPORG", "1"),
        ] {
            let column = headers.iter().position(|header| header == name).unwrap();
            row[column] = value.to_owned();
        }
        let mut writer = csv::Writer::from_path(&self.records).unwrap();
        writer.write_record(headers.iter()).unwrap();
        writer.write_record(row).unwrap();
        writer.flush().unwrap();
    }

    fn consultar(&self, subjournal: &str, voucher: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctrgnd02", "comprobante"])
            .arg(&self.records)
            .arg(&self.journal)
            .arg(subjournal)
            .arg(voucher)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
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

#[test]
fn queries_only_the_goods_voucher_linked_in_ctgnd() {
    let fixture = Fixture::new();
    let original_records = fs::read(&fixture.records).unwrap();
    let original_journal = fs::read(&fixture.journal).unwrap();

    let selected = fixture.consultar("01", "000001");
    assert_success(&selected);
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,description\n",
            "2025-01-15,01,000001,MN,101,D,100.00,Selected debit\n",
            "2025-01-15,01,000001,MN,201,H,100.00,Selected credit\n",
        )
    );

    let journal_only = fixture.consultar("01", "000002");
    assert!(!journal_only.status.success());
    assert!(
        String::from_utf8_lossy(&journal_only.stderr)
            .contains("non-domiciled purchase voucher not found")
    );
    assert!(journal_only.stdout.is_empty());
    assert_eq!(fs::read(&fixture.records).unwrap(), original_records);
    assert_eq!(fs::read(&fixture.journal).unwrap(), original_journal);
}
