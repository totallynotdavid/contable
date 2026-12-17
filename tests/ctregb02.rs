use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let fixture_id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "contable-ctregb02-{}-{}-{fixture_id}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            annexes: directory.join("annexes.csv"),
            document_types: directory.join("document-types.csv"),
            directory,
        };
        fixture.write_inputs();
        fixture.finalize_vouchers();
        fixture
    }

    fn write_inputs(&self) {
        fs::write(&self.periods, "month,status\n").unwrap();
        fs::write(
            &self.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash,description\n",
                "2023-12-31,01,000001,P,,Saldo anterior\n",
                "2024-01-10,01,000002,P,,Cobro banco\n",
                "2024-01-12,01,000003,P,,Ingreso cuenta dos\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type,annex_type,requires_document_reference\n",
                "101,Banco Uno,A,B,S\n",
                "102,Banco Dos,A,B,S\n",
                "201,Clientes,A,C,S\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status\n",
                "B,01,Banco Uno,,,,V\n",
                "B,02,Banco Dos,,,,V\n",
                "C,C1,Cliente Uno,,20123456789,,V\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.document_types,
            "table,code,name,side\n06,FA,Factura,\n",
        )
        .unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,memo\n",
                "2023-12-31,01,000001,MN,101,D,100.00,01,FA,OPEN,2023-12-31,Saldo previo banco\n",
                "2023-12-31,01,000001,MN,201,H,100.00,C1,FA,OPEN,2023-12-31,Contrapartida\n",
                "2023-12-31,01,000001,US,101,D,40.00,01,FA,OPEN,2023-12-31,Saldo previo banco\n",
                "2023-12-31,01,000001,US,201,H,40.00,C1,FA,OPEN,2023-12-31,Contrapartida\n",
                "2024-01-10,01,000002,MN,101,D,25.00,01,FA,F001,2024-01-05,Ingreso bancario\n",
                "2024-01-10,01,000002,MN,201,H,25.00,C1,FA,F001,2024-01-05,Contrapartida\n",
                "2024-01-10,01,000002,US,101,D,10.00,01,FA,F001,2024-01-05,Ingreso bancario\n",
                "2024-01-10,01,000002,US,201,H,10.00,C1,FA,F001,2024-01-05,Contrapartida\n",
                "2024-01-12,01,000003,MN,102,D,7.00,02,FA,F002,2024-01-11,Cuenta secundaria\n",
                "2024-01-12,01,000003,MN,201,H,7.00,C1,FA,F002,2024-01-11,Contrapartida\n",
            ),
        )
        .unwrap();
    }

    fn finalize_vouchers(&self) {
        for voucher in ["000001", "000002", "000003"] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args(["01", voucher])
                .arg("-")
                .arg(&self.annexes)
                .arg(&self.document_types)
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }
    }

    fn emit(
        &self,
        account_start: &str,
        account_end: &str,
        currency: &str,
        glosa: &str,
        spacing: &str,
        print_date: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctregb02"])
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg("-")
            .arg(&self.annexes)
            .arg(&self.document_types)
            .args([
                "2024-01",
                account_start,
                account_end,
                currency,
                glosa,
                spacing,
                print_date,
            ])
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
fn emits_account_annex_movements_and_mn_us_balances() {
    let fixture = Fixture::new();
    let output = fixture.emit("101", "101", "XX", "ambas", "1", "N");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let account = index("account");
    let annex_name = index("annex_name");
    let debit_mn = index("mn_debit");
    let debit_us = index("us_debit");
    let opening_mn = index("mn_opening_balance");
    let running_mn = index("mn_running_balance");
    let opening_us = index("us_opening_balance");
    let running_us = index("us_running_balance");
    let glosa = index("glosa");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let opening = rows
        .iter()
        .find(|row| &row[record_type] == "opening_balance")
        .unwrap();
    assert_eq!(&opening[account], "101");
    assert_eq!(&opening[annex_name], "Banco Uno");
    assert_eq!(&opening[opening_mn], "100.00");
    assert_eq!(&opening[opening_us], "40.00");
    let mn_movement = rows
        .iter()
        .find(|row| &row[record_type] == "movement" && &row[debit_mn] == "25.00")
        .unwrap();
    assert_eq!(&mn_movement[running_mn], "125.00");
    assert_eq!(&mn_movement[running_us], "40.00");
    assert_eq!(&mn_movement[glosa], "Cobro banco — Ingreso bancario");
    let us_movement = rows
        .iter()
        .find(|row| &row[record_type] == "movement" && &row[debit_us] == "10.00")
        .unwrap();
    assert_eq!(&us_movement[running_mn], "125.00");
    assert_eq!(&us_movement[running_us], "50.00");
    assert!(
        rows.iter()
            .filter(|row| &row[record_type] != "criteria")
            .all(|row| row.get(account) == Some("101"))
    );
}

#[test]
fn applies_account_range_and_print_date_options() {
    let fixture = Fixture::new();
    let output = fixture.emit("102", "102", "MN", "movimientos", "2", "S");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let account = index("account");
    let currency = index("currency");
    let report_date = index("report_date");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert!(
        rows.iter()
            .filter(|row| &row[record_type] != "criteria")
            .all(|row| &row[account] == "102")
    );
    assert_eq!(&rows[0][currency], "MN");
    assert!(rows[0][report_date].len() == 10);

    let single_currency = fixture.emit("101", "101", "MN", "principal", "1", "N");
    assert_success(&single_currency);
    let mut reader = csv::Reader::from_reader(single_currency.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let debit_mn = index("mn_debit");
    let debit_us = index("us_debit");
    let glosa = index("glosa");
    let movements = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| &row[record_type] == "movement")
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 1);
    assert_eq!(&movements[0][debit_mn], "25.00");
    assert_eq!(&movements[0][debit_us], "");
    assert_eq!(&movements[0][glosa], "Cobro banco");

    let us_only = fixture.emit("101", "101", "US", "movimientos", "1", "N");
    assert_success(&us_only);
    let mut reader = csv::Reader::from_reader(us_only.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let debit_mn = index("mn_debit");
    let debit_us = index("us_debit");
    let movements = reader
        .records()
        .map(Result::unwrap)
        .filter(|row| &row[record_type] == "movement")
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 1);
    assert_eq!(&movements[0][debit_mn], "");
    assert_eq!(&movements[0][debit_us], "10.00");

    let invalid = fixture.emit("102", "101", "MN", "principal", "1", "N");
    assert!(!invalid.status.success());
}

#[test]
fn renders_typst_report_when_available() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        return;
    }
    let fixture = Fixture::new();
    let output = fixture.emit("101", "101", "XX", "ambas", "1", "N");
    assert_success(&output);
    let csv = fixture.directory.join("report.csv");
    let pdf = fixture.directory.join("report.pdf");
    fs::write(&csv, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/"])
        .arg(format!("--input=data={}", csv.display()))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/reports/ctregb02.typ"))
        .arg(&pdf)
        .output()
        .unwrap();
    assert_success(&rendered);
    let text = Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert_success(&text);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("CTREGB02"));
    assert!(text.contains("Paridad parcial"));
    assert!(text.contains("Banco Uno"));
}
