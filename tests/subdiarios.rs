use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-subdiarios-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn imports_active_table_02_rows_as_a_sorted_native_catalog() {
    let directory = temp_dir();
    let legacy = directory.join("CTG.csv");
    fs::write(
        &legacy,
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI\n",
            "false,02,A1,Other book\n",
            "false,06,01,Invoice\n",
            "false,02,01,General book\n",
            "true,02,02,Deleted book\n",
        ),
    )
    .unwrap();
    let imported = cli(&["subdiarios", "importar", legacy.to_str().unwrap()]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        "code,name\n01,General book\nA1,Other book\n"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn maintains_subjournals_and_protects_system_codes_and_references() {
    let directory = temp_dir();
    let catalog = directory.join("subjournals.csv");
    let journal = directory.join("journal.csv");
    let numbering = directory.join("numbering.csv");
    fs::write(&catalog, "code,name\n01,General\n").unwrap();
    fs::write(&journal, "date,subjournal,voucher\n").unwrap();
    fs::write(&numbering, "month,subjournal,last_number\n").unwrap();

    let added = cli(&[
        "subdiarios",
        "agregar",
        catalog.to_str().unwrap(),
        "A1",
        "Other book",
    ]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    fs::write(&catalog, &added.stdout).unwrap();
    assert_eq!(
        fs::read_to_string(&catalog).unwrap(),
        "code,name\n01,General\nA1,Other book\n"
    );

    let modified = cli(&[
        "subdiarios",
        "modificar",
        catalog.to_str().unwrap(),
        "A1",
        "Updated book",
    ]);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    fs::write(&catalog, &modified.stdout).unwrap();
    let listed = cli(&["subdiarios", "listar", catalog.to_str().unwrap(), "updated"]);
    assert!(listed.status.success());
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        "code,name\nA1,Updated book\n"
    );

    let reserved = cli(&[
        "subdiarios",
        "agregar",
        catalog.to_str().unwrap(),
        "99",
        "Closing entry",
    ]);
    assert!(!reserved.status.success());
    assert!(String::from_utf8_lossy(&reserved.stderr).contains("reserved by the system"));
    let edit_reserved = cli(&[
        "subdiarios",
        "modificar",
        catalog.to_str().unwrap(),
        "00",
        "Opening entry",
    ]);
    assert!(!edit_reserved.status.success());
    let reserved_catalog = directory.join("reserved-subjournals.csv");
    fs::write(&reserved_catalog, "code,name\n00,Opening entry\n").unwrap();
    let delete_reserved = cli(&[
        "subdiarios",
        "eliminar",
        reserved_catalog.to_str().unwrap(),
        journal.to_str().unwrap(),
        numbering.to_str().unwrap(),
        "00",
    ]);
    assert!(!delete_reserved.status.success());

    fs::write(&journal, "date,subjournal,voucher\n2025-01-01,A1,000001\n").unwrap();
    let in_use = cli(&[
        "subdiarios",
        "eliminar",
        catalog.to_str().unwrap(),
        journal.to_str().unwrap(),
        numbering.to_str().unwrap(),
        "A1",
    ]);
    assert!(!in_use.status.success());
    assert!(String::from_utf8_lossy(&in_use.stderr).contains("used by the journal"));

    fs::write(&journal, "date,subjournal,voucher\n").unwrap();
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2025-01,A1,0001\n",
    )
    .unwrap();
    let numbered = cli(&[
        "subdiarios",
        "eliminar",
        catalog.to_str().unwrap(),
        journal.to_str().unwrap(),
        numbering.to_str().unwrap(),
        "A1",
    ]);
    assert!(!numbered.status.success());
    assert!(String::from_utf8_lossy(&numbered.stderr).contains("used by voucher numbering"));

    fs::remove_dir_all(directory).unwrap();
}
