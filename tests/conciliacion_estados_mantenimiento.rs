use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
);
const DOCUMENT_TYPES: &str = concat!(
    "table,code,name,side\n",
    "15,CH,Cheque,H\n",
    "15,EN,Depósito,D\n",
    "15,ND,Nota de Cargo,H\n",
);
const STATEMENT_HEADER: &str =
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n";
const STATEMENT_VIEW: &str =
    "bank,number,currency,start_date,end_date,balance_date,charges,credits,opening_balance\n";
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n",
);
const MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25\n",
    "011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00\n",
);

struct Fixture {
    dir: PathBuf,
    banks: PathBuf,
    types: PathBuf,
    statements: PathBuf,
    movements: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let path = std::env::temp_dir().join(format!(
                "contable-estados-mantenimiento-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create temp dir {}: {error}", path.display()),
            }
        };
        let fixture = Self {
            banks: dir.join("bank-accounts.csv"),
            types: dir.join("document-types.csv"),
            statements: dir.join("statements.csv"),
            movements: dir.join("movements.csv"),
            dir,
        };
        fs::write(&fixture.banks, BANKS).unwrap();
        fs::write(&fixture.types, DOCUMENT_TYPES).unwrap();
        fs::write(&fixture.statements, STATEMENTS).unwrap();
        fs::write(&fixture.movements, MOVEMENTS).unwrap();
        fixture
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["conciliacion", "estados"])
            .args(args)
            .output()
            .unwrap()
    }

    fn run_owned(&self, args: &[String]) -> Output {
        self.run(&args.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn maintenance_args(&self, verb: &str) -> Vec<String> {
        vec![
            verb.into(),
            self.banks.display().to_string(),
            self.types.display().to_string(),
            self.statements.display().to_string(),
            self.movements.display().to_string(),
        ]
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn creates_initial_and_monthly_statements_with_manual_date_rules() {
    let fixture = Fixture::new();
    let original = fs::read(&fixture.statements).unwrap();
    let mut args = fixture.maintenance_args("agregar");
    args.extend([
        "011".into(),
        "000001".into(),
        "2024-12-31".into(),
        "2024-12-31".into(),
        "2024-12-31".into(),
        "-".into(),
        "-".into(),
        "1000".into(),
    ]);
    let initial = fixture.run_owned(&args);
    assert!(
        initial.status.success(),
        "{}",
        String::from_utf8_lossy(&initial.stderr)
    );
    assert_eq!(fs::read(&fixture.statements).unwrap(), original);
    assert_eq!(
        String::from_utf8(initial.stdout).unwrap(),
        format!(
            "{STATEMENT_HEADER}011,000001,2024-12-31,2024-12-31,2024-12-31,,,1000.00\n011,000101,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n"
        )
    );

    let mut invalid_initial = fixture.maintenance_args("agregar");
    invalid_initial.extend([
        "011".into(),
        "000002".into(),
        "2024-12-30".into(),
        "2024-12-30".into(),
        "2024-12-30".into(),
        "-".into(),
        "-".into(),
        "1000".into(),
    ]);
    let invalid_initial = fixture.run_owned(&invalid_initial);
    assert!(!invalid_initial.status.success());
    assert!(String::from_utf8_lossy(&invalid_initial.stderr).contains("last day of a month"));

    let mut args = fixture.maintenance_args("agregar");
    args.extend([
        "011".into(),
        "000201".into(),
        "2025-02-01".into(),
        "2025-02-28".into(),
        "2025-02-28".into(),
        "0".into(),
        "0".into(),
        "-".into(),
    ]);
    let monthly = fixture.run_owned(&args);
    assert!(
        monthly.status.success(),
        "{}",
        String::from_utf8_lossy(&monthly.stderr)
    );
    assert!(
        String::from_utf8_lossy(&monthly.stdout)
            .contains("011,000201,2025-02-01,2025-02-28,2025-02-28,0.00,0.00,\n")
    );

    let mut invalid = fixture.maintenance_args("agregar");
    invalid.extend([
        "011".into(),
        "000202".into(),
        "2025-02-01".into(),
        "2025-02-27".into(),
        "2025-02-27".into(),
        "0".into(),
        "0".into(),
        "-".into(),
    ]);
    let invalid = fixture.run_owned(&invalid);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("full calendar month"));
}

#[test]
fn modifies_totals_and_revalidates_linked_movement_dates() {
    let fixture = Fixture::new();
    let original = fs::read(&fixture.statements).unwrap();
    let mut args = fixture.maintenance_args("modificar");
    args.extend([
        "011".into(),
        "000101".into(),
        "2025-01-01".into(),
        "2025-01-31".into(),
        "2025-01-31".into(),
        "50.25".into(),
        "300".into(),
        "-".into(),
    ]);
    let updated = fixture.run_owned(&args);
    assert!(
        updated.status.success(),
        "{}",
        String::from_utf8_lossy(&updated.stderr)
    );
    assert_eq!(fs::read(&fixture.statements).unwrap(), original);
    let updated_path = fixture.dir.join("statements-updated.csv");
    fs::write(&updated_path, updated.stdout).unwrap();

    let verification = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "estados",
            "verificar",
            fixture.banks.to_str().unwrap(),
            fixture.types.to_str().unwrap(),
            updated_path.to_str().unwrap(),
            fixture.movements.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        verification.status.success(),
        "{}",
        String::from_utf8_lossy(&verification.stderr)
    );
    assert!(String::from_utf8_lossy(&verification.stdout).contains("BALANCED"));

    let mut invalid = fixture.maintenance_args("modificar");
    invalid[3] = updated_path.display().to_string();
    invalid.extend([
        "011".into(),
        "000101".into(),
        "2025-02-01".into(),
        "2025-02-28".into(),
        "2025-02-28".into(),
        "50.25".into(),
        "300".into(),
        "-".into(),
    ]);
    let invalid = fixture.run_owned(&invalid);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("outside statement 011/000101"));
}

