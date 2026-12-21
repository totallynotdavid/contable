use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{
    Argon2, PasswordHasher,
    password_hash::{SaltString, rand_core::OsRng},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const USER_HEADERS: [&str; 5] = ["user_code", "name", "role", "password_hash", "_deleted"];

struct Fixture {
    directory: PathBuf,
    users: PathBuf,
    original_users: Vec<u8>,
    password_hash: String,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ut1030-{}-{nonce}-{sequence}",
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
        .write_record(["U0001", "Alicia Ruiz", "Operador", &password_hash, "false"])
        .unwrap();
    writer
        .write_record([
            "D0001",
            "Usuario eliminado",
            "Supervisor",
            &password_hash,
            "true",
        ])
        .unwrap();
    writer.flush().unwrap();

    Fixture {
        directory,
        original_users: fs::read(&users).unwrap(),
        users,
        password_hash,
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

fn users(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ["user_code", "name", "role", "active"]
    );
    reader.records().map(Result::unwrap).collect()
}

#[test]
fn legacy_ut1030_route_initializes_lists_looks_up_and_maintains_user_profiles() {
    let fixture = fixture();
    let empty_users = fixture.directory.join("empty-users.csv");
    let initialized = run(&["ut1030", "inicializar", empty_users.to_str().unwrap()]);
    assert_success(&initialized);
    assert_eq!(
        String::from_utf8(fs::read(&empty_users).unwrap()).unwrap(),
        format!("{}\n", USER_HEADERS.join(","))
    );

    let listed = run(&[
        "ut1030",
        "listar",
        fixture.users.to_str().unwrap(),
        "Alicia",
    ]);
    assert_success(&listed);
    let listed_users = users(&listed);
    assert_eq!(listed_users.len(), 1);
    assert_eq!(listed_users[0].get(0), Some("U0001"));
    assert_eq!(listed_users[0].get(1), Some("Alicia Ruiz"));
    assert!(!String::from_utf8_lossy(&listed.stdout).contains(&fixture.password_hash));

    let consulted = run(&[
        "ut1030",
        "consultar",
        fixture.users.to_str().unwrap(),
        "U0001",
    ]);
    assert_success(&consulted);
    assert_eq!(users(&consulted).len(), 1);

    let updated_users = fixture.directory.join("users-updated.csv");
    let modified = run(&[
        "ut1030",
        "modificar",
        fixture.users.to_str().unwrap(),
        updated_users.to_str().unwrap(),
        "U0001",
        "Alicia Central",
        "supervisor",
    ]);
    assert_success(&modified);
    assert!(modified.stdout.is_empty());
    let mut updated_reader = csv::Reader::from_path(&updated_users).unwrap();
    assert_eq!(
        updated_reader.headers().unwrap().iter().collect::<Vec<_>>(),
        USER_HEADERS
    );
    let updated = updated_reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(0) == Some("U0001"))
        .unwrap();
    assert_eq!(updated.get(1), Some("Alicia Central"));
    assert_eq!(updated.get(2), Some("Supervisor"));
    assert_eq!(updated.get(3), Some(fixture.password_hash.as_str()));
    assert_eq!(fs::read(&fixture.users).unwrap(), fixture.original_users);

    let deleted_users = fixture.directory.join("users-deleted.csv");
    let deleted = run(&[
        "ut1030",
        "eliminar",
        updated_users.to_str().unwrap(),
        deleted_users.to_str().unwrap(),
        "U0001",
    ]);
    assert_success(&deleted);
    assert!(deleted.stdout.is_empty());
    let mut deleted_reader = csv::Reader::from_path(&deleted_users).unwrap();
    assert_eq!(
        deleted_reader.headers().unwrap().iter().collect::<Vec<_>>(),
        USER_HEADERS
    );
    let deleted_row = deleted_reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(0) == Some("U0001"))
        .unwrap();
    assert_eq!(deleted_row.get(4), Some("true"));

    let active_after_delete = run(&["ut1030", "listar", deleted_users.to_str().unwrap()]);
    assert_success(&active_after_delete);
    assert!(users(&active_after_delete).is_empty());
    assert_eq!(fs::read(&fixture.users).unwrap(), fixture.original_users);

    fs::remove_dir_all(fixture.directory).unwrap();
}
