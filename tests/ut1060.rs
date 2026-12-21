use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{Argon2, PasswordHasher, password_hash::SaltString, password_hash::rand_core::OsRng};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const USER_HEADERS: [&str; 5] = ["user_code", "name", "role", "password_hash", "_deleted"];
const PROGRAM_HEADERS: [&str; 4] = ["user_code", "program_code", "allowed", "_deleted"];

struct Fixture {
    directory: PathBuf,
    users: PathBuf,
    original_users: Vec<u8>,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ut1060-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();

    let password_hash = Argon2::default()
        .hash_password(b"secret1", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();
    let users = directory.join("users.csv");
    let mut writer = csv::Writer::from_path(&users).unwrap();
    writer.write_record(USER_HEADERS).unwrap();
    writer
        .write_record(["OP01", "Operadora Uno", "Operador", &password_hash, "false"])
        .unwrap();
    writer
        .write_record(["ADM", "Cuenta Maestra", "Master", &password_hash, "false"])
        .unwrap();
    writer.flush().unwrap();

    Fixture {
        directory,
        original_users: fs::read(&users).unwrap(),
        users,
    }
}

fn run(args: &[&str]) -> Output {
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

fn rows(path: &Path) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_path(path).unwrap();
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        PROGRAM_HEADERS
    );
    reader.records().map(Result::unwrap).collect()
}

fn listed_rows(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ["user_code", "name", "program_code", "allowed"]
    );
    reader.records().map(Result::unwrap).collect()
}

#[test]
fn legacy_ut1060_route_maintains_operator_program_access() {
    let fixture = fixture();
    let empty_access = fixture.directory.join("program-access.csv");
    let initialized = run(&["ut1060", "inicializar", empty_access.to_str().unwrap()]);
    assert_success(&initialized);
    assert_eq!(
        fs::read_to_string(&empty_access).unwrap(),
        format!("{}\n", PROGRAM_HEADERS.join(","))
    );

    let assigned_access = fixture.directory.join("program-access-assigned.csv");
    let assigned = run(&[
        "ut1060",
        "asignar",
        fixture.users.to_str().unwrap(),
        empty_access.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        "OP01",
        "CTBALA09",
        "S",
    ]);
    assert_success(&assigned);
    let assigned_rows = rows(&assigned_access);
    assert_eq!(assigned_rows.len(), 1);
    assert_eq!(assigned_rows[0].get(0), Some("OP01"));
    assert_eq!(assigned_rows[0].get(1), Some("CTBALA09"));
    assert_eq!(assigned_rows[0].get(2), Some("S"));
    assert_eq!(assigned_rows[0].get(3), Some("false"));

    let listed = run(&[
        "ut1060",
        "listar",
        fixture.users.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        "OP01",
    ]);
    assert_success(&listed);
    let listed_records = listed_rows(&listed);
    assert_eq!(listed_records.len(), 1);
    assert_eq!(listed_records[0].get(0), Some("OP01"));
    assert_eq!(listed_records[0].get(1), Some("Operadora Uno"));
    assert_eq!(listed_records[0].get(2), Some("CTBALA09"));
    assert_eq!(listed_records[0].get(3), Some("S"));

    let disabled_access = fixture.directory.join("program-access-disabled.csv");
    let disabled = run(&[
        "ut1060",
        "asignar",
        fixture.users.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        disabled_access.to_str().unwrap(),
        "OP01",
        "CTBALA09",
        "N",
    ]);
    assert_success(&disabled);
    let disabled_rows = rows(&disabled_access);
    assert_eq!(disabled_rows.len(), 1);
    assert_eq!(disabled_rows[0].get(0), Some("OP01"));
    assert_eq!(disabled_rows[0].get(1), Some("CTBALA09"));
    assert_eq!(disabled_rows[0].get(2), Some("N"));

    let removed_access = fixture.directory.join("program-access-removed.csv");
    let removed = run(&[
        "ut1060",
        "eliminar",
        disabled_access.to_str().unwrap(),
        removed_access.to_str().unwrap(),
        "OP01",
        "CTBALA09",
    ]);
    assert_success(&removed);
    assert!(rows(&removed_access).is_empty());

    assert_eq!(fs::read(&fixture.users).unwrap(), fixture.original_users);
    assert!(rows(&empty_access).is_empty());
    assert_eq!(rows(&assigned_access)[0].get(2), Some("S"));

    let too_wide_output = fixture.directory.join("too-wide.csv");
    let too_wide = run(&[
        "ut1060",
        "asignar",
        fixture.users.to_str().unwrap(),
        empty_access.to_str().unwrap(),
        too_wide_output.to_str().unwrap(),
        "OP01",
        "CTBALA009",
        "S",
    ]);
    assert!(!too_wide.status.success());
    assert!(String::from_utf8_lossy(&too_wide.stderr).contains("1 to 8"));
    assert!(!too_wide_output.exists());

    let master_output = fixture.directory.join("master-access.csv");
    let master = run(&[
        "ut1060",
        "asignar",
        fixture.users.to_str().unwrap(),
        empty_access.to_str().unwrap(),
        master_output.to_str().unwrap(),
        "ADM",
        "CTBALA09",
        "S",
    ]);
    assert!(!master.status.success());
    assert!(String::from_utf8_lossy(&master.stderr).contains("only to an operator"));
    assert!(!master_output.exists());
    assert_eq!(fs::read(&fixture.users).unwrap(), fixture.original_users);
    assert!(rows(&empty_access).is_empty());

    fs::remove_dir_all(fixture.directory).unwrap();
}
