use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn write_subjournals(dir: &Path) -> PathBuf {
    let path = dir.join("subjournals.csv");
    fs::write(
        &path,
        concat!(
            "code,name\n",
            "00,Opening entry\n",
            "01,General\n",
            "11,Purchases\n",
            "55,Exchange adjustment\n",
            "56,Exchange difference\n",
            "92,Other opening entry\n",
            "99,Closing entry\n",
        ),
    )
    .unwrap();
    path
}

fn assert_consolidation_record(output: &[u8], month: &str, status: &str, kind: &str) {
    let mut reader = csv::Reader::from_reader(output);
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "month",
            "status",
            "date",
            "time",
            "user",
            "type",
            "snapshot_sha256"
        ]
    );
    let row = reader.records().next().unwrap().unwrap();
    assert_eq!(&row[0], month);
    assert_eq!(&row[1], status);
    let date_format =
        time::format_description::parse_borrowed::<3>("[year]-[month]-[day]").unwrap();
    let time_format =
        time::format_description::parse_borrowed::<3>("[hour]:[minute]:[second]").unwrap();
    assert!(time::Date::parse(&row[2], &date_format).is_ok());
    assert!(time::Time::parse(&row[3], &time_format).is_ok());
    assert!(!row[4].is_empty());
    assert_eq!(&row[5], kind);
    if kind == "REAPERTURA" {
        assert!(row[6].is_empty());
    } else {
        assert_eq!(row[6].len(), 64);
        assert!(
            row[6]
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
    }
}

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
    let imported_headers = imported_csv.headers().unwrap().clone();
    assert_eq!(
        &imported_headers,
        &csv::StringRecord::from(vec![
            "code",
            "name",
            "type",
            "requires_cost_center",
            "registration_mode",
            "debit_destination",
            "credit_destination",
            "balance_level",
            "annex_type",
            "reference_annex_type",
            "requires_document_reference",
            "requires_due_date",
            "requires_document_reference_2",
            "reference_currency",
            "bank_reconciliation",
            "requires_area",
            "inflation_adjustment",
            "balance_sheet_format",
            "income_function_format",
            "income_nature_format",
            "cost_format",
            "alternate_income_expenses_format",
            "alternate_costs_format",
            "alternate_balance_sheet_format",
            "alternate_income_function_format",
            "alternate_income_nature_format",
            "tax_rate_type",
            "requires_payment_method",
            "goods_services_type",
        ])
    );
    let imported_account = imported_csv.records().next().unwrap().unwrap();
    assert_eq!(&imported_account[0], "101");
    assert_eq!(&imported_account[1], "Caja");
    assert_eq!(&imported_account[2], "A");
    let balance_level = control_index(&imported_headers, "balance_level");
    assert_eq!(&imported_account[balance_level], "1");
    assert!(
        imported_account
            .iter()
            .enumerate()
            .all(|(index, value)| index < 5 || index == balance_level || value.is_empty())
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
fn imports_and_configures_chart_reference_controls() {
    let dir = std::env::temp_dir().join(format!(
        "contable-chart-controls-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let legacy = dir.join("legacy.csv");
    let accounts = dir.join("accounts.csv");
    let types = dir.join("types.csv");
    fs::write(
        &legacy,
        "_deleted,PCUENTA,PDESCRI,PVTIPCTA,PVNIVEL,PVANEXO,PVANEXO2,PVDOCREF,PVFECVEN,PVDOCRE2,PMONREF,PVCONBAN,PVCENCOS,PVAREA,PVCTAAJU,PFORBAL,PFORGYP,PFORGNA,PFORRE1,PFOR01,PFOR02,PFOR03,PFOR04,PFOR05\nfalse,10101,Caja,A,3,C,,S,N,,MN,N,N,S,S,01,,,,B023,1001,ALT20,ALT21,ALT23\nfalse,201,Pasivo,P,2,,C,S,N,,US,S,S,N,N,02,,,,,,,,\nfalse,301,Resumen,X,,,,N,N,,,N,N,N,N,03,,,,,,,,\ntrue,999,Borrada,X,3,C,,S,N,,MN,N,N,N,N,99,,,,,,,,\n",
    )
    .unwrap();
    fs::write(&types, "code,name\nC,Clientes\nP,Proveedores\n").unwrap();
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
    let mut imported_csv = csv::Reader::from_reader(imported.stdout.as_slice());
    let headers = imported_csv.headers().unwrap().clone();
    let rows: Vec<_> = imported_csv.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 3);
    assert!(!headers.iter().any(|header| header == "legacy_PFOR03"));
    assert!(!headers.iter().any(|header| header == "legacy_PFOR04"));
    assert!(!headers.iter().any(|header| header == "legacy_PFOR05"));
    let control = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let balance_format = control("balance_sheet_format");
    assert_eq!(
        [
            &rows[0][control("balance_level")],
            &rows[0][control("annex_type")],
            &rows[0][control("requires_document_reference")],
            &rows[0][control("reference_currency")],
            &rows[0][control("bank_reconciliation")],
            &rows[0][control("requires_area")],
            &rows[0][control("inflation_adjustment")],
            &rows[0][balance_format],
        ],
        ["3", "C", "S", "MN", "N", "S", "S", "01"]
    );
    assert_eq!(&rows[0][control("requires_cost_center")], "false");
    assert_eq!(
        &rows[0][control("alternate_income_expenses_format")],
        "B023"
    );
    assert_eq!(&rows[0][control("alternate_costs_format")], "1001");
    assert_eq!(&rows[0][control("alternate_balance_sheet_format")], "ALT20");
    assert_eq!(
        &rows[0][control("alternate_income_function_format")],
        "ALT21"
    );
    assert_eq!(&rows[0][control("alternate_income_nature_format")], "ALT23");
    assert_eq!(&rows[1][control("alternate_balance_sheet_format")], "");
    assert_eq!(&rows[1][control("alternate_income_function_format")], "");
    assert_eq!(&rows[1][control("alternate_income_nature_format")], "");
    assert_eq!(&rows[1][control("balance_level")], "2");
    assert_eq!(&rows[1][control("annex_type")], "");
    assert_eq!(&rows[1][control("bank_reconciliation")], "S");
    assert_eq!(&rows[1][control("requires_area")], "N");
    assert_eq!(&rows[1][control("inflation_adjustment")], "N");
    assert_eq!(&rows[1][control("requires_cost_center")], "true");
    fs::write(&accounts, imported.stdout).unwrap();

    let configured = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "plan-cuentas",
            "configurar-control",
            accounts.to_str().unwrap(),
            types.to_str().unwrap(),
            "10101",
            "2",
            "P",
            "C",
            "S",
            "S",
            "N",
            "US",
            "N",
            "S",
            "N",
            "N",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        configured.status.success(),
        "{}",
        String::from_utf8_lossy(&configured.stderr)
    );
    let mut configured_csv = csv::Reader::from_reader(configured.stdout.as_slice());
    let headers = configured_csv.headers().unwrap().clone();
    let row = configured_csv.records().next().unwrap().unwrap();
    assert_eq!(&row[control_index(&headers, "balance_level")], "2");
    assert_eq!(&row[control_index(&headers, "annex_type")], "P");
    assert_eq!(&row[control_index(&headers, "reference_annex_type")], "C");
    assert_eq!(
        &row[control_index(&headers, "requires_document_reference")],
        "S"
    );
    assert_eq!(&row[control_index(&headers, "requires_due_date")], "S");
    assert_eq!(&row[control_index(&headers, "reference_currency")], "US");
    assert_eq!(&row[control_index(&headers, "bank_reconciliation")], "N");
    assert_eq!(&row[control_index(&headers, "requires_area")], "S");
    assert_eq!(&row[control_index(&headers, "inflation_adjustment")], "N");
    assert_eq!(&row[control_index(&headers, "balance_sheet_format")], "01");

    let invalid = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "plan-cuentas",
            "configurar-control",
            accounts.to_str().unwrap(),
            types.to_str().unwrap(),
            "10101",
            "3",
            "C",
            "-",
            "N",
            "N",
            "N",
            "MN",
            "N",
            "S",
            "N",
            "N",
            "-",
        ])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&invalid.stderr)
            .contains("balance level 3 requires document reference S")
    );

    let missing_annex = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "plan-cuentas",
            "configurar-control",
            accounts.to_str().unwrap(),
            types.to_str().unwrap(),
            "10101",
            "2",
            "-",
            "-",
            "S",
            "N",
            "N",
            "MN",
            "N",
            "N",
            "N",
            "N",
            "-",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_annex.status.code(), Some(1));
    assert!(missing_annex.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&missing_annex.stderr)
            .contains("balance levels 2 and 3 require an annex type")
    );

    let area_for_cost_report = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "plan-cuentas",
            "configurar-control",
            accounts.to_str().unwrap(),
            types.to_str().unwrap(),
            "201",
            "-",
            "-",
            "-",
            "N",
            "N",
            "N",
            "-",
            "N",
            "S",
            "N",
            "N",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        area_for_cost_report.status.success(),
        "{}",
        String::from_utf8_lossy(&area_for_cost_report.stderr)
    );
    let mut area_accounts = csv::Reader::from_reader(area_for_cost_report.stdout.as_slice());
    let area_headers = area_accounts.headers().unwrap().clone();
    let area_row = area_accounts
        .records()
        .map(Result::unwrap)
        .find(|row| &row[control_index(&area_headers, "code")] == "201")
        .unwrap();
    assert_eq!(
        &area_row[control_index(&area_headers, "requires_area")],
        "S"
    );
    fs::remove_dir_all(dir).unwrap();
}

