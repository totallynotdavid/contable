use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = (0..100)
            .find_map(|_| {
                let counter = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
                let candidate = std::env::temp_dir().join(format!(
                    "contable-ctlogc01-{}-{counter}",
                    std::process::id()
                ));
                match fs::create_dir(&candidate) {
                    Ok(()) => Some(candidate),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(error) => panic!("could not create test directory: {error}"),
                }
            })
            .expect("could not allocate a unique test directory");
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn write(&self, name: &str, contents: &str) {
        fs::write(self.path(name), contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }

    fn log(&self) {
        self.write(
            "deletion-log.csv",
            concat!(
                "LG_ITEM,LG_CSUBDIA,LG_CCOMPRO,LG_CSECUEN,LG_DCOMPRO,LG_CGLOSA,LG_CCODMON,LG_DIMPORT,LG_CUSER,LG_CUSUCRE,LG_TIPUSE,LG_DFECELI,LG_DFECCRE\n",
                "0002,01,000002,0001,2025-01-12,Second row,MN,20.00,alice,bob,O,2025-01-13,2025-01-01\n",
                "0001,01,000001,0001,2025-01-11,First row,US,10.00,carol,dave,A,2025-01-12,2025-01-01\n",
                "0003,02,000003,0001,2025-02-11,Other month,MN,30.00,erin,frank,O,2025-02-12,2025-02-01\n",
            ),
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn filters_month_and_subjournal_then_exports_grid_columns_in_index_order() {
    let fixture = Fixture::new();
    fixture.log();

    let output = fixture.run(&["ctlogc01", "consultar", "deletion-log.csv", "01", "01", "-"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "item",
            "subjournal",
            "voucher",
            "sequence",
            "date",
            "description",
            "currency",
            "total",
            "user",
            "user_type",
            "deleted_on",
        ]
    );
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get(2), Some("000001"));
    assert_eq!(rows[0].get(8), Some("carol"));
    assert_eq!(rows[1].get(2), Some("000002"));
}

#[test]
fn filters_exact_voucher_and_accepts_all_month_and_subjournals() {
    let fixture = Fixture::new();
    fixture.log();

    let output = fixture.run(&[
        "ctlogc01",
        "consultar",
        "deletion-log.csv",
        "00",
        "Todos",
        "000003",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get(2), Some("000003"));
}

#[test]
fn rejects_invalid_month_and_unrecognized_source_schema() {
    let fixture = Fixture::new();
    fixture.log();
    let invalid_month = fixture.run(&["ctlogc01", "consultar", "deletion-log.csv", "13", "-", "-"]);
    assert!(!invalid_month.status.success());
    assert!(String::from_utf8_lossy(&invalid_month.stderr).contains("month must be 00"));

    fixture.write("wrong.csv", "date,subjournal,voucher\n");
    let invalid_schema = fixture.run(&["ctlogc01", "consultar", "wrong.csv", "00", "-", "-"]);
    assert!(!invalid_schema.status.success());
    assert!(String::from_utf8_lossy(&invalid_schema.stderr).contains("LG_* schema"));

    fixture.write(
        "invalid-date.csv",
        concat!(
            "LG_ITEM,LG_CSUBDIA,LG_CCOMPRO,LG_CSECUEN,LG_DCOMPRO,LG_CGLOSA,LG_CCODMON,LG_DIMPORT,LG_CUSER,LG_CUSUCRE,LG_TIPUSE,LG_DFECELI,LG_DFECCRE\n",
            "0001,01,000001,0001,2025-13-40,Invalid,MN,1.00,alice,bob,O,2025-01-13,2025-01-01\n",
        ),
    );
    let invalid_date = fixture.run(&["ctlogc01", "consultar", "invalid-date.csv", "00", "-", "-"]);
    assert!(!invalid_date.status.success());
    assert!(String::from_utf8_lossy(&invalid_date.stderr).contains("invalid LG_DCOMPRO date"));
}
