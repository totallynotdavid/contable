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
            std::env::temp_dir().join(format!("contable-ctcuen05-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTCUEN05 fixture directory: {error}"),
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

fn records(data: &[u8]) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect();
    (headers, rows)
}

fn assert_parameter(data: &[u8], key: &str, expected: [&str; 3]) {
    let (headers, rows) = records(data);
    let key_column = headers.iter().position(|header| header == "key").unwrap();
    let row = rows
        .iter()
        .find(|row| row.get(key_column) == Some(key))
        .unwrap_or_else(|| panic!("missing Table 58 key {key}"));
    for (name, value) in ["value", "rate_type", "description"]
        .into_iter()
        .zip(expected)
    {
        let column = headers.iter().position(|header| header == name).unwrap();
        assert_eq!(row.get(column), Some(value));
    }
}

#[test]
fn ctcuen05_maintains_table_58_through_the_legacy_route() {
    let directory = temp_dir();
    let legacy = directory.join("CTG.csv");
    let parameters = directory.join("parameters.csv");
    let added_parameters = directory.join("parameters-added.csv");
    let modified_parameters = directory.join("parameters-modified.csv");
    let original = concat!(
        "_deleted,TCOD,TCLAVE,TDESCRI\n",
        "false,58,CTA01,\"120101   M        Monetary account\"\n",
        "false,58,CTA02,\"120102   V        Dollar account\"\n",
        "false,58,SUB,\"56 FASB52 adjustments\"\n",
        "false,58,XGA,\"776101   M        Exchange gain\"\n",
        "false,58,XGP,\"676101   V        Exchange loss\"\n",
        "false,58,XMON,UZ\n",
        "true,58,CTA03,\"120103   M        Deleted account\"\n",
        "false,55,CTA04,\"120104   M        Other table\"\n",
    );
    fs::write(&legacy, original).unwrap();

    let created = cli(&["ctcuen05", "crear"]);
    assert_success(&created);
    assert_eq!(
        String::from_utf8(created.stdout).unwrap(),
        "key,value,rate_type,description\n"
    );

    let imported = cli(&["ctcuen05", "importar", legacy.to_str().unwrap()]);
    assert_success(&imported);
    assert_parameter(
        &imported.stdout,
        "CTA01",
        ["120101", "M", "Monetary account"],
    );
    assert_parameter(&imported.stdout, "CTA02", ["120102", "V", "Dollar account"]);
    assert_parameter(&imported.stdout, "SUB", ["56", "", "FASB52 adjustments"]);
    assert_parameter(&imported.stdout, "XGA", ["776101", "M", "Exchange gain"]);
    assert_parameter(&imported.stdout, "XGP", ["676101", "V", "Exchange loss"]);
    assert_parameter(&imported.stdout, "XMON", ["UZ", "", ""]);
    let (_, imported_rows) = records(&imported.stdout);
    assert_eq!(imported_rows.len(), 6);
    assert_eq!(fs::read_to_string(&legacy).unwrap(), original);
    fs::write(&parameters, &imported.stdout).unwrap();

    let listed = cli(&["ctcuen05", "listar", parameters.to_str().unwrap()]);
    assert_success(&listed);
    assert_eq!(listed.stdout, imported.stdout);
    let consulted = cli(&[
        "ctcuen05",
        "consultar",
        parameters.to_str().unwrap(),
        "CTA02",
    ]);
    assert_success(&consulted);
    assert_parameter(
        &consulted.stdout,
        "CTA02",
        ["120102", "V", "Dollar account"],
    );
    assert_eq!(records(&consulted.stdout).1.len(), 1);
    assert_eq!(fs::read(&parameters).unwrap(), imported.stdout);

    let added = cli(&[
        "ctcuen05",
        "agregar",
        parameters.to_str().unwrap(),
        "CTA03",
        "120103",
        "M",
        "New account",
    ]);
    assert_success(&added);
    assert_parameter(&added.stdout, "CTA03", ["120103", "M", "New account"]);
    assert_eq!(fs::read(&parameters).unwrap(), imported.stdout);
    fs::write(&added_parameters, &added.stdout).unwrap();

    let modified = cli(&[
        "ctcuen05",
        "modificar",
        added_parameters.to_str().unwrap(),
        "CTA03",
        "120104",
        "V",
        "Updated account",
    ]);
    assert_success(&modified);
    assert_parameter(
        &modified.stdout,
        "CTA03",
        ["120104", "V", "Updated account"],
    );
    assert_eq!(fs::read(&added_parameters).unwrap(), added.stdout);
    fs::write(&modified_parameters, &modified.stdout).unwrap();

    let duplicate = cli(&[
        "ctcuen05",
        "agregar",
        modified_parameters.to_str().unwrap(),
        "CTA01",
        "120199",
        "M",
        "Duplicate account",
    ]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already exists"));
    assert!(duplicate.stdout.is_empty());
    assert_eq!(fs::read(&modified_parameters).unwrap(), modified.stdout);

    let deleted = cli(&[
        "ctcuen05",
        "eliminar",
        modified_parameters.to_str().unwrap(),
        "CTA03",
    ]);
    assert_success(&deleted);
    assert!(
        !records(&deleted.stdout)
            .1
            .iter()
            .any(|row| row.get(0) == Some("CTA03"))
    );
    assert_parameter(
        &deleted.stdout,
        "CTA01",
        ["120101", "M", "Monetary account"],
    );
    assert_eq!(fs::read(&modified_parameters).unwrap(), modified.stdout);

    fs::remove_dir_all(directory).unwrap();
}
