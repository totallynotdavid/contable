use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture_dir() -> PathBuf {
    let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "contable-ctbals03-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    directory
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
fn public_ctbals03_route_assigns_and_lists_company_to_sunat_accounts() {
    let directory = fixture_dir();
    let company_accounts = directory.join("company-accounts.csv");
    let sunat_accounts = directory.join("sunat-accounts.csv");
    let assignments = directory.join("assignments.csv");
    let company_data = "code,name\n4011,Trade payables\n";
    let sunat_data = "code,name,indicator\n401,Accounts payable,2\n";
    fs::write(&company_accounts, company_data).unwrap();
    fs::write(&sunat_accounts, sunat_data).unwrap();

    let initialized = cli(&["ctbals03", "inicializar"]);
    assert_success(&initialized);
    assert_eq!(stdout(&initialized), "company_account,sunat_account\n");
    fs::write(&assignments, stdout(&initialized)).unwrap();

    let company_path = company_accounts.to_str().unwrap();
    let sunat_path = sunat_accounts.to_str().unwrap();
    let assignments_path = assignments.to_str().unwrap();
    let assigned = cli(&[
        "ctbals03",
        "asignar",
        company_path,
        sunat_path,
        assignments_path,
        "4011",
        "401",
    ]);
    assert_success(&assigned);
    assert_eq!(
        stdout(&assigned),
        "company_account,sunat_account\n4011,401\n"
    );
    assert_eq!(fs::read_to_string(&company_accounts).unwrap(), company_data);
    assert_eq!(fs::read_to_string(&sunat_accounts).unwrap(), sunat_data);
    fs::write(&assignments, stdout(&assigned)).unwrap();

    let listed = cli(&[
        "ctbals03",
        "listar",
        company_path,
        sunat_path,
        assignments_path,
    ]);
    assert_success(&listed);
    assert_eq!(
        stdout(&listed),
        "company_account,company_name,sunat_account,sunat_name\n\
         4011,Trade payables,401,Accounts payable\n"
    );
    assert_eq!(fs::read_to_string(&company_accounts).unwrap(), company_data);
    assert_eq!(fs::read_to_string(&sunat_accounts).unwrap(), sunat_data);

    fs::remove_dir_all(directory).unwrap();
}
