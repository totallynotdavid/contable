use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctback01-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str], paths: &[&std::path::Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args(args).args(paths);
    command.output().unwrap()
}

#[test]
fn restores_nested_dataset_files_and_refuses_to_overwrite() {
    let fixture = Fixture::new();
    let source = fixture.0.join("source");
    let backup = fixture.0.join("source.zip");
    let restored = fixture.0.join("restored");
    fs::create_dir(&source).unwrap();
    fs::create_dir(source.join("tables")).unwrap();
    fs::write(source.join("accounts.csv"), "code,name\n101,Caja\n").unwrap();
    fs::write(
        source.join("tables/general.csv"),
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,07,C,Clientes\n",
    )
    .unwrap();

    let created = run(&["ctback01", "crear"], &[&source, &backup]);
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );

    let output = run(&["ctback01", "restaurar"], &[&backup, &restored]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("restored 2 dataset files to {}\n", restored.display())
    );
    assert_eq!(
        fs::read_to_string(restored.join("accounts.csv")).unwrap(),
        "code,name\n101,Caja\n"
    );
    assert_eq!(
        fs::read_to_string(restored.join("tables/general.csv")).unwrap(),
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,07,C,Clientes\n"
    );
    assert!(!restored.join("contable-backup-manifest.csv").exists());

    let existing = fixture.0.join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("keep.txt"), "preserve\n").unwrap();
    let rejected = run(&["ctback01", "restaurar"], &[&backup, &existing]);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("already exists"));
    assert_eq!(
        fs::read_to_string(existing.join("keep.txt")).unwrap(),
        "preserve\n"
    );
}
