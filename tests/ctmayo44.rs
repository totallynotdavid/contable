use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-ctmayo44-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmayo44"])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn field_configuration_commands_emit_copy_on_write_csv() {
    let dir = temp_dir();
    let available = run(&["disponibles"]);
    assert!(available.status.success());
    let mut catalog = csv::Reader::from_reader(available.stdout.as_slice());
    assert_eq!(catalog.headers().unwrap().get(0), Some("field"));
    assert_eq!(catalog.headers().unwrap().get(1), Some("label"));
    assert_eq!(catalog.records().count(), 9);

    let template = run(&["plantilla"]);
    assert!(
        template.status.success(),
        "{}",
        String::from_utf8_lossy(&template.stderr)
    );
    fs::write(dir.join("fields.csv"), &template.stdout).unwrap();
    let original = fs::read(dir.join("fields.csv")).unwrap();

    let removed = run(&[
        "quitar",
        dir.join("fields.csv").to_str().unwrap(),
        "account_name",
    ]);
    assert!(removed.status.success());
    fs::write(dir.join("reduced.csv"), &removed.stdout).unwrap();

    let added = run(&[
        "agregar",
        dir.join("reduced.csv").to_str().unwrap(),
        "account_name",
    ]);
    assert!(added.status.success());
    fs::write(dir.join("restored.csv"), &added.stdout).unwrap();

    let moved = run(&[
        "mover",
        dir.join("restored.csv").to_str().unwrap(),
        "memo",
        "1",
    ]);
    assert!(moved.status.success());
    let mut reader = csv::Reader::from_reader(moved.stdout.as_slice());
    let fields = reader
        .records()
        .map(Result::unwrap)
        .map(|row| row.get(1).unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(fields[0], "memo");
    assert_eq!(fs::read(dir.join("fields.csv")).unwrap(), original);

    let invalid = run(&[
        "agregar",
        dir.join("fields.csv").to_str().unwrap(),
        "account",
    ]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("already selected"));
    assert_eq!(fs::read(dir.join("fields.csv")).unwrap(), original);
}
