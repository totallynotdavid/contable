use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("contable-cttabe01-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTTABE01 fixture directory: {error}"),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn csv_rows(path: &Path) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_path(path).unwrap();
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    (headers, rows)
}

fn value<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, column: &str) -> &'a str {
    let index = headers
        .iter()
        .position(|header| header == column)
        .unwrap_or_else(|| panic!("missing CSV column {column}"));
    row.get(index).unwrap()
}

fn has_audit_shape(date: &str, time: &str) {
    assert_eq!(date.len(), 10, "unexpected ISO audit date {date}");
    assert_eq!(&date[4..5], "-");
    assert_eq!(&date[7..8], "-");
    assert_eq!(time.len(), 8, "unexpected 24-hour audit time {time}");
    assert_eq!(&time[2..3], ":");
    assert_eq!(&time[5..6], ":");
}

#[test]
fn cttabe01_routes_header_maintenance_and_paired_table_creation_and_deletion() {
    let directory = temp_dir();
    let legacy_headers = directory.join("CTTABE.csv");
    let headers = directory.join("table-headers.csv");
    let modified_headers = directory.join("modified-headers.csv");
    let general_table = directory.join("CTG.csv");
    let created = directory.join("created-table");
    let existing_name = directory.join("existing-name-table");
    let deleted = directory.join("deleted-table");
    let legacy_data = concat!(
        "_deleted,TCOD,TCLAVE,TLONGUI,TTIPO,TDESDET,TDATE,THORA\n",
        "false,00,02,1,U,Initial header,20080111,04:07:08\n",
        "false,00,03,2,P,Protected header,20080111,04:07:08\n",
        "true,00,04,6,U,Deleted header,20080111,04:07:08\n",
    );
    fs::write(&legacy_headers, legacy_data).unwrap();

    let imported = successful(cli(&[
        "cttabe01",
        "importar",
        legacy_headers.to_str().unwrap(),
    ]));
    assert_eq!(
        imported,
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "02,Initial header,1,U,00,20080111,04:07:08\n",
            "03,Protected header,2,P,00,20080111,04:07:08\n",
        )
    );
    assert_eq!(fs::read_to_string(&legacy_headers).unwrap(), legacy_data);
    fs::write(&headers, &imported).unwrap();
    let imported_headers = fs::read(&headers).unwrap();

    assert_eq!(
        successful(cli(&[
            "cttabe01",
            "consultar",
            headers.to_str().unwrap(),
            "03"
        ])),
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "03,Protected header,2,P,00,20080111,04:07:08\n",
        )
    );
    assert_eq!(fs::read(&headers).unwrap(), imported_headers);
    let changed = successful(cli(&[
        "cttabe01",
        "modificar-descripcion",
        headers.to_str().unwrap(),
        "02",
        "Journal header",
    ]));
    assert_eq!(
        changed,
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "02,Journal header,1,U,00,20080111,04:07:08\n",
            "03,Protected header,2,P,00,20080111,04:07:08\n",
        )
    );
    assert_eq!(fs::read(&headers).unwrap(), imported_headers);
    fs::write(&modified_headers, &changed).unwrap();

    let general_data = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI,TDATE,THORA\n",
        "false,00,02,Subjournals,2025-01-01,00:00:00\n",
        "false,00,26,Areas,2025-01-01,00:00:00\n",
        "false,00,98,Existing table name,2025-01-01,00:00:00\n",
        "false,02,97,Existing user row,2025-01-01,00:00:00\n",
    );
    fs::write(&general_table, general_data).unwrap();
    let source_headers = fs::read(&modified_headers).unwrap();

    successful(cli(&[
        "cttabe01",
        "crear",
        modified_headers.to_str().unwrap(),
        general_table.to_str().unwrap(),
        "97",
        "New table",
        "4",
        "U",
        "New table description",
        created.to_str().unwrap(),
    ]));
    assert_eq!(fs::read(&modified_headers).unwrap(), source_headers);
    assert_eq!(fs::read_to_string(&general_table).unwrap(), general_data);

    let created_headers_path = created.join("table-headers.csv");
    let created_general_path = created.join("CTG.csv");
    let (header_columns, header_rows) = csv_rows(&created_headers_path);
    let new_header = header_rows
        .iter()
        .find(|row| value(&header_columns, row, "table_code") == "97")
        .unwrap();
    assert_eq!(
        value(&header_columns, new_header, "description"),
        "New table description"
    );
    assert_eq!(value(&header_columns, new_header, "key_length"), "4");
    assert_eq!(value(&header_columns, new_header, "table_type"), "U");
    assert_eq!(value(&header_columns, new_header, "legacy_TCOD"), "00");
    has_audit_shape(
        value(&header_columns, new_header, "legacy_TDATE"),
        value(&header_columns, new_header, "legacy_THORA"),
    );

    let (ctg_columns, ctg_rows) = csv_rows(&created_general_path);
    let new_definition = ctg_rows
        .iter()
        .find(|row| {
            value(&ctg_columns, row, "TCOD") == "00" && value(&ctg_columns, row, "TCLAVE") == "97"
        })
        .unwrap();
    assert_eq!(value(&ctg_columns, new_definition, "TDESCRI"), "New table");
    assert_eq!(value(&ctg_columns, new_definition, "_deleted"), "false");
    has_audit_shape(
        value(&ctg_columns, new_definition, "TDATE"),
        value(&ctg_columns, new_definition, "THORA"),
    );
    assert!(ctg_rows.iter().any(|row| {
        value(&ctg_columns, row, "TCOD") == "02"
            && value(&ctg_columns, row, "TCLAVE") == "97"
            && value(&ctg_columns, row, "TDESCRI") == "Existing user row"
    }));

    successful(cli(&[
        "cttabe01",
        "crear",
        modified_headers.to_str().unwrap(),
        general_table.to_str().unwrap(),
        "98",
        "-",
        "0",
        "P",
        "Header for existing Table 00 row",
        existing_name.to_str().unwrap(),
    ]));
    assert_eq!(fs::read(&modified_headers).unwrap(), source_headers);
    assert_eq!(fs::read_to_string(&general_table).unwrap(), general_data);
    let existing_name_general = fs::read(existing_name.join("CTG.csv")).unwrap();
    assert_eq!(existing_name_general, general_data.as_bytes());
    let (existing_name_columns, existing_name_rows) =
        csv_rows(&existing_name.join("table-headers.csv"));
    assert!(existing_name_rows.iter().any(|row| {
        value(&existing_name_columns, row, "table_code") == "98"
            && value(&existing_name_columns, row, "description")
                == "Header for existing Table 00 row"
    }));

    let created_headers = fs::read(&created_headers_path).unwrap();
    let created_general = fs::read(&created_general_path).unwrap();
    successful(cli(&[
        "cttabe01",
        "eliminar",
        created_headers_path.to_str().unwrap(),
        created_general_path.to_str().unwrap(),
        "97",
        deleted.to_str().unwrap(),
    ]));
    assert_eq!(fs::read(&created_headers_path).unwrap(), created_headers);
    assert_eq!(fs::read(&created_general_path).unwrap(), created_general);

    let (deleted_header_columns, deleted_header_rows) =
        csv_rows(&deleted.join("table-headers.csv"));
    assert!(deleted_header_rows.iter().all(|row| value(
        &deleted_header_columns,
        row,
        "table_code"
    ) != "97"));
    let (deleted_ctg_columns, deleted_ctg_rows) = csv_rows(&deleted.join("CTG.csv"));
    assert!(deleted_ctg_rows.iter().all(|row| {
        value(&deleted_ctg_columns, row, "TCOD") != "00"
            || value(&deleted_ctg_columns, row, "TCLAVE") != "97"
    }));
    assert!(deleted_ctg_rows.iter().any(|row| {
        value(&deleted_ctg_columns, row, "TCOD") == "02"
            && value(&deleted_ctg_columns, row, "TCLAVE") == "97"
            && value(&deleted_ctg_columns, row, "TDESCRI") == "Existing user row"
    }));
    assert!(deleted_ctg_rows.iter().any(|row| {
        value(&deleted_ctg_columns, row, "TCOD") == "00"
            && value(&deleted_ctg_columns, row, "TCLAVE") == "98"
            && value(&deleted_ctg_columns, row, "TDESCRI") == "Existing table name"
    }));

    fs::remove_dir_all(directory).unwrap();
}
