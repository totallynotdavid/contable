use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    omissions: PathBuf,
    journal: PathBuf,
    subjournals: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctple531-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            omissions: directory.join("omissions.csv"),
            journal: directory.join("journal.csv"),
            subjournals: directory.join("subjournals.csv"),
            directory,
        };
        let initial = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctple531", "crear"])
            .output()
            .unwrap();
        assert_success(&initial);
        fs::write(&fixture.omissions, initial.stdout).unwrap();
        fs::write(&fixture.subjournals, "code,name\n03,Diario general\n").unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2025-03-10,03,000145,MN,101,D,10.00\n",
                "2025-03-10,03,000145,MN,201,H,10.00\n",
                "2025-03-12,03,000146,MN,101,D,20.00\n",
                "2025-03-12,03,000146,MN,201,H,20.00\n",
            ),
        )
        .unwrap();
        fixture
    }

    fn add(&self, voucher: &str, real_date: &str, real_period: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctple531", "agregar"])
            .arg(&self.omissions)
            .arg(&self.journal)
            .arg(&self.subjournals)
            .args(["2025-03", "03", voucher, real_date, real_period])
            .output()
            .unwrap()
    }

    fn list(&self, month: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
        command.args(["ctple531", "listar"]).arg(&self.omissions);
        if let Some(month) = month {
            command.arg(month);
        }
        command.output().unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn maintains_omission_rows_with_default_and_overridden_real_periods() {
    let fixture = Fixture::new();
    let default_period = fixture.add("000145", "2025-02-18", "-");
    assert_success(&default_period);
    fs::write(&fixture.omissions, default_period.stdout).unwrap();

    let override_period = fixture.add("000146", "2025-02-20", "2025-01");
    assert_success(&override_period);
    fs::write(&fixture.omissions, override_period.stdout).unwrap();

    let filtered = fixture.list(Some("2025-03"));
    assert_success(&filtered);
    let mut reader = csv::Reader::from_reader(filtered.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let voucher = index("voucher");
    let real_date = index("real_date");
    let real_period = index("real_period");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(voucher), Some("000145"));
    assert_eq!(rows[0].get(real_date), Some("2025-02-18"));
    assert_eq!(rows[0].get(real_period), Some("2025-02"));
    assert_eq!(rows[1].get(voucher), Some("000146"));
    assert_eq!(rows[1].get(real_date), Some("2025-02-20"));
    assert_eq!(rows[1].get(real_period), Some("2025-01"));

    let unfiltered = fixture.list(None);
    assert_success(&unfiltered);
    assert_eq!(unfiltered.stdout, filtered.stdout);

    let duplicate = fixture.add("000145", "2025-02-18", "-");
    assert!(!duplicate.status.success());
    assert!(
        String::from_utf8_lossy(&duplicate.stderr).contains("already exists"),
        "{}",
        String::from_utf8_lossy(&duplicate.stderr)
    );
    let wrong_month = fixture.add("000145", "2025-03-10", "-");
    assert!(!wrong_month.status.success());
    assert!(
        String::from_utf8_lossy(&wrong_month.stderr).contains("earlier"),
        "{}",
        String::from_utf8_lossy(&wrong_month.stderr)
    );

    let deleted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctple531", "eliminar"])
        .arg(&fixture.omissions)
        .args(["2025-03", "03", "000145"])
        .output()
        .unwrap();
    assert_success(&deleted);
    let mut reader = csv::Reader::from_reader(deleted.stdout.as_slice());
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(voucher), Some("000146"));
}
