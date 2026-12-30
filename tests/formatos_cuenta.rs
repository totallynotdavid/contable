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
        .args(["ctplan01", "formatos", "importar"])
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

fn configure_alternates(
    accounts: &std::path::Path,
    formats: &std::path::Path,
    account: &str,
    income_expenses: &str,
    costs: &str,
    balance: &str,
    function: &str,
    nature: &str,
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "formatos", "configurar-alternos"])
        .arg(accounts)
        .arg(formats)
        .args([account, income_expenses, costs, balance, function, nature])
        .output()
        .unwrap()
}

#[test]
fn imports_standard_and_alternate_tables_and_configures_formats() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
    let legacy = dir.join("CTG.csv");
    let formats = dir.join("account-formats.csv");
    let accounts = dir.join("accounts.csv");
    fs::write(
        &legacy,
        &format!(
            "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,10,1101,{}\nfalse,10,1310,{}\nfalse,10,2204,{}\nfalse,11,1100,Income by function\nfalse,12,0010,Cost of sales\nfalse,13,1001,Sales\nfalse,13,1002,\nfalse,20,2001,Alternate balance\nfalse,21,2101,Alternate function\nfalse,23,2301,Alternate nature\nfalse,71,B023,Income and expenses\nfalse,72,1001,Cost comparison\nfalse,07,C,Clients\ntrue,10,1102,Deleted format\n",
            format!("{:<56}2101", "Efectivo y Equivalentes de Efectivo"),
            "Activos por Impuestos a la Renta Y Participaciones Diferidos".to_string(),
            "Pasivos por Impuesto a la Renta y Participaciones Diferidos".to_string(),
        ),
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
        "table,code,name,alternate_code\n10,1101,Efectivo y Equivalentes de Efectivo,2101\n10,1310,Activos por Impuestos a la Renta Y,\n10,2204,Pasivos por Impuesto a la Renta y P,\n11,1100,Income by function,\n12,0010,Cost of sales,\n13,1001,Sales,\n13,1002,,\n20,2001,Alternate balance,\n21,2101,Alternate function,\n23,2301,Alternate nature,\n71,B023,Income and expenses,\n72,1001,Cost comparison,\n"
    );
    fs::write(
        &accounts,
        "code,name,type,requires_cost_center\n10101,Caja,A,false\n70101,Ingresos,G,false\n60101,Costo,V,true\n65901,Servicios,V,false\n70701,Egresos,G,false\n",
    )
    .unwrap();

    let balance = configure(&accounts, &formats, "10101", "1101", "-", "-", "-");
    assert!(
        balance.status.success(),
        "{}",
        String::from_utf8_lossy(&balance.stderr)
    );
    assert!(String::from_utf8_lossy(&balance.stdout).contains("10101,Caja,A,false,1101,,,"));

    let primary_accounts = dir.join("accounts-with-primary-format.csv");
    fs::write(&primary_accounts, &balance.stdout).unwrap();
    let primary_and_alternate = configure_alternates(
        &primary_accounts,
        &formats,
        "10101",
        "-",
        "-",
        "2001",
        "-",
        "-",
    );
    assert!(
        primary_and_alternate.status.success(),
        "{}",
        String::from_utf8_lossy(&primary_and_alternate.stderr)
    );
    let mut combined = csv::Reader::from_reader(primary_and_alternate.stdout.as_slice());
    let combined_headers = combined.headers().unwrap().clone();
    let combined_row = combined.records().next().unwrap().unwrap();
    let column = |name: &str| {
        combined_headers
            .iter()
            .position(|header| header == name)
            .unwrap()
    };
    assert_eq!(&combined_row[column("balance_sheet_format")], "1101");
    assert_eq!(
        &combined_row[column("alternate_balance_sheet_format")],
        "2001"
    );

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

    let alternate_income =
        configure_alternates(&accounts, &formats, "65901", "B023", "-", "-", "-", "-");
    assert!(
        alternate_income.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_income.stderr)
    );
    assert!(
        String::from_utf8_lossy(&alternate_income.stdout)
            .contains("65901,Servicios,V,false,B023,,,,")
    );

    let alternate_costs =
        configure_alternates(&accounts, &formats, "70701", "-", "1001", "-", "-", "-");
    assert!(
        alternate_costs.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_costs.stderr)
    );
    assert!(
        String::from_utf8_lossy(&alternate_costs.stdout).contains("70701,Egresos,G,false,,1001,,,")
    );

    let alternate_balance =
        configure_alternates(&accounts, &formats, "10101", "-", "-", "2001", "-", "-");
    assert!(
        alternate_balance.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_balance.stderr)
    );
    assert!(
        String::from_utf8_lossy(&alternate_balance.stdout).contains("10101,Caja,A,false,,,2001,,")
    );

    let alternate_reports =
        configure_alternates(&accounts, &formats, "70101", "-", "-", "-", "2101", "2301");
    assert!(
        alternate_reports.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_reports.stderr)
    );
    assert!(
        String::from_utf8_lossy(&alternate_reports.stdout)
            .contains("70101,Ingresos,G,false,,,,2101,2301")
    );

    let wrong_alternate_balance =
        configure_alternates(&accounts, &formats, "70101", "-", "-", "2001", "-", "-");
    assert_eq!(wrong_alternate_balance.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&wrong_alternate_balance.stderr)
            .contains("alternate balance sheet format is not valid")
    );

    let wrong_table =
        configure_alternates(&accounts, &formats, "10101", "-", "-", "2101", "-", "-");
    assert_eq!(wrong_table.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&wrong_table.stderr)
            .contains("unknown alternate balance sheet format 2101 in table 20")
    );
    fs::remove_dir_all(dir).unwrap();
}
