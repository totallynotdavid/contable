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
                std::env::temp_dir().join(format!("contable-ctfact01-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTFACT01 fixture: {error}"),
            }
        };
        Self(directory)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctfact01"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure(output: &Output, message: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(message),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
}

const HEADERS: &str = "year,index_00,index_01,index_02,index_03,index_04,index_05,index_06,index_07,index_08,index_09,index_10,index_11,index_12,created_by,created_on\n";
const INDEX_2025: &str = "2025,1,2,3,4,5,6,7,8,9,10,11,12,13,OPER,2025-03-31\n";
const INDEX_2026: &str = "2026,11,12,13,14,15,16,17,18,19,20,21,22,23,USER1,2026-04-30\n";

#[test]
fn ctfact01_imports_lists_and_queries_the_recovered_index_fields() {
    let fixture = Fixture::new();
    let legacy = fixture.path("CTFACT.csv");
    let native = fixture.path("inflation-indexes.csv");
    fs::write(
        &legacy,
        concat!(
            "FA_CAA,FA_C00,FA_C01,FA_C02,FA_C03,FA_C04,FA_C05,FA_C06,FA_C07,",
            "FA_C08,FA_C09,FA_C10,FA_C11,FA_C12,FA_USER,FA_FECREG,_deleted\n",
            "2025,1,2,3,4,5,6,7,8,9,10,11,12,13,OPER,20250331,false\n",
            "2024,0,0,0,0,0,0,0,0,0,0,0,0,0,OLD,20240101,true\n"
        ),
    )
    .unwrap();
    let legacy_before = fs::read(&legacy).unwrap();

    let imported = fixture.run(&["importar", legacy.to_str().unwrap()]);
    assert_success(&imported);
    fs::write(&native, &imported.stdout).unwrap();
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        format!("{HEADERS}{INDEX_2025}")
    );

    let listed = fixture.run(&["listar", native.to_str().unwrap()]);
    assert_success(&listed);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        format!("{HEADERS}{INDEX_2025}")
    );

    let selected = fixture.run(&["consultar", native.to_str().unwrap(), "2025"]);
    assert_success(&selected);
    assert_eq!(
        String::from_utf8(selected.stdout).unwrap(),
        format!("{HEADERS}{INDEX_2025}")
    );
    assert_eq!(fs::read(&legacy).unwrap(), legacy_before);
}

#[test]
fn ctfact01_creates_adds_modifies_and_removes_year_rows() {
    let fixture = Fixture::new();
    let native = fixture.path("inflation-indexes.csv");
    let first = fixture.path("first-entry.csv");
    let replacement = fixture.path("replacement-entry.csv");

    let created = fixture.run(&["crear"]);
    assert_success(&created);
    assert_eq!(created.stdout, HEADERS.as_bytes());
    fs::write(&native, &created.stdout).unwrap();

    fs::write(&first, format!("{HEADERS}{INDEX_2025}")).unwrap();
    let added = fixture.run(&["agregar", native.to_str().unwrap(), first.to_str().unwrap()]);
    assert_success(&added);
    fs::write(&native, &added.stdout).unwrap();
    assert_eq!(
        String::from_utf8(added.stdout).unwrap(),
        format!("{HEADERS}{INDEX_2025}")
    );

    fs::write(&replacement, format!("{HEADERS}{INDEX_2026}")).unwrap();
    let wrong_year = fixture.run(&[
        "modificar",
        native.to_str().unwrap(),
        "2025",
        replacement.to_str().unwrap(),
    ]);
    assert_failure(&wrong_year, "replacement year must match the selected year");

    let modified_entry = fixture.path("modified-entry.csv");
    fs::write(
        &modified_entry,
        format!("{HEADERS}2025,21,22,23,24,25,26,27,28,29,30,31,32,33,USER2,2025-05-31\n"),
    )
    .unwrap();
    let modified = fixture.run(&[
        "modificar",
        native.to_str().unwrap(),
        "2025",
        modified_entry.to_str().unwrap(),
    ]);
    assert_success(&modified);
    fs::write(&native, &modified.stdout).unwrap();
    assert_eq!(
        String::from_utf8(modified.stdout).unwrap(),
        format!("{HEADERS}2025,21,22,23,24,25,26,27,28,29,30,31,32,33,USER2,2025-05-31\n")
    );

    let removed = fixture.run(&["eliminar", native.to_str().unwrap(), "2025"]);
    assert_success(&removed);
    assert_eq!(String::from_utf8(removed.stdout).unwrap(), HEADERS);
}
