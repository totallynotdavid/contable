use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctbala07-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTBALA07 test directory");
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn journal_report(journal: &Path, accounts: &Path, states: &Path, mode: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("ctbala07")
        .arg(journal)
        .arg(accounts)
        .arg(states)
        .args(["2024-02", "MN", mode])
        .output()
        .unwrap()
}

fn sql_report(
    accounts: &Path,
    balances: &Path,
    tables: &Path,
    result_format: Option<&str>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctbala07", "-"])
        .arg(accounts)
        .args(["-", "2024-02", "MN", "mensual", "--balances"])
        .arg(balances)
        .arg("--tables")
        .arg(tables);
    if let Some(result_format) = result_format {
        command.args(["--resultado", result_format]);
    }
    command.output().unwrap()
}

fn csv_row(data: &[u8], record_type: &str, account: &str) -> HashMap<String, String> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let record_type_index = headers
        .iter()
        .position(|header| header == "record_type")
        .unwrap();
    let account_index = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    for row in reader.records() {
        let row = row.unwrap();
        if row.get(record_type_index) == Some(record_type)
            && row.get(account_index) == Some(account)
        {
            return headers
                .iter()
                .zip(row.iter())
                .map(|(header, value)| (header.to_owned(), value.to_owned()))
                .collect();
        }
    }
    panic!("missing CTBALA07 row {record_type}/{account}");
}

fn has_account(data: &[u8], record_type: &str, account: &str) -> bool {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let record_type_index = headers
        .iter()
        .position(|header| header == "record_type")
        .unwrap();
    let account_index = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    reader.records().any(|row| {
        let row = row.unwrap();
        row.get(record_type_index) == Some(record_type) && row.get(account_index) == Some(account)
    })
}

