use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use argon2::{Argon2, PasswordHasher, password_hash::SaltString, password_hash::rand_core::OsRng};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const ACCESS_HEADERS: [&str; 3] = ["user_code", "company_code", "_deleted"];

struct Fixture {
    directory: PathBuf,
    users: PathBuf,
    companies: PathBuf,
    original_users: Vec<u8>,
    original_companies: Vec<u8>,
}

fn fixture() -> Fixture {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ut0060-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();

    let password_hash = Argon2::default()
        .hash_password(b"secret1", &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string();
    let users = directory.join("users.csv");
    let mut writer = csv::Writer::from_path(&users).unwrap();
    writer
        .write_record(["user_code", "name", "role", "password_hash", "_deleted"])
        .unwrap();
    writer
        .write_record(["U0001", "Alicia Ruiz", "Operador", &password_hash, "false"])
        .unwrap();
    writer.flush().unwrap();

    let companies = directory.join("companies.csv");
    let initialized_companies = run(&["ctcias", "inicializar"]);
    assert_success(&initialized_companies);
    fs::write(&companies, &initialized_companies.stdout).unwrap();
    add_company(&companies, "0001", "Empresa A", "new", "-");
    add_company(&companies, "0002", "Empresa B", "copy", "0001");

    Fixture {
        directory,
        original_users: fs::read(&users).unwrap(),
        original_companies: fs::read(&companies).unwrap(),
        users,
        companies,
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn add_company(path: &std::path::Path, code: &str, name: &str, mode: &str, source: &str) {
    let output = run(&[
        "ctcias",
        "agregar",
        path.to_str().unwrap(),
        code,
        name,
        "2025",
        name,
        "-",
        "MN",
        "2025-01",
        "20123456789",
        "01",
        mode,
        source,
        "N",
    ]);
    assert_success(&output);
    fs::write(path, output.stdout).unwrap();
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn access_rows(path: &std::path::Path) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_path(path).unwrap();
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ACCESS_HEADERS
    );
    reader.records().map(Result::unwrap).collect()
}

fn listed_rows(output: &Output) -> Vec<csv::StringRecord> {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        ["user_code", "name", "company_code"]
    );
    reader.records().map(Result::unwrap).collect()
}

#[test]
fn legacy_ut0060_route_maintains_user_company_assignments() {
    let fixture = fixture();
    let empty_access = fixture.directory.join("company-access.csv");
    let initialized = run(&["ut0060", "inicializar", empty_access.to_str().unwrap()]);
    assert_success(&initialized);
    assert_eq!(
        fs::read_to_string(&empty_access).unwrap(),
        format!("{}\n", ACCESS_HEADERS.join(","))
    );

    let assigned_access = fixture.directory.join("company-access-assigned.csv");
    let assigned = run(&[
        "ut0060",
        "asignar",
        fixture.users.to_str().unwrap(),
        fixture.companies.to_str().unwrap(),
        empty_access.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        "U0001",
        "0001",
    ]);
    assert_success(&assigned);
    let assigned_rows = access_rows(&assigned_access);
    assert_eq!(assigned_rows.len(), 1);
    assert_eq!(assigned_rows[0].get(0), Some("U0001"));
    assert_eq!(assigned_rows[0].get(1), Some("0001"));
    assert_eq!(assigned_rows[0].get(2), Some("false"));

    let listed = run(&[
        "ut0060",
        "listar",
        fixture.users.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        "U0001",
    ]);
    assert_success(&listed);
    let listed_records = listed_rows(&listed);
    assert_eq!(listed_records.len(), 1);
    assert_eq!(listed_records[0].get(0), Some("U0001"));
    assert_eq!(listed_records[0].get(1), Some("Alicia Ruiz"));
    assert_eq!(listed_records[0].get(2), Some("0001"));

    let consulted = run(&[
        "ut0060",
        "consultar",
        fixture.users.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        "U0001",
        "0001",
    ]);
    assert_success(&consulted);
    assert_eq!(listed_rows(&consulted), listed_records);

    let modified_access = fixture.directory.join("company-access-modified.csv");
    let modified = run(&[
        "ut0060",
        "modificar",
        fixture.users.to_str().unwrap(),
        fixture.companies.to_str().unwrap(),
        assigned_access.to_str().unwrap(),
        modified_access.to_str().unwrap(),
        "U0001",
        "0001",
        "U0001",
        "0002",
    ]);
    assert_success(&modified);
    let modified_rows = access_rows(&modified_access);
    assert_eq!(modified_rows.len(), 1);
    assert_eq!(modified_rows[0].get(0), Some("U0001"));
    assert_eq!(modified_rows[0].get(1), Some("0002"));
    assert_eq!(modified_rows[0].get(2), Some("false"));

    let deleted_access = fixture.directory.join("company-access-deleted.csv");
    let deleted = run(&[
        "ut0060",
        "eliminar",
        modified_access.to_str().unwrap(),
        deleted_access.to_str().unwrap(),
        "U0001",
        "0002",
    ]);
    assert_success(&deleted);
    assert!(access_rows(&deleted_access).is_empty());
    let listed_after_delete = run(&[
        "ut0060",
        "listar",
        fixture.users.to_str().unwrap(),
        deleted_access.to_str().unwrap(),
    ]);
    assert_success(&listed_after_delete);
    assert!(listed_rows(&listed_after_delete).is_empty());

    assert_eq!(fs::read(&fixture.users).unwrap(), fixture.original_users);
    assert_eq!(
        fs::read(&fixture.companies).unwrap(),
        fixture.original_companies
    );
    assert_eq!(access_rows(&empty_access).len(), 0);

    fs::remove_dir_all(fixture.directory).unwrap();
}
