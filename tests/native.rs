use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn imports_accounts_and_checks_a_native_journal() {
    let dir = std::env::temp_dir().join(format!(
        "contable-native-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let old = dir.join("legacy.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    fs::write(
        &old,
        "_deleted,PCUENTA,PDESCRI,PVTIPCTA,PVNIVEL\nfalse,101,Caja,A,1\nfalse,201,Pasivo,P,2\ntrue,999,Borrada,X,3\n",
    )
    .unwrap();
    let command = |name: &str, paths: &[&std::path::Path]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_contable"));
        c.arg(name).args(paths);
        c.output().unwrap()
    };
    let imported = command("import-accounts", &[&old]);
    assert!(imported.status.success());
    let mut imported_csv = csv::Reader::from_reader(imported.stdout.as_slice());
    assert_eq!(
        imported_csv.headers().unwrap(),
        &csv::StringRecord::from(vec!["code", "name", "type", "legacy_PVNIVEL"])
    );
    assert_eq!(
        imported_csv.records().next().unwrap().unwrap(),
        csv::StringRecord::from(vec!["101", "Caja", "A", "1"])
    );
    fs::write(&accounts, imported.stdout).unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    fs::write(
        &journal,
        format!(
            "{header}2024-02-29,01,000001,PEN,101,D,100.10\n2024-02-29,01,000001,PEN,201,H,100.10\n"
        ),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = command("journal-totals", &[&journal, &accounts]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("101,PEN,100.10,0.00,100.10"));
    assert!(text.contains("201,PEN,0.00,100.10,-100.10"));
    fs::write(
        &journal,
        format!(
            "{header}2024-02-29,01,000001,PEN,101,D,100.10\n2024-02-29,01,000001,PEN,201,H,100.10\n"
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Caja,X\n201,Pasivo,P\n").unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert_eq!(result.status.code(), Some(2));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("title account 101")
    );
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(
        &journal,
        format!("{header}2023-02-29,01,000001,PEN,101,D,100.10\n"),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert_eq!(result.status.code(), Some(2));
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("invalid date")
    );
    fs::write(
        &journal,
        format!("{header}2024-02-29,01,000001,PEN,101,D,100.10\n"),
    )
    .unwrap();
    let result = command("journal-check", &[&journal, &accounts]);
    assert_eq!(result.status.code(), Some(1));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ledger_orders_and_accumulates_by_account_and_currency() {
    let dir = std::env::temp_dir().join(format!(
        "contable-ledger-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(&journal, "date,subjournal,voucher,currency,account,side,amount\n2024-03-02,01,2,PEN,101,H,3.50\n2024-03-02,01,2,PEN,201,D,3.50\n2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n").unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("journal-ledger")
            .arg(&journal)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_reader(result.stdout.as_slice());
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(
        (&rows[0][0], &rows[0][3], &rows[0][8]),
        ("101", "2024-03-01", "10.00")
    );
    assert_eq!(
        (&rows[1][0], &rows[1][3], &rows[1][8]),
        ("101", "2024-03-02", "6.50")
    );
    assert_eq!((&rows[3][0], &rows[3][8]), ("201", "-6.50"));
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n2024-03-01,01,1,PEN,101,D,10.00\n",
    )
    .unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unbalanced voucher")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn consulta_plan_de_cuentas_by_name_and_code() {
    let dir = std::env::temp_dir().join(format!(
        "contable-cuentas-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    fs::write(
        &accounts,
        "code,name\n202,Ventas\n101,Caja en moneda nacional\n102,CAJA chica\n",
    )
    .unwrap();
    let run = |query: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["plan-cuentas", "consultar"])
            .arg(&accounts)
            .arg(query)
            .output()
            .unwrap()
    };
    let result = run("cAjA");
    assert!(result.status.success());
    let mut rows = csv::Reader::from_reader(result.stdout.as_slice());
    let rows: Vec<_> = rows.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][0], "101");
    assert_eq!(&rows[1][0], "102");
    let result = run("202");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("202,Ventas") && !text.contains("101"));
    fs::write(&accounts, "code,name\n101,Caja\n101,Duplicada\n").unwrap();
    let result = run("Caja");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agrega_cuenta_sin_sobrescribir_el_plan() {
    let dir = std::env::temp_dir().join(format!(
        "contable-agregar-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let original = "code,name,type\n101,Caja,A\n";
    fs::write(&accounts, original).unwrap();
    let run = |code: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["plan-cuentas", "agregar"])
            .arg(&accounts)
            .args([code, "Caja chica", "A"])
            .output()
            .unwrap()
    };
    let result = run("102");
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("102,Caja chica,A")
    );
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    let result = run("101");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("duplicate account")
    );
    assert!(!run("123456789").status.success());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agrega_comprobante_validado_sin_modificar_entradas() {
    let dir = std::env::temp_dir().join(format!(
        "contable-comprobante-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let voucher = dir.join("voucher.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    fs::write(&journal, header).unwrap();
    fs::write(
        &voucher,
        format!("{header}2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n"),
    )
    .unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "agregar"])
            .arg(&journal)
            .arg(&voucher)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read_to_string(&journal).unwrap(), header);
    assert_eq!(
        csv::Reader::from_reader(result.stdout.as_slice())
            .records()
            .count(),
        2
    );
    fs::write(&journal, result.stdout).unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("voucher already exists")
    );
    fs::write(&journal, header).unwrap();
    fs::write(
        &voucher,
        format!("{header}2024-03-01,01,1,PEN,101,D,10.00\n"),
    )
    .unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unbalanced voucher")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mantiene_cuentas_y_protege_referencias() {
    let dir = std::env::temp_dir().join(format!(
        "contable-maintain-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let original = "code,name,type,other\n101,Caja,A,conservar\n201,Pasivo,P,otro\n";
    fs::write(&accounts, original).unwrap();
    fs::write(&journal, "account\n101\n").unwrap();
    let run = |action: &str, extra: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_contable"));
        cmd.args(["plan-cuentas", action])
            .arg(&accounts)
            .arg(&journal)
            .args(extra)
            .output()
            .unwrap()
    };
    let result = run("modificar", &["101", "Caja principal", "A"]);
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("101,Caja principal,A,conservar")
    );
    let result = run("modificar", &["101", "Caja", "X"]);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("referenced account")
    );
    let result = run("eliminar", &["101"]);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let result = run("eliminar", &["201"]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(!text.contains("201,Pasivo"));
    assert!(text.contains("101,Caja,A,conservar"));
    assert_eq!(fs::read_to_string(&accounts).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn consulta_y_elimina_comprobante_por_subdiario() {
    let dir = std::env::temp_dir().join(format!(
        "contable-consulta-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let journal = dir.join("journal.csv");
    let original = "subjournal,voucher,account\n01,001,101\n01,001,201\n02,001,301\n";
    fs::write(&journal, original).unwrap();
    let run = |action: &str, sub: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", action])
            .arg(&journal)
            .args([sub, "001"])
            .output()
            .unwrap()
    };
    let result = run("consultar", "01");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(
        text.contains("01,001,101") && text.contains("01,001,201") && !text.contains("02,001,301")
    );
    let result = run("eliminar", "01");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(!text.contains("01,001,") && text.contains("02,001,301"));
    assert_eq!(fs::read_to_string(&journal).unwrap(), original);
    let result = run("eliminar", "03");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn modifica_comprobante_solo_si_esta_balanceado() {
    let dir = std::env::temp_dir().join(format!(
        "contable-voucher-edit-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let replacement = dir.join("replacement.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,P,\n2024-03-02,01,2,P,\n",
    )
    .unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    let original = format!(
        "{header}2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n2024-03-02,01,2,PEN,101,D,5.00\n2024-03-02,01,2,PEN,201,H,5.00\n"
    );
    fs::write(&journal, &original).unwrap();
    fs::write(
        &replacement,
        format!("{header}2024-03-01,01,1,PEN,101,D,20.00\n2024-03-01,01,1,PEN,201,H,20.00\n"),
    )
    .unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "modificar"])
            .arg(&states)
            .arg(&journal)
            .arg(&replacement)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(
        text.contains(",1,PEN,101,D,20.00")
            && !text.contains(",1,PEN,101,D,10.00")
            && text.contains(",2,PEN,101,D,5.00")
    );
    assert_eq!(fs::read_to_string(&journal).unwrap(), original);
    fs::write(
        &replacement,
        format!("{header}2024-03-01,01,1,PEN,101,D,20.00\n"),
    )
    .unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unbalanced voucher")
    );
    fs::write(
        &replacement,
        format!("{header}2024-03-01,01,3,PEN,101,D,20.00\n2024-03-01,01,3,PEN,201,H,20.00\n"),
    )
    .unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("voucher not found")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn finalized_voucher_must_be_reopened_before_modification() {
    let dir = std::env::temp_dir().join(format!(
        "contable-voucher-reopen-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let accounts = dir.join("accounts.csv");
    let states = dir.join("states.csv");
    let pending = dir.join("states-pending.csv");
    let journal = dir.join("journal.csv");
    let replacement = dir.join("replacement.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,F,old-hash\n",
    )
    .unwrap();
    let voucher = "date,subjournal,voucher,currency,account,side,amount\n2024-03-01,01,1,PEN,101,D,20.00\n2024-03-01,01,1,PEN,201,H,20.00\n";
    fs::write(&journal, voucher.replace("20.00", "10.00")).unwrap();
    fs::write(&replacement, voucher).unwrap();
    let modify = |state_path: &Path| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "modificar"])
            .arg(state_path)
            .arg(&journal)
            .arg(&replacement)
            .arg(&accounts)
            .output()
            .unwrap()
    };
    let blocked = modify(&states);
    assert!(!blocked.status.success());
    assert!(blocked.stdout.is_empty());
    assert!(
        String::from_utf8(blocked.stderr)
            .unwrap()
            .contains("reopened before modification")
    );
    let reopened = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "reabrir"])
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(
        reopened.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened.stderr)
    );
    fs::write(&pending, reopened.stdout).unwrap();
    let allowed = modify(&pending);
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    assert!(
        String::from_utf8(allowed.stdout)
            .unwrap()
            .contains(",20.00")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn finaliza_solo_comprobante_pendiente_y_cuadrado() {
    let dir = std::env::temp_dir().join(format!(
        "contable-finalizar-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let states = dir.join("states.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let original = "subjournal,voucher,status,finalized_hash\n01,1,P,\n01,2,F,old\n";
    fs::write(&states, original).unwrap();
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    fs::write(
        &journal,
        format!("{header}2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n"),
    )
    .unwrap();
    let run = |id: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .args(["01", id])
            .output()
            .unwrap()
    };
    let result = run("1");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8(result.stdout).unwrap().contains("01,1,F"));
    assert_eq!(fs::read_to_string(&states).unwrap(), original);
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-02,01,1,P,\n",
    )
    .unwrap();
    let mismatch = run("1");
    assert!(!mismatch.status.success());
    assert!(
        String::from_utf8(mismatch.stderr)
            .unwrap()
            .contains("status date does not match")
    );
    fs::write(&states, original).unwrap();
    let result = run("2");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("not pending")
    );
    fs::write(
        &journal,
        format!("{header}2024-03-01,01,1,PEN,101,D,10.00\n"),
    )
    .unwrap();
    let result = run("1");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("unbalanced voucher")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn verifica_mes_y_no_omite_comprobantes_pendientes() {
    let dir = std::env::temp_dir().join(format!(
        "contable-consolidar-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let states = dir.join("states.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    let head = "date,subjournal,voucher,currency,account,side,amount\n";
    fs::write(
        &journal,
        format!("{head}2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n"),
    )
    .unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "verificar"])
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg("2024-03")
            .output()
            .unwrap()
    };
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,P,\n",
    )
    .unwrap();
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let finalized = String::from_utf8(finalized.stdout).unwrap();
    fs::write(&states, &finalized).unwrap();
    let result = run();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8(result.stdout).unwrap().contains("01,1,F"));
    fs::write(&states, format!("{finalized}2024-03-02,01,2,P,\n")).unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("pending voucher 01/2")
    );
    fs::write(&states, format!("{finalized}2024-03-02,01,2,F,missing\n")).unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("missing details for voucher 01/2")
    );
    fs::write(&states, &finalized).unwrap();
    fs::write(
        &journal,
        format!("{head}2024-03-01,01,1,PEN,101,D,20.00\n2024-03-01,01,1,PEN,201,H,20.00\n"),
    )
    .unwrap();
    let result = run();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(
        String::from_utf8(result.stderr)
            .unwrap()
            .contains("changed since finalization")
    );
    let reopened = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "reabrir"])
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(reopened.status.success());
    fs::write(&states, reopened.stdout).unwrap();
    let finalized_again = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(finalized_again.status.success());
    fs::write(&states, finalized_again.stdout).unwrap();
    assert!(run().status.success());
    fs::remove_dir_all(dir).unwrap();
}
