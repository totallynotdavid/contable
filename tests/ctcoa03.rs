use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADERS: [&str; 20] = [
    "X68NROREG",
    "X68IDENT",
    "X68PERIODO",
    "X68FECHA",
    "X68TIPO",
    "X68SERIE",
    "X68NUMERO",
    "X68BASE",
    "X68IGV",
    "X68CODIGO",
    "X68FLAGMON",
    "X68NORDEN",
    "X68TIPORI",
    "X68SERORI",
    "X68NUMORI",
    "X68FECORI",
    "X68ESTADO",
    "X68TIPDOC",
    "X68SUBDIA",
    "X68COMPRO",
];

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctcoa03-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn credit_note(id: &str, provider: &str, base: &str, original_number: &str) -> Vec<String> {
    [
        id,
        provider,
        "202502",
        "20250210",
        "07",
        "F002",
        "000002",
        base,
        "4.50",
        "001",
        "M",
        "000001",
        "01",
        "F001",
        original_number,
        "20250115",
        "P",
        "07",
        "08",
        "000002",
    ]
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn public_ctcoa03_route_imports_and_maintains_x68_credit_note_rows() {
    let directory = fixture_dir();
    let source = directory.join("X68CPCOA-export.csv");
    let entry = directory.join("entry.csv");
    let modified_entry = directory.join("modified-entry.csv");
    let archive = directory.join("X68CPCOA.csv");
    let updated_archive = directory.join("X68CPCOA-updated.csv");

    let initialized = cli(&["ctcoa03", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(stdout(&initialized), format!("{}\n", HEADERS.join(",")));

    let mut source_writer = csv::Writer::from_path(&source).unwrap();
    let mut import_headers = HEADERS.to_vec();
    import_headers.push("_deleted");
    source_writer.write_record(import_headers).unwrap();
    let mut active = credit_note("1", "P001", "25.00", "000001");
    active.push("false".to_owned());
    source_writer.write_record(active).unwrap();
    let mut deleted = credit_note("8", "P008", "80.00", "000008");
    deleted.push("true".to_owned());
    source_writer.write_record(deleted).unwrap();
    source_writer.flush().unwrap();
    let source_before = fs::read(&source).unwrap();
    let source_path = source.to_str().unwrap();

    let imported = cli(&["ctcoa03", "importar", source_path]);
    assert_success(&imported);
    assert!(!stdout(&imported).contains("P008"));
    let imported_path = archive.to_str().unwrap();
    fs::write(&archive, stdout(&imported)).unwrap();

    let listed = cli(&["ctcoa03", "listar", source_path]);
    assert_success(&listed);
    assert!(stdout(&listed).contains("P001"));
    assert!(!stdout(&listed).contains("P008"));

    let consulted = cli(&["ctcoa03", "consultar", source_path, "1"]);
    assert_success(&consulted);
    assert!(stdout(&consulted).contains("1,P001,202502"));
    assert!(stdout(&consulted).contains("01,F001,000001,20250115"));

    let searched = cli(&["ctcoa03", "listar", source_path, "p001"]);
    assert_success(&searched);
    assert_eq!(stdout(&searched).lines().count(), 2);
    assert!(!stdout(&searched).contains("P008"));

    let mut entry_writer = csv::Writer::from_path(&entry).unwrap();
    entry_writer.write_record(HEADERS).unwrap();
    entry_writer
        .write_record(credit_note("", "P009", "50.00", "000009"))
        .unwrap();
    entry_writer.flush().unwrap();
    let added = cli(&["ctcoa03", "agregar", source_path, entry.to_str().unwrap()]);
    assert_success(&added);
    assert!(stdout(&added).contains("9,P009,202502"));
    fs::write(&archive, stdout(&added)).unwrap();
    let archive_before = fs::read(&archive).unwrap();

    let mut modified_writer = csv::Writer::from_path(&modified_entry).unwrap();
    modified_writer.write_record(HEADERS).unwrap();
    modified_writer
        .write_record(credit_note("9", "P009", "55.00", "000009"))
        .unwrap();
    modified_writer.flush().unwrap();
    let modified = cli(&[
        "ctcoa03",
        "modificar",
        imported_path,
        "9",
        modified_entry.to_str().unwrap(),
    ]);
    assert_success(&modified);
    assert!(stdout(&modified).contains("9,P009,202502,20250210,07,F002,000002,55.00"));
    assert_eq!(fs::read(&archive).unwrap(), archive_before);
    fs::write(&updated_archive, stdout(&modified)).unwrap();
    let updated_archive_before = fs::read(&updated_archive).unwrap();

    let deleted = cli(&[
        "ctcoa03",
        "eliminar",
        updated_archive.to_str().unwrap(),
        "1",
    ]);
    assert_success(&deleted);
    assert!(!stdout(&deleted).contains("P001"));
    assert!(stdout(&deleted).contains("P009"));
    assert_eq!(fs::read(&source).unwrap(), source_before);
    assert_eq!(fs::read(&updated_archive).unwrap(), updated_archive_before);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn public_ctcoa03_import_rejects_original_series_over_four_characters() {
    let directory = fixture_dir();
    let source = directory.join("invalid-X68CPCOA.csv");
    let mut row = credit_note("1", "P001", "25.00", "000001");
    row[13] = "F0001".to_owned();

    let mut writer = csv::Writer::from_path(&source).unwrap();
    writer.write_record(HEADERS).unwrap();
    writer.write_record(row).unwrap();
    writer.flush().unwrap();
    let source_before = fs::read(&source).unwrap();

    let imported = cli(&["ctcoa03", "importar", source.to_str().unwrap()]);

    assert!(!imported.status.success());
    assert!(String::from_utf8_lossy(&imported.stderr).contains("X68SERORI exceeds 4 characters"));
    assert_eq!(fs::read(&source).unwrap(), source_before);
    fs::remove_dir_all(directory).unwrap();
}
