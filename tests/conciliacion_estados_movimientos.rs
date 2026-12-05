use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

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
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,75.25,300.00,\n",
);
const MOVEMENT_HEADER: &str =
    "bank,statement,item,date,reference,document_type,document_number,amount,situation\n";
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
        let dir = std::env::temp_dir().join(format!(
            "contable-estados-movimientos-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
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
            .args(["conciliacion", "estados", "movimientos"])
            .args(args)
            .output()
            .unwrap()
    }

    fn manage_args(&self, verb: &str) -> Vec<String> {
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
fn adds_statement_movement_and_the_real_verifier_accepts_the_totals() {
    let fixture = Fixture::new();
    let original = fs::read(&fixture.movements).unwrap();
    let mut args = fixture.manage_args("agregar");
    args.extend([
        "011".into(),
        "000101".into(),
        "3".into(),
        "2025-01-11".into(),
        "Comisión".into(),
        "ND".into(),
        "AB-1".into(),
        "25".into(),
    ]);
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let output = fixture.run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&fixture.movements).unwrap(), original);
    let added = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        added,
        format!(
            "{MOVEMENT_HEADER}011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25,P\n011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00,P\n011,000101,3,2025-01-11,Comisión,ND,AB-1,25.00,P\n"
        )
    );
    let updated = fixture.dir.join("movements-updated.csv");
    fs::write(&updated, added).unwrap();
    let verification = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "conciliacion",
            "estados",
            "verificar",
            fixture.banks.to_str().unwrap(),
            fixture.types.to_str().unwrap(),
            fixture.statements.to_str().unwrap(),
            updated.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        verification.status.success(),
        "{}",
        String::from_utf8_lossy(&verification.stderr)
    );
    assert!(String::from_utf8_lossy(&verification.stdout).contains("BALANCED"));
}

#[test]
fn modifies_and_deletes_a_statement_movement_by_its_numeric_item_key() {
    let fixture = Fixture::new();
    let mut args = fixture.manage_args("modificar");
    args.extend([
        "011".into(),
        "000101".into(),
        "1".into(),
        "2025-01-04".into(),
        "Cheque corregido".into(),
        "CH".into(),
        "1234".into(),
        "51".into(),
    ]);
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let modified = fixture.run(&args);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    let modified_rows = String::from_utf8(modified.stdout).unwrap();
    assert_eq!(
        modified_rows,
        format!(
            "{MOVEMENT_HEADER}011,000101,1,2025-01-04,Cheque corregido,CH,1234,51.00,P\n011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00,P\n"
        )
    );
    let modified_path = fixture.dir.join("movements-modified.csv");
    fs::write(&modified_path, modified_rows).unwrap();

    let args = vec![
        "eliminar".into(),
        fixture.banks.display().to_string(),
        fixture.types.display().to_string(),
        fixture.statements.display().to_string(),
        modified_path.display().to_string(),
        "011".into(),
        "000101".into(),
        "2".into(),
    ];
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let deleted = fixture.run(&args);
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
    assert_eq!(
        String::from_utf8(deleted.stdout).unwrap(),
        format!("{MOVEMENT_HEADER}011,000101,1,2025-01-04,Cheque corregido,CH,1234,51.00,P\n")
    );
}

#[test]
fn changes_situation_from_pending_to_manual_and_preserves_it_when_editing() {
    let fixture = Fixture::new();
    let mut situation = vec![
        "situacion".into(),
        fixture.banks.display().to_string(),
        fixture.types.display().to_string(),
        fixture.statements.display().to_string(),
        fixture.movements.display().to_string(),
        "011".into(),
        "000101".into(),
        "1".into(),
        "R".into(),
    ];
    let args: Vec<_> = situation.iter().map(String::as_str).collect();
    let changed = fixture.run(&args);
    assert!(
        changed.status.success(),
        "{}",
        String::from_utf8_lossy(&changed.stderr)
    );
    let changed_rows = String::from_utf8(changed.stdout).unwrap();
    assert_eq!(
        changed_rows,
        format!(
            "{MOVEMENT_HEADER}011,000101,1,2025-01-03,Cheque 1234,CH,1234,50.25,R\n011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00,P\n"
        )
    );
    let changed_path = fixture.dir.join("movements-manual.csv");
    fs::write(&changed_path, &changed_rows).unwrap();

    let edit = vec![
        "modificar".into(),
        fixture.banks.display().to_string(),
        fixture.types.display().to_string(),
        fixture.statements.display().to_string(),
        changed_path.display().to_string(),
        "011".into(),
        "000101".into(),
        "1".into(),
        "2025-01-04".into(),
        "Cheque corregido".into(),
        "CH".into(),
        "1234".into(),
        "50.25".into(),
    ];
    let args: Vec<_> = edit.iter().map(String::as_str).collect();
    let modified = fixture.run(&args);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert!(
        String::from_utf8_lossy(&modified.stdout)
            .contains("2025-01-04,Cheque corregido,CH,1234,50.25,R")
    );

    situation[4] = changed_path.display().to_string();
    situation[8] = "X".into();
    let args: Vec<_> = situation.iter().map(String::as_str).collect();
    let invalid = fixture.run(&args);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("situation must be P"));
}

#[test]
fn rejects_duplicate_item_numbers_and_dates_outside_the_statement() {
    let fixture = Fixture::new();
    let mut duplicate = fixture.manage_args("agregar");
    duplicate.extend([
        "011".into(),
        "000101".into(),
        "01".into(),
        "2025-01-05".into(),
        "Duplicado".into(),
        "ND".into(),
        "AB-2".into(),
        "1".into(),
    ]);
    let duplicate: Vec<_> = duplicate.iter().map(String::as_str).collect();
    let output = fixture.run(&duplicate);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("duplicate movement item 1"));

    let mut outside = fixture.manage_args("agregar");
    outside.extend([
        "011".into(),
        "000101".into(),
        "3".into(),
        "2025-02-01".into(),
        "Fuera de periodo".into(),
        "ND".into(),
        "AB-2".into(),
        "1".into(),
    ]);
    let outside: Vec<_> = outside.iter().map(String::as_str).collect();
    let output = fixture.run(&outside);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("movement date is outside statement 011/000101")
    );
}