fn control_index(headers: &csv::StringRecord, name: &str) -> usize {
    headers.iter().position(|header| header == name).unwrap()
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
fn configures_account_destinations_and_manual_entry_rules() {
    let dir = std::env::temp_dir().join(format!(
        "contable-account-settings-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let subjournals = write_subjournals(&dir);
    let accounts = dir.join("accounts.csv");
    let fixed = dir.join("accounts-fixed.csv");
    let cost_center = dir.join("accounts-cost-center.csv");
    let automatic = dir.join("accounts-automatic.csv");
    let journal = dir.join("journal.csv");
    let periods = dir.join("periods.csv");
    let rates = dir.join("rates.csv");
    let centers = dir.join("centers.csv");
    let voucher = dir.join("voucher.csv");
    fs::write(
        &accounts,
        "code,name,type\n101,Costo,G\n201,Inventario,A\n301,Transferencia,P\n401,Titulo,X\n",
    )
    .unwrap();
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();
    let configure = |input: &Path, required: &str, mode: &str, debit: &str, credit: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["plan-cuentas", "configurar"])
            .arg(input)
            .args(["101", required, mode, debit, credit])
            .output()
            .unwrap()
    };
    let configured = configure(&accounts, "false", "M", "201", "301");
    assert!(
        configured.status.success(),
        "{}",
        String::from_utf8_lossy(&configured.stderr)
    );
    fs::write(&fixed, &configured.stdout).unwrap();
    let configured_csv = String::from_utf8(configured.stdout).unwrap();
    assert!(
        configured_csv.contains(
            "requires_cost_center,registration_mode,debit_destination,credit_destination"
        )
    );
    assert!(configured_csv.contains("101,Costo,G,false,M,201,301"));

    let conflict = configure(&fixed, "true", "M", "201", "301");
    assert!(
        conflict.status.success(),
        "{}",
        String::from_utf8_lossy(&conflict.stderr)
    );
    assert!(String::from_utf8_lossy(&conflict.stdout).contains("101,Costo,G,true,M,201,301"));
    let title_destination = configure(&fixed, "false", "M", "401", "-");
    assert!(!title_destination.status.success());
    assert!(String::from_utf8_lossy(&title_destination.stderr).contains("title destination"));
    let self_destination = configure(&fixed, "false", "M", "101", "-");
    assert!(!self_destination.status.success());
    assert!(String::from_utf8_lossy(&self_destination.stderr).contains("own destination"));

    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    let make_title = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "modificar"])
        .arg(&fixed)
        .arg(&journal)
        .args(["101", "Costo título", "X"])
        .output()
        .unwrap();
    assert!(!make_title.status.success());
    assert!(String::from_utf8_lossy(&make_title.stderr).contains("posting settings"));

    let delete_destination = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["plan-cuentas", "eliminar"])
        .arg(&fixed)
        .arg(&journal)
        .arg("201")
        .output()
        .unwrap();
    assert!(!delete_destination.status.success());
    assert!(String::from_utf8_lossy(&delete_destination.stderr).contains("referenced account"));

    let configured = configure(&fixed, "true", "M", "-", "-");
    assert!(configured.status.success());
    fs::write(&cost_center, configured.stdout).unwrap();
    let details = "date,subjournal,voucher,currency,account,cost_center,side,amount\n2024-03-01,01,1,PEN,101,,D,10.00\n2024-03-01,01,1,PEN,201,,H,10.00\n";
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,cost_center,side,amount\n",
    )
    .unwrap();
    fs::write(&voucher, details).unwrap();
    let add = |chart: &Path, voucher_path: &Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
        command
            .args(["comprobantes", "agregar"])
            .arg(&periods)
            .arg(&journal)
            .arg(voucher_path)
            .arg(chart)
            .arg(&subjournals);
        if centers.exists() {
            command.arg(&centers);
        }
        command.output().unwrap()
    };
    let missing_center = add(&cost_center, &voucher);
    assert!(!missing_center.status.success());
    assert!(String::from_utf8_lossy(&missing_center.stderr).contains("requires a cost center"));

    let details_with_center = details.replace(",101,,D,", ",101,010,D,");
    fs::write(&voucher, &details_with_center).unwrap();
    let missing_table = add(&cost_center, &voucher);
    assert!(!missing_table.status.success());
    assert!(String::from_utf8_lossy(&missing_table.stderr).contains("cost center CSV is required"));
    fs::write(&centers, "code,name\n010,Administración\n").unwrap();
    fs::write(&voucher, details.replace(",101,,D,", ",101,999,D,")).unwrap();
    let unknown_center = add(&cost_center, &voucher);
    assert!(!unknown_center.status.success());
    assert!(String::from_utf8_lossy(&unknown_center.stderr).contains("unknown cost center 999"));
    fs::write(&voucher, &details_with_center).unwrap();
    let allowed = add(&cost_center, &voucher);
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    let center_on_unconfigured_account = details_with_center.replace(",201,,H,", ",201,010,H,");
    fs::write(&voucher, center_on_unconfigured_account).unwrap();
    let rejected = add(&cost_center, &voucher);
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("account 201 is not configured for cost centers")
    );
    fs::write(&voucher, &details_with_center).unwrap();
    let configured = configure(&cost_center, "true", "A", "-", "-");
    assert!(configured.status.success());
    fs::write(&automatic, configured.stdout).unwrap();
    let blocked = add(&automatic, &voucher);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("account 101 is automatic"));
    fs::write(&journal, &allowed.stdout).unwrap();

    let states = dir.join("states.csv");
    fs::write(
        &states,
        "subjournal,voucher,status,date,finalized_hash\n01,1,P,2024-03-01,\n",
    )
    .unwrap();
    let edit_blocked = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "modificar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&voucher)
        .arg(&automatic)
        .arg(&subjournals)
        .arg(&centers)
        .output()
        .unwrap();
    assert!(!edit_blocked.status.success());
    assert!(
        String::from_utf8_lossy(&edit_blocked.stderr).contains("account 101 is automatic"),
        "{}",
        String::from_utf8_lossy(&edit_blocked.stderr)
    );

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&cost_center)
        .args(["01", "1"])
        .arg(&centers)
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let finalized_states = dir.join("states-final.csv");
    fs::write(&finalized_states, &finalized.stdout).unwrap();
    let missing_table = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "verificar"])
        .arg(&finalized_states)
        .arg(&journal)
        .arg(&cost_center)
        .arg(&rates)
        .arg("2024-03")
        .output()
        .unwrap();
    assert!(!missing_table.status.success());
    assert!(String::from_utf8_lossy(&missing_table.stderr).contains("cost center CSV is required"));
    let verified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "verificar"])
        .arg(&finalized_states)
        .arg(&journal)
        .arg(&cost_center)
        .arg(&rates)
        .arg("2024-03")
        .arg(&centers)
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}",
        String::from_utf8_lossy(&verified.stderr)
    );
    let closed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&periods)
        .arg(&finalized_states)
        .arg(&journal)
        .arg(&cost_center)
        .arg(&rates)
        .arg("2024-03")
        .arg(&centers)
        .output()
        .unwrap();
    assert!(closed.status.success());
    assert!(String::from_utf8_lossy(&closed.stdout).contains("2024-03,D"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn manages_cost_centers_and_protects_journal_references() {
    let dir = std::env::temp_dir().join(format!(
        "contable-centers-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let centers = dir.join("centers.csv");
    let journal = dir.join("journal.csv");
    let transfers = dir.join("transfers.csv");
    fs::write(&centers, "code,name\n010,Administración\n").unwrap();
    fs::write(
        &transfers,
        "cost_center,debit_account,credit_account,factor\n020,901101,791101,100\n",
    )
    .unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,cost_center,side,amount,_deleted\n2024-03-01,01,1,PEN,101,010,D,10.00,false\n",
    )
    .unwrap();
    let call = |action: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["centros-costo", action])
            .arg(&centers)
            .args(args)
            .output()
            .unwrap()
    };
    let added = call("agregar", &["020", "Almacén"]);
    assert!(added.status.success());
    assert!(String::from_utf8_lossy(&added.stdout).contains("020,Almacén"));
    assert_eq!(
        fs::read_to_string(&centers).unwrap(),
        "code,name\n010,Administración\n"
    );
    fs::write(&centers, &added.stdout).unwrap();
    let listed = call("listar", &["almac"]);
    assert!(listed.status.success());
    assert!(String::from_utf8_lossy(&listed.stdout).contains("020,Almacén"));
    let modified = call("modificar", &["020", "Depósito"]);
    assert!(modified.status.success());
    assert!(String::from_utf8_lossy(&modified.stdout).contains("020,Depósito"));
    fs::write(&centers, &modified.stdout).unwrap();
    let additional = call("agregar", &["030", "Servicios"]);
    assert!(additional.status.success());
    fs::write(&centers, &additional.stdout).unwrap();
    let duplicate = call("agregar", &["010", "Duplicado"]);
    assert!(!duplicate.status.success());
    let long_code = call("agregar", &["1234567", "Largo"]);
    assert!(!long_code.status.success());
    let long_name = "x".repeat(61);
    let long_name_add = call("agregar", &["030", &long_name]);
    assert!(!long_name_add.status.success());
    let long_name_modify = call("modificar", &["010", &long_name]);
    assert!(!long_name_modify.status.success());

    let referenced = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["centros-costo", "eliminar"])
        .arg(&centers)
        .arg(&journal)
        .arg(&transfers)
        .arg("010")
        .output()
        .unwrap();
    assert!(!referenced.status.success());
    assert!(String::from_utf8_lossy(&referenced.stderr).contains("used by the journal"));

    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,cost_center,side,amount,_deleted\n2024-03-01,01,1,PEN,101,010,D,10.00,true\n",
    )
    .unwrap();
    let deleted_reference = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["centros-costo", "eliminar"])
        .arg(&centers)
        .arg(&journal)
        .arg(&transfers)
        .arg("010")
        .output()
        .unwrap();
    assert!(
        deleted_reference.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted_reference.stderr)
    );
    fs::write(&centers, &deleted_reference.stdout).unwrap();

    let unreferenced = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["centros-costo", "eliminar"])
        .arg(&centers)
        .arg(&journal)
        .arg(&transfers)
        .arg("020")
        .output()
        .unwrap();
    assert!(!unreferenced.status.success());
    assert!(String::from_utf8_lossy(&unreferenced.stderr).contains("used by the transfer table"));

    fs::write(
        &transfers,
        "cost_center,debit_account,credit_account,factor\n",
    )
    .unwrap();
    let unreferenced = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["centros-costo", "eliminar"])
        .arg(&centers)
        .arg(&journal)
        .arg(&transfers)
        .arg("020")
        .output()
        .unwrap();
    assert!(unreferenced.status.success());
    assert!(!String::from_utf8_lossy(&unreferenced.stdout).contains("020,"));
    fs::write(&centers, &unreferenced.stdout).unwrap();
    let no_transfer_table = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["centros-costo", "eliminar"])
        .arg(&centers)
        .arg(&journal)
        .arg("-")
        .arg("030")
        .output()
        .unwrap();
    assert!(no_transfer_table.status.success());
    assert!(!String::from_utf8_lossy(&no_transfer_table.stdout).contains("030,"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn manages_transfer_table_with_validated_accounts_and_centers() {
    let dir = std::env::temp_dir().join(format!(
        "contable-transfers-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let transfers = dir.join("transfers.csv");
    let centers = dir.join("centers.csv");
    let accounts = dir.join("accounts.csv");
    fs::write(
        &transfers,
        "cost_center,debit_account,credit_account,factor\n",
    )
    .unwrap();
    fs::write(&centers, "code,name\n010,Administración\n").unwrap();
    fs::write(
        &accounts,
        "code,name,type\n601000,Costos,G\n901000,Destino,G\n902000,Destino alterno,G\n791000,Abono,P\n790001,Título,X\n",
    )
    .unwrap();
    let call = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(arguments)
            .output()
            .unwrap()
    };

    let added = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
        "901000",
        "791000",
        "100",
    ]);
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    assert_eq!(
        fs::read_to_string(&transfers).unwrap(),
        "cost_center,debit_account,credit_account,factor\n"
    );
    fs::write(&transfers, &added.stdout).unwrap();

    let listed = call(&[
        "transferencias",
        "listar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
    ]);
    assert!(listed.status.success());
    assert!(String::from_utf8_lossy(&listed.stdout).contains("1,010,901000,791000,100"));

    let unknown_center = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "999",
        "901000",
        "791000",
        "100",
    ]);
    assert!(!unknown_center.status.success());
    let wrong_debit = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
        "601000",
        "791000",
        "100",
    ]);
    assert!(!wrong_debit.status.success());
    assert!(String::from_utf8_lossy(&wrong_debit.stderr).contains("must belong to element 9"));
    let wrong_credit = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
        "901000",
        "902000",
        "100",
    ]);
    assert!(!wrong_credit.status.success());
    assert!(String::from_utf8_lossy(&wrong_credit.stderr).contains("must belong to account 79"));
    let title_credit = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
        "901000",
        "790001",
        "100",
    ]);
    assert!(!title_credit.status.success());
    assert!(String::from_utf8_lossy(&title_credit.stderr).contains("title account"));
    let excessive_factor = call(&[
        "transferencias",
        "agregar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "010",
        "901000",
        "791000",
        "101",
    ]);
    assert!(!excessive_factor.status.success());

    let modified = call(&[
        "transferencias",
        "modificar",
        transfers.to_str().unwrap(),
        centers.to_str().unwrap(),
        accounts.to_str().unwrap(),
        "1",
        "010",
        "902000",
        "791000",
        "50",
    ]);
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    assert!(String::from_utf8_lossy(&modified.stdout).contains("010,902000,791000,50"));
    fs::write(&transfers, &modified.stdout).unwrap();
    let deleted = call(&[
        "transferencias",
        "eliminar",
        transfers.to_str().unwrap(),
        "1",
    ]);
    assert!(deleted.status.success());
    assert_eq!(
        String::from_utf8_lossy(&deleted.stdout),
        "cost_center,debit_account,credit_account,factor\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn adds_auto_numbered_vouchers_and_advances_the_counter_csv() {
    let dir = std::env::temp_dir().join(format!(
        "contable-auto-number-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let subjournals = write_subjournals(&dir);
    let periods = dir.join("periods.csv");
    let journal = dir.join("journal.csv");
    let voucher = dir.join("voucher.csv");
    let accounts = dir.join("accounts.csv");
    let numbering = dir.join("numbering.csv");
    let journal_one = dir.join("journal-one.csv");
    let numbering_one = dir.join("numbering-one.csv");
    let journal_two = dir.join("journal-two.csv");
    let numbering_two = dir.join("numbering-two.csv");
    let journal_collision = dir.join("journal-collision.csv");
    let numbering_collision = dir.join("numbering-collision.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        "date,subjournal,voucher,currency,account,side,amount\n2024-03-01,01,AUTO,PEN,101,D,10.00\n2024-03-01,01,AUTO,PEN,201,H,10.00\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Capital,P\n").unwrap();
    let add_auto = |journal_input: &Path,
                    numbering_input: &Path,
                    journal_output: &Path,
                    numbering_output: &Path| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "agregar-auto"])
            .arg(&periods)
            .arg(journal_input)
            .arg(&voucher)
            .arg(&accounts)
            .arg(numbering_input)
            .arg(journal_output)
            .arg(numbering_output)
            .arg(&subjournals)
            .output()
            .unwrap()
    };

    let first = add_auto(&journal, &numbering, &journal_one, &numbering_one);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("01,030001"));
    let first_journal = fs::read_to_string(&journal_one).unwrap();
    assert!(first_journal.contains("2024-03-01,01,030001,PEN,101,D,10.00"));
    assert!(first_journal.contains("2024-03-01,01,030001,PEN,201,H,10.00"));
    assert_eq!(
        fs::read_to_string(&numbering_one).unwrap(),
        "month,subjournal,last_number\n2024-03,01,0001\n"
    );
    assert!(!numbering.exists());

    let second = add_auto(&journal_one, &numbering_one, &journal_two, &numbering_two);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(String::from_utf8_lossy(&second.stdout).contains("01,030002"));
    assert!(
        fs::read_to_string(&journal_two)
            .unwrap()
            .contains("2024-03-01,01,030002,PEN,101,D,10.00")
    );
    assert!(
        fs::read_to_string(&numbering_two)
            .unwrap()
            .contains("2024-03,01,0002")
    );

    let collision = add_auto(
        &journal_one,
        &numbering,
        &journal_collision,
        &numbering_collision,
    );
    assert!(!collision.status.success());
    assert!(String::from_utf8_lossy(&collision.stderr).contains("voucher already exists"));
    assert!(!journal_collision.exists());
    assert!(!numbering_collision.exists());

    fs::write(&numbering_collision, "preserve\n").unwrap();
    let occupied_output = add_auto(
        &journal,
        &numbering,
        &journal_collision,
        &numbering_collision,
    );
    assert!(!occupied_output.status.success());
    assert!(!journal_collision.exists());
    assert_eq!(
        fs::read_to_string(&numbering_collision).unwrap(),
        "preserve\n"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn maintains_voucher_numbering_counters_by_period_and_subjournal() {
    let dir = std::env::temp_dir().join(format!(
        "contable-numbering-table-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let numbering = dir.join("numbering.csv");
    let subjournals = dir.join("subjournals.csv");
    fs::write(&numbering, "month,subjournal,last_number\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    let add = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "agregar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2024-03", "01", "0000"])
        .output()
        .unwrap();
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );
    assert_eq!(
        fs::read_to_string(&numbering).unwrap(),
        "month,subjournal,last_number\n"
    );
    fs::write(&numbering, &add.stdout).unwrap();

    let duplicate = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "agregar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2024-03", "01", "0000"])
        .output()
        .unwrap();
    assert!(!duplicate.status.success());
    let listed = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "listar"])
        .arg(&numbering)
        .arg("2024-03")
        .output()
        .unwrap();
    assert!(listed.status.success());
    assert!(String::from_utf8_lossy(&listed.stdout).contains("2024-03,01,0000"));

    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "modificar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2024-03", "01", "0012"])
        .output()
        .unwrap();
    assert!(modified.status.success());
    assert!(String::from_utf8_lossy(&modified.stdout).contains("2024-03,01,0012"));
    fs::write(&numbering, &modified.stdout).unwrap();

    let listed_number = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "listar"])
        .arg(&numbering)
        .arg("0012")
        .output()
        .unwrap();
    assert!(listed_number.status.success());
    assert!(String::from_utf8_lossy(&listed_number.stdout).contains("2024-03,01,0012"));

    let invalid_month = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "agregar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2024-13", "01", "0000"])
        .output()
        .unwrap();
    assert!(!invalid_month.status.success());
    let deleted = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["numeracion-comprobantes", "eliminar"])
        .arg(&numbering)
        .arg(&subjournals)
        .args(["2024-03", "01"])
        .output()
        .unwrap();
    assert!(deleted.status.success());
    assert_eq!(
        String::from_utf8_lossy(&deleted.stdout),
        "month,subjournal,last_number\n"
    );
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
    let subjournals = write_subjournals(&dir);
    let periods = dir.join("periods.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let voucher = dir.join("voucher.csv");
    fs::write(&periods, "month,status\n").unwrap();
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
            .arg(&periods)
            .arg(&journal)
            .arg(&voucher)
            .arg(&accounts)
            .arg(&subjournals)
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
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let journal_new = dir.join("journal-new.csv");
    let states_new = dir.join("states-new.csv");
    let original = "date,subjournal,voucher,account\n2024-03-01,01,001,101\n2024-03-01,01,001,201\n2024-03-01,02,001,301\n";
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,001,P,\n2024-03-01,02,001,P,\n",
    )
    .unwrap();
    fs::write(&journal, original).unwrap();
    let run = |action: &str, sub: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
        command.args(["comprobantes", action]);
        if action == "eliminar" {
            command.arg(&periods).arg(&states);
        }
        command.arg(&journal).args([sub, "001"]);
        if action == "eliminar" {
            command.arg(&journal_new).arg(&states_new);
        }
        command.output().unwrap()
    };
    let result = run("consultar", "01");
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(
        text.contains("01,001,101") && text.contains("01,001,201") && !text.contains("02,001,301")
    );
    let result = run("eliminar", "01");
    assert!(result.status.success());
    assert!(result.stdout.is_empty());
    let text = fs::read_to_string(&journal_new).unwrap();
    assert!(!text.contains("01,001,") && text.contains("02,001,301"));
    assert_eq!(
        fs::read_to_string(&states_new).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,02,001,P,\n"
    );
    assert_eq!(fs::read_to_string(&journal).unwrap(), original);
    assert!(fs::read_to_string(&states).unwrap().contains("01,001,P"));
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
    let subjournals = write_subjournals(&dir);
    let periods = dir.join("periods.csv");
    let accounts = dir.join("accounts.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let replacement = dir.join("replacement.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(&periods, "month,status\n").unwrap();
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
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&replacement)
            .arg(&accounts)
            .arg(&subjournals)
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
    let subjournals = write_subjournals(&dir);
    let periods = dir.join("periods.csv");
    let accounts = dir.join("accounts.csv");
    let states = dir.join("states.csv");
    let pending = dir.join("states-pending.csv");
    let journal = dir.join("journal.csv");
    let replacement = dir.join("replacement.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(&periods, "month,status\n").unwrap();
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
            .arg(&periods)
            .arg(state_path)
            .arg(&journal)
            .arg(&replacement)
            .arg(&accounts)
            .arg(&subjournals)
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
        .arg(&periods)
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
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let original = "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,P,\n2024-03-02,01,2,F,old\n";
    fs::write(&periods, "month,status\n").unwrap();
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
            .arg(&periods)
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
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let rates = dir.join("rates.csv");
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-02,US,3.70,3.80\n").unwrap();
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
            .arg(&rates)
            .arg("2024-03")
            .output()
            .unwrap()
    };
    let missing_rate = run();
    assert!(!missing_rate.status.success());
    assert!(missing_rate.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&missing_rate.stderr)
            .contains("missing US exchange rate for first day of 2024-03")
    );
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();
    let close = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "definitivo"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg(&rates)
            .arg("2024-03")
            .output()
            .unwrap()
    };
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,P,\n",
    )
    .unwrap();
    let blocked_close = close();
    assert!(!blocked_close.status.success());
    assert!(blocked_close.stdout.is_empty());
    assert!(String::from_utf8_lossy(&blocked_close.stderr).contains("pending voucher 01/1"));
    assert_eq!(fs::read_to_string(&periods).unwrap(), "month,status\n");
    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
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
        .arg(&periods)
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(reopened.status.success());
    fs::write(&states, reopened.stdout).unwrap();
    let finalized_again = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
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

