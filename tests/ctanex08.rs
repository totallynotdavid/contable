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
            std::env::temp_dir().join(format!("contable-ctanex08-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create CTANEX08 fixture directory: {error}"),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn exports_native_annex_template() {
    let output = cli(&["ctanex08", "plantilla"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "type,code,name,reference,ruc,currency,status\n"
    );
}

#[test]
fn validates_and_imports_missing_annex_keys_without_changing_inputs() {
    let dir = temp_dir();
    let source = dir.join("source.csv");
    let current = dir.join("current.csv");
    let types = dir.join("types.csv");
    let output_dir = dir.join("loaded");
    fs::write(
        &source,
        concat!(
            "type,code,name,reference,ruc,currency,status,person_type\n",
            "C,0001,Reemplazo,,20100000002,MN,V,N\n",
            "C,0002,Nuevo,,20100000003,MN,V,J\n"
        ),
    )
    .unwrap();
    fs::write(
        &current,
        concat!(
            "type,code,name,reference,ruc,currency,status,legacy_note\n",
            "C,0001,Existente,,20100000001,MN,V,conservar\n"
        ),
    )
    .unwrap();
    fs::write(&types, "code,name\nC,CLIENTES\nP,PROVEEDORES\n").unwrap();
    let source_before = fs::read(&source).unwrap();
    let current_before = fs::read(&current).unwrap();

    let validation = cli(&[
        "ctanex08",
        "validar",
        source.to_str().unwrap(),
        current.to_str().unwrap(),
        types.to_str().unwrap(),
    ]);
    assert!(
        validation.status.success(),
        "{}",
        String::from_utf8_lossy(&validation.stderr)
    );
    assert_eq!(
        String::from_utf8(validation.stdout).unwrap(),
        "source_rows,annexes_added,already_present\n2,1,1\n"
    );
    assert!(!output_dir.exists());

    let imported = cli(&[
        "ctanex08",
        "importar",
        source.to_str().unwrap(),
        current.to_str().unwrap(),
        types.to_str().unwrap(),
        output_dir.to_str().unwrap(),
    ]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        "source_rows,annexes_added,already_present\n2,1,1\n"
    );
    assert_eq!(fs::read(&source).unwrap(), source_before);
    assert_eq!(fs::read(&current).unwrap(), current_before);
    assert_eq!(
        fs::read_to_string(output_dir.join("ANEXOS.csv")).unwrap(),
        concat!(
            "type,code,name,reference,ruc,currency,status,legacy_note,person_type\n",
            "C,0001,Existente,,20100000001,MN,V,conservar,\n",
            "C,0002,Nuevo,,20100000003,MN,V,,J\n"
        )
    );

    let repeated = cli(&[
        "ctanex08",
        "importar",
        source.to_str().unwrap(),
        current.to_str().unwrap(),
        types.to_str().unwrap(),
        output_dir.to_str().unwrap(),
    ]);
    assert!(!repeated.status.success());
    assert!(String::from_utf8_lossy(&repeated.stderr).contains("already exists"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_duplicate_source_keys_during_validation() {
    let dir = temp_dir();
    let source = dir.join("source.csv");
    let current = dir.join("current.csv");
    let types = dir.join("types.csv");
    fs::write(
        &source,
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,0001,Uno,,,,\n",
            "C,0001,Dos,,,,\n"
        ),
    )
    .unwrap();
    fs::write(&current, "type,code,name,reference,ruc,currency,status\n").unwrap();
    fs::write(&types, "code,name\nC,CLIENTES\n").unwrap();

    let output = cli(&[
        "ctanex08",
        "validar",
        source.to_str().unwrap(),
        current.to_str().unwrap(),
        types.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("duplicate annex C/0001"));
    fs::remove_dir_all(dir).unwrap();
}
