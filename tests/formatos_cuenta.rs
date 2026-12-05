use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-account-formats-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn import_formats(legacy: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "formatos", "importar"])
        .arg(legacy)
        .output()
        .unwrap()
}

fn configure(
    accounts: &std::path::Path,
    formats: &std::path::Path,
    account: &str,
    balance: &str,
    function: &str,
    nature: &str,
    cost: &str,
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "formatos", "configurar"])
        .arg(accounts)
        .arg(formats)
        .args([account, balance, function, nature, cost])
        .output()
        .unwrap()
}

#[test]
fn imports_tables_10_to_13_and_configures_formats_by_account_type() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
    let legacy = dir.join("CTG.csv");
    let formats = dir.join("account-formats.csv");
    let accounts = dir.join("accounts.csv");
    fs::write(
        &legacy,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,10,1101,Assets\nfalse,11,1100,Income by function\nfalse,12,0010,Cost of sales\nfalse,13,1001,Sales\nfalse,13,1002,\nfalse,07,C,Clients\ntrue,10,1102,Deleted format\n",
    )
    .unwrap();
    let imported = import_formats(&legacy);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    fs::write(&formats, &imported.stdout).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&imported.stdout),
        "table,code,name\n10,1101,Assets\n11,1100,Income by function\n12,0010,Cost of sales\n13,1001,Sales\n13,1002,\n"
    );
    fs::write(
        &accounts,
        "code,name,type,requires_cost_center\n10101,Caja,A,false\n70101,Ingresos,G,false\n60101,Costo,V,true\n",
    )
    .unwrap();

    let balance = configure(&accounts, &formats, "10101", "1101", "-", "-", "-");
    assert!(
        balance.status.success(),
        "{}",
        String::from_utf8_lossy(&balance.stderr)
    );
    assert!(String::from_utf8_lossy(&balance.stdout).contains("10101,Caja,A,false,1101,,,"));

    let function = configure(&accounts, &formats, "70101", "-", "1100", "1001", "-");
    assert!(
        function.status.success(),
        "{}",
        String::from_utf8_lossy(&function.stderr)
    );
    assert!(
        String::from_utf8_lossy(&function.stdout).contains("70101,Ingresos,G,false,,1100,1001,")
    );

    let cost = configure(&accounts, &formats, "60101", "-", "-", "1001", "0010");
    assert!(
        cost.status.success(),
        "{}",
        String::from_utf8_lossy(&cost.stderr)
    );
    assert!(String::from_utf8_lossy(&cost.stdout).contains("60101,Costo,V,true,,,1001,0010"));

    let wrong_account = configure(&accounts, &formats, "70101", "1101", "-", "-", "-");
    assert_eq!(wrong_account.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&wrong_account.stderr)
            .contains("balance sheet format is not valid for account 70101")
    );
    let unknown_format = configure(&accounts, &formats, "10101", "9999", "-", "-", "-");
    assert_eq!(unknown_format.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&unknown_format.stderr).contains("unknown balance sheet format")
    );
    let missing_cost_center = configure(&accounts, &formats, "70101", "-", "-", "-", "0010");
    assert_eq!(missing_cost_center.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing_cost_center.stderr).contains("cost format is not valid")
    );
    fs::remove_dir_all(dir).unwrap();
}
