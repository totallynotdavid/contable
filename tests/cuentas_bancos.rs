use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-cuentas-bancos-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create temporary test directory: {error}"),
        }
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn imports_documented_bank_fields_and_preserves_unmapped_fields() {
    let dir = temp_dir();
    let input = dir.join("PCU.csv");
    fs::write(
        &input,
        concat!(
            "_deleted,CT_CNUMCTA,CT_CNOMBAN,CT_CDESCTA,CT_CDESCOR,CT_CTIPCTA,CT_CCODMON,CT_CCUENTA,CT_CENTFIN\n",
            "false,011,llenar aqui numero cta,Cuenta soles,CREDITO,1,MN,10401,002\n",
            "true,099,Eliminado,Cuenta,OTRO,1,US,10402,003\n",
        ),
    )
    .unwrap();

    let output = run(&["cuentas-bancos", "importar", input.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account,legacy_CT_CNOMBAN,legacy_CT_CDESCOR\n",
            "011,Cuenta soles,,,MN,002,1,,10401,llenar aqui numero cta,CREDITO\n",
        )
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bank_account_maintenance_checks_chart_references_and_keeps_csv_inputs_unchanged() {
    let dir = temp_dir();
    let bank_accounts = dir.join("bank-accounts.csv");
    let chart = dir.join("accounts.csv");
    fs::write(
        &bank_accounts,
        "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account,legacy_CT_CNOMBAN,legacy_CT_CDESCOR\n",
    )
    .unwrap();
    fs::write(&chart, "code,name,type\n101,Caja,A\n999,Grupo,X\n").unwrap();

    let add = run(&[
        "cuentas-bancos",
        "agregar",
        bank_accounts.to_str().unwrap(),
        chart.to_str().unwrap(),
        "01",
        "Cuenta soles",
        "Banco Uno",
        "000123",
        "MN",
        "002",
        "1",
        "-",
        "101",
    ]);
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );
    fs::write(&bank_accounts, add.stdout).unwrap();

    let modify = run(&[
        "cuentas-bancos",
        "modificar",
        bank_accounts.to_str().unwrap(),
        chart.to_str().unwrap(),
        "01",
        "Cuenta principal",
        "Banco Uno",
        "000123",
        "MN",
        "002",
        "1",
        "-",
        "101",
    ]);
    assert!(
        modify.status.success(),
        "{}",
        String::from_utf8_lossy(&modify.stderr)
    );
    fs::write(&bank_accounts, modify.stdout).unwrap();

    let listing = run(&["cuentas-bancos", "listar", bank_accounts.to_str().unwrap()]);
    assert!(listing.status.success());
    let listing = String::from_utf8(listing.stdout).unwrap();
    assert!(listing.contains("01,Cuenta principal,Banco Uno,000123,MN,002,1,,101,,"));
    assert!(!listing.contains(",Grupo,"));

    let delete = run(&[
        "cuentas-bancos",
        "eliminar",
        bank_accounts.to_str().unwrap(),
        "01",
    ]);
    assert!(
        delete.status.success(),
        "{}",
        String::from_utf8_lossy(&delete.stderr)
    );
    assert_eq!(
        String::from_utf8(delete.stdout).unwrap(),
        "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account,legacy_CT_CNOMBAN,legacy_CT_CDESCOR\n"
    );

    let invalid = run(&[
        "cuentas-bancos",
        "agregar",
        bank_accounts.to_str().unwrap(),
        chart.to_str().unwrap(),
        "02",
        "Cuenta title",
        "Banco Uno",
        "000124",
        "MN",
        "002",
        "1",
        "-",
        "999",
    ]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("title account"));
    fs::remove_dir_all(dir).unwrap();
}
