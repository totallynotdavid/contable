use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-cttri08-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTTRI08 fixture directory: {error}"),
            }
        };
        Self(directory)
    }

    fn table(&self) -> PathBuf {
        self.0.join("CTTABL.csv")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

#[test]
fn top_level_cttri08_lists_and_saves_through_the_shared_workflow() {
    let fixture = Fixture::new();
    let table = fixture.table();
    fs::write(
        &table,
        "TCOD,TCLAVE,TDESCRI\nLI,R01,Income tax rate               5.0\n",
    )
    .unwrap();
    let table = table.to_string_lossy().into_owned();

    let nested_list = run(&["cttri01", "cttri08", "regimenes", "listar", &table]);
    let direct_list = run(&["cttri08", "regimenes", "listar", &table]);
    assert!(
        nested_list.status.success(),
        "{}",
        String::from_utf8_lossy(&nested_list.stderr)
    );
    assert!(
        direct_list.status.success(),
        "{}",
        String::from_utf8_lossy(&direct_list.stderr)
    );
    assert_eq!(direct_list.stdout, nested_list.stdout);
    let listed = csv::Reader::from_reader(direct_list.stdout.as_slice())
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].get(0), Some("01"));
    assert_eq!(listed[0].get(2), Some("5.0"));

    let nested_save = run(&[
        "cttri01",
        "cttri08",
        "regimenes",
        "guardar",
        "01",
        "7.5",
        &table,
    ]);
    let direct_save = run(&["cttri08", "regimenes", "guardar", "01", "7.5", &table]);
    assert!(
        nested_save.status.success(),
        "{}",
        String::from_utf8_lossy(&nested_save.stderr)
    );
    assert!(
        direct_save.status.success(),
        "{}",
        String::from_utf8_lossy(&direct_save.stderr)
    );
    assert_eq!(direct_save.stdout, nested_save.stdout);
    let mut saved = csv::Reader::from_reader(direct_save.stdout.as_slice());
    let headers = saved.headers().unwrap().clone();
    let description = headers
        .iter()
        .position(|header| header == "TDESCRI")
        .unwrap();
    let row = saved.records().next().unwrap().unwrap();
    assert!(row[description].ends_with("7.5"));
}
