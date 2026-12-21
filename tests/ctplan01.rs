use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctplan01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTPLAN01 fixture directory: {error}"),
        }
    }
}

fn assert_success(result: &std::process::Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn column(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
}

fn rows(path: &Path) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_path(path).unwrap();
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect();
    (headers, rows)
}

#[test]
fn ctplan01_lookup_actions_emit_code_and_name_matches() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    fs::write(
        &accounts,
        "code,name,type\n101,Caja principal,A\n102,Caja chica,A\n201,Banco,P\n",
    )
    .unwrap();
    let original = fs::read(&accounts).unwrap();

    for (operation, query, expected) in [
        ("consultar", "101", "code,name\n101,Caja principal\n"),
        (
            "buscar",
            "caja",
            "code,name\n101,Caja principal\n102,Caja chica\n",
        ),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctplan01", operation])
            .arg(&accounts)
            .arg(query)
            .output()
            .unwrap();
        assert_success(&result);
        assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    }

    assert_eq!(fs::read(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ctplan01_maintains_accounts_through_the_legacy_route() {
    let dir = temp_dir();
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let accounts_added = dir.join("accounts-added.csv");
    let accounts_modified = dir.join("accounts-modified.csv");
    let accounts_configured = dir.join("accounts-configured.csv");
    let accounts_deleted = dir.join("accounts-deleted.csv");
    let original = concat!(
        "code,name,type,requires_cost_center,registration_mode,debit_destination,credit_destination,status,legacy_note\n",
        "101,Caja,A,false,M,,,A,keep this field\n",
    );
    fs::write(&accounts, original).unwrap();
    fs::write(&journal, "account\n").unwrap();
    let original_journal = fs::read(&journal).unwrap();

    let added = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan01", "agregar"])
        .arg(&accounts)
        .args(["102", "Banco", "P"])
        .output()
        .unwrap();
    assert_success(&added);
    fs::write(&accounts_added, &added.stdout).unwrap();
    let (headers, added_rows) = rows(&accounts_added);
    assert_eq!(added_rows.len(), 2);
    assert_eq!(
        &added_rows[0][column(&headers, "legacy_note")],
        "keep this field"
    );
    assert_eq!(&added_rows[1][column(&headers, "code")], "102");
    assert_eq!(&added_rows[1][column(&headers, "name")], "Banco");
    assert_eq!(&added_rows[1][column(&headers, "type")], "P");
    assert_eq!(&added_rows[1][column(&headers, "status")], "V");

    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan01", "modificar"])
        .arg(&accounts_added)
        .arg(&journal)
        .args(["102", "Banco principal", "P"])
        .output()
        .unwrap();
    assert_success(&modified);
    fs::write(&accounts_modified, &modified.stdout).unwrap();
    let (headers, modified_rows) = rows(&accounts_modified);
    let modified_account = modified_rows
        .iter()
        .find(|row| &row[column(&headers, "code")] == "102")
        .unwrap();
    assert_eq!(
        &modified_account[column(&headers, "name")],
        "Banco principal"
    );
    assert_eq!(&modified_account[column(&headers, "type")], "P");

    let configured = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan01", "configurar"])
        .arg(&accounts_modified)
        .args(["101", "true", "M", "-", "-"])
        .output()
        .unwrap();
    assert_success(&configured);
    fs::write(&accounts_configured, &configured.stdout).unwrap();
    let (headers, configured_rows) = rows(&accounts_configured);
    let configured_account = configured_rows
        .iter()
        .find(|row| &row[column(&headers, "code")] == "101")
        .unwrap();
    assert_eq!(
        &configured_account[column(&headers, "requires_cost_center")],
        "true"
    );
    assert_eq!(
        &configured_account[column(&headers, "registration_mode")],
        "M"
    );
    assert_eq!(
        &configured_account[column(&headers, "legacy_note")],
        "keep this field"
    );

    let deleted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctplan01", "eliminar"])
        .arg(&accounts_configured)
        .arg(&journal)
        .arg("102")
        .output()
        .unwrap();
    assert_success(&deleted);
    fs::write(&accounts_deleted, &deleted.stdout).unwrap();
    let (headers, deleted_rows) = rows(&accounts_deleted);
    assert_eq!(deleted_rows.len(), 1);
    assert_eq!(&deleted_rows[0][column(&headers, "code")], "101");
    assert_eq!(
        &deleted_rows[0][column(&headers, "legacy_note")],
        "keep this field"
    );

    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    assert_eq!(fs::read(&journal).unwrap(), original_journal);
    fs::remove_dir_all(dir).unwrap();
}