#[test]
fn previo_keeps_month_open_definitivo_closes_and_reapertura_unlocks_it() {
    let dir = std::env::temp_dir().join(format!(
        "contable-close-month-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let subjournals = write_subjournals(&dir);
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let pending = dir.join("states-pending.csv");
    let pending_closed = dir.join("states-pending-closed.csv");
    let accounts = dir.join("accounts.csv");
    let journal = dir.join("journal.csv");
    let rates = dir.join("rates.csv");
    let replacement = dir.join("replacement.csv");
    let new_voucher = dir.join("new-voucher.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-03-01,US,3.70,3.80\n").unwrap();
    fs::write(&accounts, "code,name,type\n101,Caja,A\n201,Pasivo,P\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-03-01,01,1,P,\n",
    )
    .unwrap();
    let header = "date,subjournal,voucher,currency,account,side,amount\n";
    let voucher =
        format!("{header}2024-03-01,01,1,PEN,101,D,10.00\n2024-03-01,01,1,PEN,201,H,10.00\n");
    fs::write(&journal, &voucher).unwrap();
    fs::write(
        &replacement,
        format!("{header}2024-03-01,01,1,PEN,101,D,11.00\n2024-03-01,01,1,PEN,201,H,11.00\n"),
    )
    .unwrap();
    fs::write(
        &new_voucher,
        format!("{header}2024-03-02,01,2,PEN,101,D,5.00\n2024-03-02,01,2,PEN,201,H,5.00\n"),
    )
    .unwrap();

    let finalize = |state_path: &Path, journal_path: &Path| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&periods)
            .arg(state_path)
            .arg(journal_path)
            .arg(&accounts)
            .args(["01", "1"])
            .output()
            .unwrap()
    };
    let consolidate = |mode: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", mode])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg(&rates)
            .arg("2024-03")
            .output()
            .unwrap()
    };
    let add = || {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "agregar"])
            .arg(&periods)
            .arg(&journal)
            .arg(&new_voucher)
            .arg(&accounts)
            .arg(&subjournals)
            .output()
            .unwrap()
    };

    let finalized = finalize(&states, &journal);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();
    let reopened_before_close = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "reabrir"])
        .arg(&periods)
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(reopened_before_close.status.success());
    fs::write(&pending_closed, reopened_before_close.stdout).unwrap();

    let preview = consolidate("previo");
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert_consolidation_record(&preview.stdout, "2024-03", "P", "PREVIO");
    assert_eq!(fs::read_to_string(&periods).unwrap(), "month,status\n");
    fs::write(&periods, preview.stdout).unwrap();
    assert!(add().status.success());

    let definitive = consolidate("definitivo");
    assert!(
        definitive.status.success(),
        "{}",
        String::from_utf8_lossy(&definitive.stderr)
    );
    assert_consolidation_record(&definitive.stdout, "2024-03", "D", "DEFINITIVO");
    fs::write(&periods, "month,status\n2024-03,D\n2024-04,P\n").unwrap();

    let closed_add = add();
    assert!(!closed_add.status.success());
    assert!(
        String::from_utf8_lossy(&closed_add.stderr).contains("accounting month 2024-03 is closed")
    );
    let closed_finalize = finalize(&pending_closed, &journal);
    assert!(!closed_finalize.status.success());
    assert!(closed_finalize.stdout.is_empty());
    assert!(String::from_utf8_lossy(&closed_finalize.stderr).contains("is closed"));
    let closed_modify = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "modificar"])
        .arg(&periods)
        .arg(&pending_closed)
        .arg(&journal)
        .arg(&replacement)
        .arg(&accounts)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(!closed_modify.status.success());
    assert!(String::from_utf8_lossy(&closed_modify.stderr).contains("is closed"));
    let closed_delete = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "eliminar"])
        .arg(&periods)
        .arg(&pending_closed)
        .arg(&journal)
        .args(["01", "1"])
        .arg(dir.join("journal-deleted.csv"))
        .arg(dir.join("states-deleted.csv"))
        .output()
        .unwrap();
    assert!(!closed_delete.status.success());
    assert!(String::from_utf8_lossy(&closed_delete.stderr).contains("is closed"));
    let closed_reopen_voucher = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "reabrir"])
        .arg(&periods)
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(!closed_reopen_voucher.status.success());
    assert!(String::from_utf8_lossy(&closed_reopen_voucher.stderr).contains("is closed"));

    let reopened_month = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "reabrir"])
        .arg(&periods)
        .arg("2024-03")
        .output()
        .unwrap();
    assert!(
        reopened_month.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened_month.stderr)
    );
    assert_consolidation_record(&reopened_month.stdout, "2024-02", "D", "REAPERTURA");
    fs::write(&periods, reopened_month.stdout).unwrap();
    fs::write(
        &new_voucher,
        format!("{header}2024-02-02,01,2,PEN,101,D,5.00\n2024-02-02,01,2,PEN,201,H,5.00\n"),
    )
    .unwrap();
    let closed_prior_month = add();
    assert!(!closed_prior_month.status.success());
    assert!(
        String::from_utf8_lossy(&closed_prior_month.stderr)
            .contains("accounting month 2024-02 is closed")
    );

    let reopened_voucher = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "reabrir"])
        .arg(&periods)
        .arg(&states)
        .args(["01", "1"])
        .output()
        .unwrap();
    assert!(
        reopened_voucher.status.success(),
        "{}",
        String::from_utf8_lossy(&reopened_voucher.stderr)
    );
    fs::write(&pending, reopened_voucher.stdout).unwrap();
    let modified = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "modificar"])
        .arg(&periods)
        .arg(&pending)
        .arg(&journal)
        .arg(&replacement)
        .arg(&accounts)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        modified.status.success(),
        "{}",
        String::from_utf8_lossy(&modified.stderr)
    );
    let updated_journal = dir.join("journal-updated.csv");
    fs::write(&updated_journal, modified.stdout).unwrap();
    let finalized_again = finalize(&pending, &updated_journal);
    assert!(
        finalized_again.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized_again.stderr)
    );
    fs::remove_dir_all(dir).unwrap();
}
