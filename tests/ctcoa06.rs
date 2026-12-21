use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADERS: [&str; 5] = [
    "X61NROREG",
    "X61NRORUC",
    "X61CINTER",
    "X61NOMBRE",
    "X61ESTADO",
];

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcoa06-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn supplier(id: &str, ruc: &str, name: &str) -> Vec<String> {
    [id, ruc, "", name, ""]
        .into_iter()
        .map(str::to_owned)
        .collect()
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

#[test]
fn public_ctcoa06_route_imports_and_maintains_x61_supplier_rows() {
    let directory = fixture_dir();
    let source = directory.join("X61COAPR-export.csv");
    let archive = directory.join("X61COAPR.csv");
    let entry = directory.join("entry.csv");
    let duplicate_entry = directory.join("duplicate-entry.csv");
    let modified_entry = directory.join("modified-entry.csv");
    let updated_archive = directory.join("X61COAPR-updated.csv");

    let initialized = cli(&["ctcoa06", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(
        String::from_utf8_lossy(&initialized.stdout).trim_end(),
        HEADERS.join(",")
    );

    let mut writer = csv::Writer::from_path(&source).unwrap();
    let mut export_headers = HEADERS.to_vec();
    export_headers.push("_deleted");
    writer.write_record(export_headers).unwrap();
    let mut active = supplier("1", "20123456789", "Proveedor Uno");
    active.push("false".to_owned());
    writer.write_record(active).unwrap();
    let mut deleted = supplier("8", "20987654321", "Proveedor Eliminado");
    deleted.push("true".to_owned());
    writer.write_record(deleted).unwrap();
    writer.flush().unwrap();
    let source_before = fs::read(&source).unwrap();
    let source_path = source.to_str().unwrap();

    let imported = cli(&["ctcoa06", "importar", source_path]);
    assert_success(&imported);
    assert!(String::from_utf8_lossy(&imported.stdout).contains("20123456789"));
    assert!(!String::from_utf8_lossy(&imported.stdout).contains("20987654321"));
    fs::write(&archive, &imported.stdout).unwrap();

    let listed = cli(&["ctcoa06", "listar", source_path]);
    assert_success(&listed);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("Proveedor Uno"));
    assert!(!String::from_utf8_lossy(&listed.stdout).contains("Proveedor Eliminado"));

    let consulted = cli(&["ctcoa06", "consultar", source_path, "1"]);
    assert_success(&consulted);
    assert!(String::from_utf8_lossy(&consulted.stdout).contains("1,20123456789,,Proveedor Uno,"));

    let searched = cli(&["ctcoa06", "listar", source_path, "proveedor uno"]);
    assert_success(&searched);
    assert_eq!(String::from_utf8_lossy(&searched.stdout).lines().count(), 2);

    let mut entry_writer = csv::Writer::from_path(&entry).unwrap();
    entry_writer.write_record(HEADERS).unwrap();
    entry_writer
        .write_record(supplier("", "20678901234", "Proveedor Dos"))
        .unwrap();
    entry_writer.flush().unwrap();
    let entry_before = fs::read(&entry).unwrap();

    let added = cli(&["ctcoa06", "agregar", source_path, entry.to_str().unwrap()]);
    assert_success(&added);
    assert!(String::from_utf8_lossy(&added.stdout).contains("9,20678901234,,Proveedor Dos,"));
    fs::write(&archive, &added.stdout).unwrap();
    let archive_before = fs::read(&archive).unwrap();

    let mut duplicate_writer = csv::Writer::from_path(&duplicate_entry).unwrap();
    duplicate_writer.write_record(HEADERS).unwrap();
    duplicate_writer
        .write_record(supplier("", "20678901234", "Proveedor Duplicado"))
        .unwrap();
    duplicate_writer.flush().unwrap();
    let duplicate_entry_before = fs::read(&duplicate_entry).unwrap();
    let duplicate = cli(&[
        "ctcoa06",
        "agregar",
        archive.to_str().unwrap(),
        duplicate_entry.to_str().unwrap(),
    ]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("X61NRORUC already exists"));
    assert_eq!(fs::read(&archive).unwrap(), archive_before);
    assert_eq!(fs::read(&duplicate_entry).unwrap(), duplicate_entry_before);

    let mut modified_writer = csv::Writer::from_path(&modified_entry).unwrap();
    modified_writer.write_record(HEADERS).unwrap();
    modified_writer
        .write_record(supplier("9", "20678901234", "Proveedor Actualizado"))
        .unwrap();
    modified_writer.flush().unwrap();
    let modified_entry_before = fs::read(&modified_entry).unwrap();
    let modified = cli(&[
        "ctcoa06",
        "modificar",
        archive.to_str().unwrap(),
        "9",
        modified_entry.to_str().unwrap(),
    ]);
    assert_success(&modified);
    assert!(
        String::from_utf8_lossy(&modified.stdout).contains("9,20678901234,,Proveedor Actualizado,")
    );
    assert_eq!(fs::read(&archive).unwrap(), archive_before);
    assert_eq!(fs::read(&modified_entry).unwrap(), modified_entry_before);
    fs::write(&updated_archive, &modified.stdout).unwrap();
    let updated_archive_before = fs::read(&updated_archive).unwrap();

    let deleted = cli(&[
        "ctcoa06",
        "eliminar",
        updated_archive.to_str().unwrap(),
        "1",
    ]);
    assert_success(&deleted);
    assert!(!String::from_utf8_lossy(&deleted.stdout).contains("Proveedor Uno"));
    assert!(String::from_utf8_lossy(&deleted.stdout).contains("Proveedor Actualizado"));
    assert_eq!(fs::read(&source).unwrap(), source_before);
    assert_eq!(fs::read(&entry).unwrap(), entry_before);
    assert_eq!(fs::read(&updated_archive).unwrap(), updated_archive_before);

    fs::remove_dir_all(directory).unwrap();
}
