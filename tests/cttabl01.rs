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
            std::env::temp_dir().join(format!("contable-cttabl01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTTABL01 fixture directory: {error}"),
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
fn cttabl01_lists_looks_up_and_maintains_a_table_through_the_legacy_route() {
    let dir = temp_dir();
    let source = dir.join("CTG.csv");
    let add_entry = dir.join("entry-add.csv");
    let modify_entry = dir.join("entry-modify.csv");
    let updated = dir.join("CTG-updated.csv");
    let modified = dir.join("CTG-modified.csv");
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,00,02,Subdiarios,2025-01-01,00:00:00\n",
        "false,00,26,Areas,2025-01-01,00:00:00\n",
        "false,02,02,Diario general,2025-01-01,00:00:00\n",
        "true,02,03,Deleted row,2025-01-01,00:00:00\n",
        "false,02,01,Compras,2025-01-01,00:00:00\n",
    );
    fs::write(&source, original).unwrap();

    let definitions = cli(&["cttabl01", "tablas", source.to_str().unwrap()]);
    assert_success(&definitions);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(definitions.stdout).unwrap(),
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
            "false,00,02,Subdiarios,2025-01-01,00:00:00\n",
            "false,00,26,Areas,2025-01-01,00:00:00\n",
        )
    );

    let listed = cli(&["cttabl01", "listar", source.to_str().unwrap(), "02"]);
    assert_success(&listed);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        concat!(
            "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
            "false,02,01,Compras,2025-01-01,00:00:00\n",
            "false,02,02,Diario general,2025-01-01,00:00:00\n",
        )
    );

    let consulted = cli(&[
        "cttabl01",
        "consultar",
        source.to_str().unwrap(),
        "02",
        "01",
    ]);
    assert_success(&consulted);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(
        String::from_utf8(consulted.stdout).unwrap(),
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,02,01,Compras,2025-01-01,00:00:00\n"
    );

    let add_entry_data = "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,02,03,Servicios,,\n";
    fs::write(&add_entry, add_entry_data).unwrap();
    let added = cli(&[
        "cttabl01",
        "agregar",
        source.to_str().unwrap(),
        "02",
        add_entry.to_str().unwrap(),
    ]);
    assert_success(&added);
    assert_eq!(fs::read_to_string(&source).unwrap(), original);
    assert_eq!(fs::read_to_string(&add_entry).unwrap(), add_entry_data);
    let added_bytes = added.stdout;
    let (headers, rows) = active_rows(&added_bytes);
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let added_row = rows
        .iter()
        .find(|row| row.get(index("TCOD")) == Some("02") && row.get(index("TCLAVE")) == Some("03"))
        .unwrap();
    assert_eq!(added_row.get(index("TDESCRI")), Some("Servicios"));
    assert_audit_fields(&headers, added_row);
    fs::write(&updated, &added_bytes).unwrap();

    let modify_entry_data =
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\nfalse,02,03,Servicios actualizados,,\n";
    fs::write(&modify_entry, modify_entry_data).unwrap();
    let updated_before_modify = fs::read(&updated).unwrap();
    let changed = cli(&[
        "cttabl01",
        "modificar",
        updated.to_str().unwrap(),
        "02",
        "03",
        modify_entry.to_str().unwrap(),
    ]);
    assert_success(&changed);
    assert_eq!(fs::read(&updated).unwrap(), updated_before_modify);
    assert_eq!(
        fs::read_to_string(&modify_entry).unwrap(),
        modify_entry_data
    );
    let changed_bytes = changed.stdout;
    let (headers, rows) = active_rows(&changed_bytes);
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let changed_row = rows
        .iter()
        .find(|row| row.get(index("TCOD")) == Some("02") && row.get(index("TCLAVE")) == Some("03"))
        .unwrap();
    assert_eq!(
        changed_row.get(index("TDESCRI")),
        Some("Servicios actualizados")
    );
    assert_audit_fields(&headers, changed_row);
    fs::write(&modified, &changed_bytes).unwrap();

    let deleted = cli(&[
        "cttabl01",
        "eliminar",
        modified.to_str().unwrap(),
        "02",
        "03",
    ]);
    assert_success(&deleted);
    assert_eq!(fs::read(&modified).unwrap(), changed_bytes);
    let (_, rows) = active_rows(&deleted.stdout);
    assert!(
        !rows
            .iter()
            .any(|row| row.get(1) == Some("02") && row.get(2) == Some("03"))
    );
    fs::remove_dir_all(dir).unwrap();
}