#[test]
fn deletes_only_empty_statements_and_supports_search_and_exact_consultation() {
    let fixture = Fixture::new();
    let mut add = fixture.maintenance_args("agregar");
    add.extend([
        "011".into(),
        "000201".into(),
        "2025-02-01".into(),
        "2025-02-28".into(),
        "2025-02-28".into(),
        "0".into(),
        "0".into(),
        "-".into(),
    ]);
    let added = fixture.run_owned(&add);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    let added_path = fixture.dir.join("statements-added.csv");
    fs::write(&added_path, added.stdout).unwrap();

    let mut delete = vec![
        "eliminar".to_owned(),
        fixture.banks.display().to_string(),
        fixture.types.display().to_string(),
        added_path.display().to_string(),
        fixture.movements.display().to_string(),
        "011".to_owned(),
        "000201".to_owned(),
    ];
    let deleted = fixture.run_owned(&delete);
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
    assert_eq!(String::from_utf8(deleted.stdout).unwrap(), STATEMENTS);

    delete[3] = fixture.statements.display().to_string();
    delete[6] = "000101".into();
    let linked = fixture.run_owned(&delete);
    assert!(!linked.status.success());
    assert!(String::from_utf8_lossy(&linked.stderr).contains("still has movements"));

    let found = fixture.run(&[
        "buscar",
        fixture.banks.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        "0001",
    ]);
    assert!(
        found.status.success(),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    assert_eq!(
        String::from_utf8(found.stdout).unwrap(),
        format!("{STATEMENT_VIEW}011,000101,MN,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n")
    );

    let consulted = fixture.run(&[
        "consultar",
        fixture.banks.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        "011",
        "000101",
    ]);
    assert!(
        consulted.status.success(),
        "{}",
        String::from_utf8_lossy(&consulted.stderr)
    );
    assert_eq!(
        String::from_utf8(consulted.stdout).unwrap(),
        format!("{STATEMENT_VIEW}011,000101,MN,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n")
    );
}
