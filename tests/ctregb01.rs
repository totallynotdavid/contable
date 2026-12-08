use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctregb01-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            directory,
        };
        fixture.write_inputs();
        fixture.finalize_and_consolidate();
        fixture
    }

    fn write_inputs(&self) {
        fs::write(&self.periods, "month,status\n").unwrap();
        fs::write(
            &self.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash,description\n",
                "2023-12-31,01,000001,P,,Saldo de apertura\n",
                "2024-01-10,01,000002,P,,Cobro de cliente\n",
                "2024-01-15,01,000003,P,,Pago a proveedor\n",
                "2024-01-20,01,000004,P,,Cobro en dólares\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type,balance_sheet_format,income_function_format,income_nature_format\n",
                "100,Caja,A,1101,,\n",
                "101,Bancos,A,1101,,\n",
                "201,Proveedores,P,2101,,\n",
                "601,Gastos,G,,1201,6101\n",
                "701,Ventas,G,,1301,7101\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,memo\n",
                "2023-12-31,01,000001,MN,100,D,1000.00,Saldo previo\n",
                "2023-12-31,01,000001,MN,201,H,1000.00,Contrapartida apertura\n",
                "2024-01-10,01,000002,MN,100,D,150.00,Ingreso caja\n",
                "2024-01-10,01,000002,MN,701,H,150.00,Venta\n",
                "2024-01-15,01,000003,MN,101,H,25.00,Egreso banco\n",
                "2024-01-15,01,000003,MN,601,D,25.00,Gasto\n",
                "2024-01-20,01,000004,US,100,D,300.00,Ingreso dólares\n",
                "2024-01-20,01,000004,US,201,H,300.00,Contrapartida dólares\n",
            ),
        )
        .unwrap();
    }

    fn finalize_and_consolidate(&self) {
        for (subjournal, voucher) in [
            ("01", "000001"),
            ("01", "000002"),
            ("01", "000003"),
            ("01", "000004"),
        ] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args([subjournal, voucher])
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }
    }

    fn emit(&self, account: &str, currency: &str, glosa: &str, print_date: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctregb01"])
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .args(["2024-01", account, currency, glosa, print_date])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn emits_selected_cash_account_balances_and_three_glosa_modes() {
    let fixture = Fixture::new();
    let output = fixture.emit("100", "MN", "ambas", "N");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let glosa = index("glosa");
    let principal = index("principal_glosa");
    let movement = index("movement_glosa");
    let debit = index("debit");
    let opening = index("opening_balance");
    let running = index("running_balance");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let opening_row = rows
        .iter()
        .find(|row| &row[record_type] == "opening_balance")
        .unwrap();
    assert_eq!(&opening_row[opening], "1000.00");
    let selected = rows
        .iter()
        .find(|row| &row[record_type] == "movement")
        .unwrap();
    assert_eq!(&selected[principal], "Cobro de cliente");
    assert_eq!(&selected[movement], "Ingreso caja");
    assert_eq!(&selected[glosa], "Cobro de cliente — Ingreso caja");
    assert_eq!(&selected[debit], "150.00");
    assert_eq!(&selected[running], "1150.00");
    let total = rows
        .iter()
        .find(|row| &row[record_type] == "account_total")
        .unwrap();
    assert_eq!(&total[running], "1150.00");

    let principal = fixture.emit("100", "MN", "principal", "N");
    assert_success(&principal);
    let mut reader = csv::Reader::from_reader(principal.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let glosa = headers.iter().position(|header| header == "glosa").unwrap();
    let movement = reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[0] == "movement")
        .unwrap();
    assert_eq!(&movement[glosa], "Cobro de cliente");

    let movement = fixture.emit("100", "MN", "movimientos", "N");
    assert_success(&movement);
    let mut reader = csv::Reader::from_reader(movement.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let glosa = headers.iter().position(|header| header == "glosa").unwrap();
    let movement = reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[0] == "movement")
        .unwrap();
    assert_eq!(&movement[glosa], "Ingreso caja");
}

#[test]
fn requires_a_cash_account_and_finalized_vouchers() {
    let fixture = Fixture::new();
    let non_cash = fixture.emit("201", "MN", "principal", "N");
    assert!(!non_cash.status.success());
    assert!(String::from_utf8_lossy(&non_cash.stderr).contains("class-10 cash account"));

    let mut reader = csv::Reader::from_path(&fixture.states).unwrap();
    let headers = reader.headers().unwrap().clone();
    let status = headers.iter().position(|name| name == "status").unwrap();
    let hash = headers
        .iter()
        .position(|name| name == "finalized_hash")
        .unwrap();
    let date = headers.iter().position(|name| name == "date").unwrap();
    let voucher = headers.iter().position(|name| name == "voucher").unwrap();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers).unwrap();
    for row in reader.records() {
        let mut row = row.unwrap().iter().map(str::to_owned).collect::<Vec<_>>();
        if &row[date] == "2024-01-10" && &row[voucher] == "000002" {
            row[status] = "P".to_owned();
            row[hash] = String::new();
        }
        writer.write_record(&row).unwrap();
    }
    fs::write(&fixture.states, writer.into_inner().unwrap()).unwrap();
    let pending = fixture.emit("100", "MN", "principal", "N");
    assert!(!pending.status.success());
    assert!(String::from_utf8_lossy(&pending.stderr).contains("pending voucher 01/000002"));
}

#[test]
fn selects_native_currency_and_uses_the_utc_system_date() {
    let fixture = Fixture::new();
    let output = fixture.emit("100", "US", "principal", "S");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let criteria = rows.iter().find(|row| &row[0] == "criteria").unwrap();
    let report_date = &criteria[index("report_date")];
    let date_format =
        time::format_description::parse_borrowed::<3>("[year]-[month]-[day]").unwrap();
    assert!(time::Date::parse(report_date, &date_format).is_ok());
    let movements = rows
        .iter()
        .filter(|row| &row[index("record_type")] == "movement")
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 1);
    assert_eq!(&movements[0][index("debit")], "300.00");
    assert_eq!(&movements[0][index("currency")], "US");
}

#[test]
fn renders_the_cash_book_as_a_typst_pdf() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        return;
    }
    let fixture = Fixture::new();
    let report = fixture.emit("100", "MN", "ambas", "S");
    assert_success(&report);
    let csv = fixture.directory.join("cash-book.csv");
    let pdf = fixture.directory.join("cash-book.pdf");
    fs::write(&csv, report.stdout).unwrap();
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv.display()))
        .arg(format!(
            "{}/reports/ctregb01.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert_success(&compiled);
    let extracted = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert_success(&extracted);
    let text = String::from_utf8_lossy(&extracted.stdout);
    assert!(text.contains("LIBRO CAJA"));
    assert!(text.contains("SALDO ANTERIOR"));
    assert!(text.contains("Cobro de cliente"));
    assert!(text.contains("Ingreso caja"));
    assert!(text.contains("Paridad parcial"));
}
