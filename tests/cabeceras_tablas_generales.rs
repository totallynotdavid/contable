use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const LEGACY_HEADER: &str = "_deleted,TCOD,TCLAVE,TLONGUI,TTIPO,TDESDET,TDATE,THORA\n";

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-cabeceras-tablas-generales-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args(["tablas-generales", "cabeceras"]);
    command
}

fn import(path: &Path) -> Output {
    command().arg("importar").arg(path).output().unwrap()
}

fn query(path: &Path, table_code: &str) -> Output {
    command()
        .arg("consultar")
        .arg(path)
        .arg(table_code)
        .output()
        .unwrap()
}

fn modify(path: &Path, table_code: &str, description: &str) -> Output {
    command()
        .arg("modificar-descripcion")
        .arg(path)
        .arg(table_code)
        .arg(description)
        .output()
        .unwrap()
}

fn successful_output(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn fails_with(output: Output, expected: &str) {
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn imports_queries_and_changes_descriptions_without_losing_metadata_or_order() {
    let directory = temp_dir();
    let legacy = directory.join("CTTABE.csv");
    let native = directory.join("headers.csv");
    let legacy_data = format!(
        "{LEGACY_HEADER}false,00,02,0,U,,20080111,04:07:\nfalse,00,03,2,P,Protected header,20080111,04:07:\ntrue,00,04,6,U,Deleted header,20080111,04:07:\n"
    );
    fs::write(&legacy, &legacy_data).unwrap();

    let imported = successful_output(import(&legacy));
    assert_eq!(
        imported,
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "02,,0,U,00,20080111,04:07:\n",
            "03,Protected header,2,P,00,20080111,04:07:\n"
        )
    );
    fs::write(&native, &imported).unwrap();

    assert_eq!(
        successful_output(query(&native, "03")),
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "03,Protected header,2,P,00,20080111,04:07:\n"
        )
    );

    assert_eq!(
        successful_output(modify(&native, "03", "Protected, updated")),
        concat!(
            "table_code,description,key_length,table_type,legacy_TCOD,legacy_TDATE,legacy_THORA\n",
            "02,,0,U,00,20080111,04:07:\n",
            "03,\"Protected, updated\",2,P,00,20080111,04:07:\n"
        )
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_unknown_and_duplicate_table_codes() {
    let directory = temp_dir();
    let legacy = directory.join("CTTABE.csv");
    let native = directory.join("headers.csv");
    let source = format!("{LEGACY_HEADER}false,00,02,1,U,First,20080111,04:07:\n");
    fs::write(&legacy, source).unwrap();
    fs::write(&native, successful_output(import(&legacy))).unwrap();

    fails_with(query(&native, "99"), "unknown general-table code 99");
    fails_with(
        modify(&native, "99", "Missing"),
        "unknown general-table code 99",
    );

    let duplicate = format!(
        "{LEGACY_HEADER}false,00,02,1,U,First,20080111,04:07:\nfalse,00,02,2,P,Second,20080111,04:07:\n"
    );
    fs::write(&legacy, duplicate).unwrap();
    fails_with(import(&legacy), "duplicate table code 02");

    fs::write(
        &native,
        concat!(
            "table_code,description,key_length,table_type\n",
            "02,First,1,U\n",
            "02,Second,2,P\n"
        ),
    )
    .unwrap();
    fails_with(query(&native, "02"), "duplicate table code 02");
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn rejects_malformed_rows_and_invalid_legacy_metadata() {
    let directory = temp_dir();
    let path = directory.join("CTTABE.csv");
    for (record, expected) in [
        (
            "false,00,02,one,U,Description,20080111,04:07:\n",
            "key length",
        ),
        (
            "false,00,02,1,X,Description,20080111,04:07:\n",
            "table type",
        ),
    ] {
        fs::write(&path, format!("{LEGACY_HEADER}{record}")).unwrap();
        fails_with(import(&path), expected);
    }

    let malformed = format!("{LEGACY_HEADER}false,00,02,1,U,Description,20080111\n");
    fs::write(&path, malformed).unwrap();
    fails_with(import(&path), "expected 8 columns");

    fs::write(
        &path,
        "table_code,description,key_length,table_type\n02,Description,1\n",
    )
    .unwrap();
    fails_with(query(&path, "02"), "expected 4 columns");
    fs::remove_dir_all(directory).unwrap();
}
