use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctplex01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLEX01 fixture directory: {error}"),
        }
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn rows(bytes: &[u8]) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(bytes);
    let headers = reader.headers().unwrap().clone();
    let records = reader.records().map(Result::unwrap).collect();
    (headers, records)
}

fn run_path_args(verb: &str, path: &std::path::Path, rest: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.arg("ctplex01").arg(verb).arg(path).args(rest);
    command.output().unwrap()
}

#[test]
fn ctplex01_imports_and_maintains_the_external_chart_through_legacy_route() {
    let dir = temp_dir();
    let legacy = dir.join("external-export.csv");
    let accounts = dir.join("external-accounts.csv");
    let original_legacy = concat!(
        "_deleted,EX_CUENTA,EX_DESCRI,EX_VTIPCTA,legacy_note\n",
        "false,1000,Caja exterior,A,keep-cash\n",
        "false,2000,Banco exterior,B,keep-bank\n",
        "true,3000,Deleted account,C,skip-me\n",
    );
    fs::write(&legacy, original_legacy).unwrap();

    let created = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplex01", "crear"])
        .output()
        .unwrap();
    assert_success(&created);
    assert_eq!(created.stdout, b"code,description,account_type\n");

    let imported = run_path_args("importar", &legacy, &[]);
    assert_success(&imported);
    let (headers, imported_rows) = rows(&imported.stdout);
    assert_eq!(
        headers,
        csv::StringRecord::from(vec!["code", "description", "account_type"])
    );
    assert_eq!(imported_rows.len(), 2);
    assert_eq!(imported_rows[0].get(0), Some("1000"));
    assert_eq!(imported_rows[0].get(1), Some("Caja exterior"));
    assert_eq!(imported_rows[0].get(2), Some("A"));
    assert_eq!(imported_rows[1].get(0), Some("2000"));
    fs::write(&accounts, &imported.stdout).unwrap();
    let original_accounts = fs::read(&accounts).unwrap();

    let listed = run_path_args("listar", &accounts, &["EXTERIOR"]);
    assert_success(&listed);
    let (_, listed_rows) = rows(&listed.stdout);
    assert_eq!(listed_rows.len(), 2);
    assert_eq!(listed_rows[0].get(0), Some("1000"));
    assert_eq!(listed_rows[1].get(0), Some("2000"));

    let consulted = run_path_args("consultar", &accounts, &["2000"]);
    assert_success(&consulted);
    let (_, consulted_rows) = rows(&consulted.stdout);
    assert_eq!(consulted_rows.len(), 1);
    assert_eq!(consulted_rows[0].get(0), Some("2000"));
    assert_eq!(consulted_rows[0].get(1), Some("Banco exterior"));
    assert_eq!(consulted_rows[0].get(2), Some("B"));

    let added = run_path_args("agregar", &accounts, &["1500", "Inversiones", "C"]);
    assert_success(&added);
    let (_, added_rows) = rows(&added.stdout);
    assert_eq!(added_rows.len(), 3);
    assert_eq!(added_rows[1].get(0), Some("1500"));
    assert_eq!(added_rows[1].get(1), Some("Inversiones"));
    assert_eq!(added_rows[1].get(2), Some("C"));

    let added_path = dir.join("external-accounts-added.csv");
    fs::write(&added_path, &added.stdout).unwrap();
    let modified = run_path_args(
        "modificar",
        &added_path,
        &["1500", "Valores extranjeros", "A"],
    );
    assert_success(&modified);
    let (_, modified_rows) = rows(&modified.stdout);
    assert_eq!(modified_rows.len(), 3);
    assert_eq!(modified_rows[1].get(1), Some("Valores extranjeros"));
    assert_eq!(modified_rows[1].get(2), Some("A"));

    let modified_path = dir.join("external-accounts-modified.csv");
    fs::write(&modified_path, &modified.stdout).unwrap();
    let deleted = run_path_args("eliminar", &modified_path, &["1500"]);
    assert_success(&deleted);
    let (_, deleted_rows) = rows(&deleted.stdout);
    assert_eq!(deleted_rows.len(), 2);
    assert_eq!(deleted_rows[0].get(0), Some("1000"));
    assert_eq!(deleted_rows[1].get(0), Some("2000"));

    let duplicate = run_path_args("agregar", &accounts, &["1000", "Duplicate", "A"]);
    assert!(!duplicate.status.success());
    assert!(duplicate.stdout.is_empty());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate external account"));

    assert_eq!(fs::read_to_string(&legacy).unwrap(), original_legacy);
    assert_eq!(fs::read(&accounts).unwrap(), original_accounts);
    fs::remove_dir_all(dir).unwrap();
}
