use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-estados-imprimir-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create reconciliation print fixture directory: {error}"),
        }
    }
}

const BANKS: &str = concat!(
    "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
    "011,Cuenta soles,Banco Uno,000123,MN,002,1,,10401\n",
    "022,Cuenta dólares,Banco Dos,000456,US,002,1,,10402\n",
    "033,Otra cuenta soles,Banco Tres,000789,MN,002,1,,10403\n",
);
const DOCUMENT_TYPES: &str = concat!(
    "table,code,name,side\n",
    "15,CH,Cheque,H\n",
    "15,EN,Depósito,D\n",
    "15,ND,Nota de Cargo,H\n",
);
const STATEMENTS: &str = concat!(
    "bank,number,start_date,end_date,balance_date,charges,credits,opening_balance\n",
    "011,000001,2024-12-31,2024-12-31,2024-12-31,,,1000.00\n",
    "011,000101,2025-01-01,2025-01-31,2025-01-31,50.25,300.00,\n",
    "011,000201,2025-02-01,2025-02-28,2025-02-28,25.00,10.00,\n",
    "022,000101,2025-01-01,2025-01-31,2025-01-31,10.00,20.00,\n",
    "033,000301,2025-03-01,2025-03-31,2025-03-31,10.00,20.00,\n",
);
const MOVEMENTS: &str = concat!(
    "bank,statement,item,date,reference,document_type,document_number,amount\n",
    "011,000101,2,2025-01-12,Depósito,EN,DEP-1,300.00\n",
    "011,000101,1,2025-01-03,Cheque,CH,1234,50.25\n",
    "011,000201,2,2025-02-12,Abono,EN,DEP-2,10.00\n",
    "011,000201,1,2025-02-11,Comisión,ND,AB-1,25.00\n",
    "033,000301,1,2025-03-04,Depósito,EN,DEP-3,20.00\n",
);
const DETAIL_HEADER: &str = concat!(
    "record_type,bank,statement,currency,start_date,end_date,balance_date,opening_balance,charges,credits,item,date,reference,document_type,document_number,side,amount,situation\n",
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
        let dir = temp_dir();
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
            .args(["conciliacion", "estados", "imprimir"])
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn prints_selected_statement_headers_and_movement_details_in_stable_order() {
    let fixture = Fixture::new();
    let output = fixture.run(&[
        fixture.banks.to_str().unwrap(),
        fixture.types.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        fixture.movements.to_str().unwrap(),
        "numero",
        "000101",
        "000201",
        "2025-01-01",
        "2025-02-28",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "{}{}",
            DETAIL_HEADER,
            concat!(
                "ESTADO,011,000101,MN,2025-01-01,2025-01-31,2025-01-31,,50.25,300.00,,,,,,,,\n",
                "MOVIMIENTO,011,000101,MN,,,,,,,1,2025-01-03,Cheque,CH,1234,H,50.25,P\n",
                "MOVIMIENTO,011,000101,MN,,,,,,,2,2025-01-12,Depósito,EN,DEP-1,D,300.00,P\n",
                "ESTADO,022,000101,US,2025-01-01,2025-01-31,2025-01-31,,10.00,20.00,,,,,,,,\n",
                "ESTADO,011,000201,MN,2025-02-01,2025-02-28,2025-02-28,,25.00,10.00,,,,,,,,\n",
                "MOVIMIENTO,011,000201,MN,,,,,,,1,2025-02-11,Comisión,ND,AB-1,H,25.00,P\n",
                "MOVIMIENTO,011,000201,MN,,,,,,,2,2025-02-12,Abono,EN,DEP-2,D,10.00,P\n",
            )
        )
    );

    let by_bank = fixture.run(&[
        fixture.banks.to_str().unwrap(),
        fixture.types.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        fixture.movements.to_str().unwrap(),
        "banco",
        "011",
        "022",
        "2025-01-01",
        "2025-01-31",
    ]);
    assert!(
        by_bank.status.success(),
        "{}",
        String::from_utf8_lossy(&by_bank.stderr)
    );
    let by_bank = String::from_utf8(by_bank.stdout).unwrap();
    assert!(by_bank.contains("ESTADO,011,000101,MN"));
    assert!(by_bank.contains("ESTADO,022,000101,US"));
    assert!(!by_bank.contains("033"));
    assert!(!by_bank.contains("000201"));
}

#[test]
fn prints_an_initial_statement_without_movements_and_rejects_invalid_filters() {
    let fixture = Fixture::new();
    let initial = fixture.run(&[
        fixture.banks.to_str().unwrap(),
        fixture.types.to_str().unwrap(),
        fixture.statements.to_str().unwrap(),
        fixture.movements.to_str().unwrap(),
        "numero",
        "000001",
        "000001",
        "2024-12-31",
        "2024-12-31",
    ]);
    assert!(
        initial.status.success(),
        "{}",
        String::from_utf8_lossy(&initial.stderr)
    );
    assert_eq!(
        String::from_utf8(initial.stdout).unwrap(),
        format!(
            "{DETAIL_HEADER}ESTADO,011,000001,MN,2024-12-31,2024-12-31,2024-12-31,1000.00,,,,,,,,,,\n"
        )
    );

    for selection in [
        ["codigo", "011", "022", "2025-01-01", "2025-02-28"],
        ["numero", "000201", "000101", "2025-01-01", "2025-02-28"],
        ["banco", "022", "011", "2025-01-01", "2025-02-28"],
        ["banco", "011", "099", "2025-01-01", "2025-02-28"],
        ["numero", "000101", "000201", "2025-02-28", "2025-01-01"],
    ] {
        let output = fixture.run(&[
            fixture.banks.to_str().unwrap(),
            fixture.types.to_str().unwrap(),
            fixture.statements.to_str().unwrap(),
            fixture.movements.to_str().unwrap(),
            selection[0],
            selection[1],
            selection[2],
            selection[3],
            selection[4],
        ]);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}