fn compile_report(data: &Path, columns: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("columns={columns}"))
        .arg(format!(
            "{}/reports/ctbala07.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ctbala07_route_covers_journal_and_ctbalh_modes_and_both_layouts() {
    let dir = temp_dir();
    let journal = dir.join("journal.csv");
    let states = dir.join("states.csv");
    let accounts = dir.join("accounts.csv");
    let balances = dir.join("CTBALH.csv");
    let tables = dir.join("CTTABL.csv");
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_level,income_function_format,income_nature_format\n",
            "101,Caja,A,1,,\n",
            "102,Banco,A,1,,\n",
            "201,Capital,P,1,,\n",
            "601,Gasto,G,1,1101,1301\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,document_date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-15,2024-01-15,01,000001,MN,101,D,10.00\n",
            "2024-01-15,2024-01-15,01,000001,MN,201,H,10.00\n",
            "2024-02-02,2024-02-02,01,000002,MN,101,D,5.00\n",
            "2024-02-02,2024-02-02,01,000002,MN,201,H,5.00\n",
            "2023-12-31,2024-02-01,01,000003,MN,101,D,7.00\n",
            "2023-12-31,2024-02-01,01,000003,MN,201,H,7.00\n",
            "2024-02-15,2024-02-15,01,000004,MN,101,D,99.00\n",
            "2024-02-15,2024-02-15,01,000004,MN,201,H,99.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "subjournal,voucher,status\n",
            "01,000001,F\n",
            "01,000002,F\n",
            "01,000003,F\n",
            "01,000004,P\n",
        ),
    )
    .unwrap();

    let journal_snapshot = fs::read(&journal).unwrap();
    let states_snapshot = fs::read(&states).unwrap();
    let accounts_snapshot = fs::read(&accounts).unwrap();
    let monthly = journal_report(&journal, &accounts, &states, "mensual");
    assert!(
        monthly.status.success(),
        "{}",
        String::from_utf8_lossy(&monthly.stderr)
    );
    let monthly_101 = csv_row(&monthly.stdout, "account", "101");
    assert_eq!(monthly_101["opening_balance"], "10.00");
    assert_eq!(monthly_101["debit"], "5.00");
    assert_eq!(monthly_101["debit_balance"], "15.00");
    let monthly_201 = csv_row(&monthly.stdout, "account", "201");
    assert_eq!(monthly_201["opening_balance"], "-10.00");
    assert_eq!(monthly_201["credit"], "5.00");
    assert_eq!(monthly_201["credit_balance"], "15.00");

    let accumulated = journal_report(&journal, &accounts, &states, "acumulado");
    assert!(
        accumulated.status.success(),
        "{}",
        String::from_utf8_lossy(&accumulated.stderr)
    );
    let accumulated_101 = csv_row(&accumulated.stdout, "account", "101");
    assert_eq!(accumulated_101["opening_balance"], "0.00");
    assert_eq!(accumulated_101["debit"], "22.00");
    assert_eq!(accumulated_101["debit_balance"], "22.00");
    assert_eq!(
        csv_row(&accumulated.stdout, "account", "201")["credit_balance"],
        "22.00"
    );

    fs::write(
        &balances,
        concat!(
            "BCUENTA,BFECPRO2,BMNDEBE,BMNHABER,BUSDEBE,BUSHABER\n",
            "101,202402,100.00,0.00,25.00,0.00\n",
            "102,202401,30.00,0.00,7.00,0.00\n",
            "102,202402,20.00,2.00,5.00,1.00\n",
            "102,202403,999.00,0.00,999.00,0.00\n",
            "201,202402,0.00,5.00,0.00,2.00\n",
            "601,202402,15.00,0.00,3.00,0.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &tables,
        concat!(
            "TCOD,TCLAVE,TDESCRI\n",
            "CG,I01,10\n",
            "CG,I02,20\n",
            "CG,I03,60\n",
            "CG,E01,101\n",
            "11,1101,Resultado operativo\n",
            "13,1301,Resultado operativo\n",
        ),
    )
    .unwrap();
    let balances_snapshot = fs::read(&balances).unwrap();
    let tables_snapshot = fs::read(&tables).unwrap();
    let sql = sql_report(&accounts, &balances, &tables, None);
    assert!(
        sql.status.success(),
        "{}",
        String::from_utf8_lossy(&sql.stderr)
    );
    assert!(!has_account(&sql.stdout, "account", "101"));
    let sql_102 = csv_row(&sql.stdout, "account", "102");
    assert_eq!(sql_102["opening_balance"], "30.00");
    assert_eq!(sql_102["debit"], "20.00");
    assert_eq!(sql_102["credit"], "2.00");
    assert_eq!(sql_102["debit_balance"], "48.00");
    let sql_result = csv_row(&sql.stdout, "exercise_result", "X");
    assert_eq!(sql_result["result_format"], "naturaleza");
    assert_eq!(sql_result["debit_balance"], "15.00");

    let function_result = sql_report(&accounts, &balances, &tables, Some("funcion"));
    assert!(
        function_result.status.success(),
        "{}",
        String::from_utf8_lossy(&function_result.stderr)
    );
    let function_result = csv_row(&function_result.stdout, "exercise_result", "X");
    assert_eq!(function_result["result_format"], "funcion");
    assert_eq!(function_result["debit_balance"], "15.00");

    let sql_csv = dir.join("ctbala07.csv");
    fs::write(&sql_csv, &sql.stdout).unwrap();
    for columns in ["80", "132"] {
        let pdf = dir.join(format!("ctbala07-{columns}.pdf"));
        let rendered = compile_report(&sql_csv, columns, &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        let text = pdf_text(&pdf);
        for expected in ["Paridad parcial", "2024-02", "48.00", "RESULTADO"] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }

    assert_eq!(fs::read(&journal).unwrap(), journal_snapshot);
    assert_eq!(fs::read(&states).unwrap(), states_snapshot);
    assert_eq!(fs::read(&accounts).unwrap(), accounts_snapshot);
    assert_eq!(fs::read(&balances).unwrap(), balances_snapshot);
    assert_eq!(fs::read(&tables).unwrap(), tables_snapshot);

    let missing_args = run(&["ctbala07"]);
    assert!(!missing_args.status.success());
    assert!(String::from_utf8_lossy(&missing_args.stderr).contains("ctbala07 needs journal"));
    fs::remove_dir_all(dir).unwrap();
}
