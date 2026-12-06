use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-chart-tax-settings-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn configure(
    accounts: &std::path::Path,
    types: &std::path::Path,
    account: &str,
    payment_method: &str,
    tax_rate: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "configurar-control"])
        .arg(accounts)
        .arg(types)
        .args([
            account,
            "-",
            "-",
            "-",
            "N",
            "N",
            "N",
            "-",
            "N",
            "N",
            "N",
            payment_method,
            tax_rate,
        ])
        .output()
        .unwrap()
}

#[test]
fn imports_and_configures_payment_method_and_tax_rate_settings() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
    let legacy = dir.join("CPL.csv");
    let accounts = dir.join("accounts.csv");
    let types = dir.join("annex-types.csv");
    fs::write(
        &legacy,
        "_deleted,PCUENTA,PDESCRI,PVTIPCTA,PTASA,PVMEDPAG\nfalse,422101,Detraction,P,1,S\nfalse,401101,Perception,P,2,N\nfalse,10101,Caja,A,,\nfalse,10102,Caja no tax,A,0,N\n",
    )
    .unwrap();
    let imported = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["import-accounts"])
        .arg(&legacy)
        .output()
        .unwrap();
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut reader = csv::Reader::from_reader(imported.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(&rows[0][column("tax_rate_type")], "1");
    assert_eq!(&rows[0][column("requires_payment_method")], "S");
    assert_eq!(&rows[1][column("tax_rate_type")], "2");
    assert_eq!(&rows[1][column("requires_payment_method")], "N");
    assert_eq!(&rows[2][column("tax_rate_type")], "");
    assert_eq!(&rows[2][column("requires_payment_method")], "");
    assert_eq!(&rows[3][column("tax_rate_type")], "");
    assert_eq!(&rows[3][column("requires_payment_method")], "N");
    fs::write(&accounts, imported.stdout).unwrap();
    fs::write(&types, "code,name\n").unwrap();

    let valid_detraction = configure(&accounts, &types, "422101", "S", "1");
    assert!(
        valid_detraction.status.success(),
        "{}",
        String::from_utf8_lossy(&valid_detraction.stderr)
    );
    let mut updated = csv::Reader::from_reader(valid_detraction.stdout.as_slice());
    let updated_headers = updated.headers().unwrap().clone();
    let row = updated.records().next().unwrap().unwrap();
    let column = |name: &str| {
        updated_headers
            .iter()
            .position(|header| header == name)
            .unwrap()
    };
    assert_eq!(&row[column("tax_rate_type")], "1");
    assert_eq!(&row[column("requires_payment_method")], "S");

    let valid_perception = configure(&accounts, &types, "401101", "N", "2");
    assert!(
        valid_perception.status.success(),
        "{}",
        String::from_utf8_lossy(&valid_perception.stderr)
    );
    let wrong_tax_account = configure(&accounts, &types, "401101", "N", "1");
    assert_eq!(wrong_tax_account.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&wrong_tax_account.stderr)
            .contains("tax rate type must match account 422XXX or 401XXX")
    );

    let invalid_payment_method = configure(&accounts, &types, "422101", "Y", "1");
    assert_eq!(invalid_payment_method.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&invalid_payment_method.stderr)
            .contains("payment method setting must be S or N")
    );
    fs::remove_dir_all(dir).unwrap();
}
