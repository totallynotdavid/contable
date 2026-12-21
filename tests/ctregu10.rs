use std::{
    fs,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-ctregu10-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTREGU10 fixture directory: {error}"),
        }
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

fn active_rows(data: &[u8]) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let deleted = headers.iter().position(|header| header == "_deleted");
    let rows = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| deleted.is_none_or(|index| row.get(index) != Some("true")))
        .collect();
    (headers, rows)
}

fn value<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, column: &str) -> &'a str {
    let index = headers
        .iter()
        .position(|header| header == column)
        .unwrap_or_else(|| panic!("missing CSV column {column}"));
    row.get(index).unwrap()
}

fn assert_audit_fields(headers: &csv::StringRecord, row: &csv::StringRecord) {
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let date = row.get(column("TDATE")).unwrap();
    let time = row.get(column("THORA")).unwrap();
    assert_eq!(date.len(), 10);
    assert!(date.bytes().enumerate().all(|(index, byte)| {
        if matches!(index, 4 | 7) {
            byte == b'-'
        } else {
            byte.is_ascii_digit()
        }
    }));
    assert_eq!(time.len(), 8);
    assert!(time.bytes().enumerate().all(|(index, byte)| {
        if matches!(index, 2 | 5) {
            byte == b':'
        } else {
            byte.is_ascii_digit()
        }
    }));
}

#[test]
fn ctregu10_maintains_table_55_through_the_legacy_route() {
    let directory = temp_dir();
    let source = directory.join("CTG.csv");
    let add_entry = directory.join("account-add.csv");
    let modify_entry = directory.join("account-modify.csv");
    let wrong_table_entry = directory.join("wrong-table-entry.csv");
    let added_path = directory.join("CTG-added.csv");
    let modified_path = directory.join("CTG-modified.csv");
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,00,02,Subjournals,2025-01-01,00:00:00\n",
        "false,00,55,Exchange difference accounts,2025-01-01,00:00:00\n",
        "false,55,CTA02,US adjustment,2025-01-01,00:00:00\n",
        "true,55,CTA04,Deleted adjustment,2025-01-01,00:00:00\n",
        "false,55,CTA01,Local adjustment,2025-01-01,00:00:00\n",
        "false,02,CTA03,Same code in another table,2025-01-01,00:00:00\n",
    );
    fs::write(&source, original).unwrap();

    let listed = cli(&["ctregu10", "listar", source.to_str().unwrap()]);
    assert_success(&listed);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
            "false,55,CTA01,Local adjustment,2025-01-01,00:00:00\n",
            "false,55,CTA02,US adjustment,2025-01-01,00:00:00\n",
        )
    );

    let consulted = cli(&["ctregu10", "consultar", source.to_str().unwrap(), "CTA02"]);
    assert_success(&consulted);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(consulted.stdout).unwrap(),
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,55,CTA02,US adjustment,2025-01-01,00:00:00\n"
    );

    let add_entry_data =
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,55,CTA03,New adjustment,,\n";
    fs::write(&add_entry, add_entry_data).unwrap();
    let added = cli(&[
        "ctregu10",
        "agregar",
        source.to_str().unwrap(),
        add_entry.to_str().unwrap(),
    ]);
    assert_success(&added);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(fs::read_to_string(&add_entry).unwrap(), add_entry_data);
    let (headers, rows) = active_rows(&added.stdout);
    let added_row = rows
        .iter()
        .find(|row| {
            value(&headers, row, "TCOD") == "55" && value(&headers, row, "TCLAVE") == "CTA03"
        })
        .unwrap();
    assert_eq!(value(&headers, added_row, "TDESCRI"), "New adjustment");
    assert_audit_fields(&headers, added_row);
    fs::write(&added_path, &added.stdout).unwrap();

    let modify_entry_data =
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,55,CTA03,Updated adjustment,,\n";
    fs::write(&modify_entry, modify_entry_data).unwrap();
    let added_source = fs::read(&added_path).unwrap();
    let modified = cli(&[
        "ctregu10",
        "modificar",
        added_path.to_str().unwrap(),
        "CTA03",
        modify_entry.to_str().unwrap(),
    ]);
    assert_success(&modified);
    assert_eq!(fs::read(&added_path).unwrap(), added_source);
    assert_eq!(
        fs::read_to_string(&modify_entry).unwrap(),
        modify_entry_data
    );
    let (headers, rows) = active_rows(&modified.stdout);
    let changed_row = rows
        .iter()
        .find(|row| {
            value(&headers, row, "TCOD") == "55" && value(&headers, row, "TCLAVE") == "CTA03"
        })
        .unwrap();
    assert_eq!(
        value(&headers, changed_row, "TDESCRI"),
        "Updated adjustment"
    );
    assert_audit_fields(&headers, changed_row);
    fs::write(&modified_path, &modified.stdout).unwrap();

    let wrong_table_data =
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,02,CTA05,Not an adjustment,,\n";
    fs::write(&wrong_table_entry, wrong_table_data).unwrap();
    let rejected = cli(&[
        "ctregu10",
        "agregar",
        source.to_str().unwrap(),
        wrong_table_entry.to_str().unwrap(),
    ]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("entry TCOD must be 55"));
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        fs::read_to_string(&wrong_table_entry).unwrap(),
        wrong_table_data
    );

    let modified_source = fs::read(&modified_path).unwrap();
    let deleted = cli(&[
        "ctregu10",
        "eliminar",
        modified_path.to_str().unwrap(),
        "CTA03",
    ]);
    assert_success(&deleted);
    assert_eq!(fs::read(&modified_path).unwrap(), modified_source);
    let (_, rows) = active_rows(&deleted.stdout);
    assert!(!rows.iter().any(|row| {
        value(&headers, row, "TCOD") == "55" && value(&headers, row, "TCLAVE") == "CTA03"
    }));
    assert!(rows.iter().any(|row| {
        value(&headers, row, "TCOD") == "02"
            && value(&headers, row, "TCLAVE") == "CTA03"
            && value(&headers, row, "TDESCRI") == "Same code in another table"
    }));

    fs::remove_dir_all(directory).unwrap();
}
