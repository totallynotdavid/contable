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
    annexes: PathBuf,
    document_types: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctregb04-{}-{}",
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
                "2024-01-12,01,000003,P,,Cuenta secundaria\n",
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
                "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,memo,reference_subjournal,reference_voucher,exchange_rate\n",
                "2023-12-31,01,000001,MN,101,D,100.00,01,FA,OPEN,2023-12-31,Saldo previo banco,01,000099,3.7000\n",
                "2023-12-31,01,000001,MN,201,H,100.00,C1,FA,OPEN,2023-12-31,Contrapartida,01,000099,3.7000\n",
                "2023-12-31,01,000001,US,101,D,40.00,01,FA,OPEN,2023-12-31,Saldo previo banco,01,000099,3.7000\n",
                "2023-12-31,01,000001,US,201,H,40.00,C1,FA,OPEN,2023-12-31,Contrapartida,01,000099,3.7000\n",
                "2024-01-10,01,000002,MN,101,D,25.00,01,FA,F001,2024-01-05,Ingreso bancario,00,000077,3.7500\n",
                "2024-01-10,01,000002,MN,201,H,25.00,C1,FA,F001,2024-01-05,Contrapartida,00,000077,3.7500\n",
                "2024-01-10,01,000002,US,101,D,10.00,01,FA,F001,2024-01-05,Ingreso bancario,00,000077,3.7500\n",
                "2024-01-10,01,000002,US,201,H,10.00,C1,FA,F001,2024-01-05,Contrapartida,00,000077,3.7500\n",
                "2024-01-12,01,000003,MN,102,D,7.00,02,FA,F002,2024-01-11,Cuenta secundaria,01,000088,3.7600\n",
                "2024-01-12,01,000003,MN,201,H,7.00,C1,FA,F002,2024-01-11,Contrapartida,01,000088,3.7600\n",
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
            .args(["ctregb04"])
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
fn emits_account_range_and_preserves_referential_voucher_fields() {
    let fixture = Fixture::new();
    let output = fixture.emit("101", "102", "XX", "ambas", "1", "N");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let account = index("account");
    let mn_opening = index("mn_opening_balance");
    let us_opening = index("us_opening_balance");
    let mn_running = index("mn_running_balance");
    let us_running = index("us_running_balance");
    let mn_debit = index("mn_debit");
    let reference_subjournal = index("reference_subjournal");
    let reference_voucher = index("reference_voucher");
    let exchange_rate = index("exchange_rate");
    let glosa = index("glosa");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let opening = rows
        .iter()
        .find(|row| &row[record_type] == "opening_balance" && &row[account] == "101")
        .unwrap();
    assert_eq!(&opening[mn_opening], "100.00");
    assert_eq!(&opening[us_opening], "40.00");
    let movement = rows
        .iter()
        .find(|row| {
            &row[record_type] == "movement" && &row[account] == "101" && &row[mn_debit] == "25.00"
        })
        .unwrap();
    assert_eq!(&movement[mn_running], "125.00");
    assert_eq!(&movement[us_running], "40.00");
    assert_eq!(&movement[reference_subjournal], "00");
    assert_eq!(&movement[reference_voucher], "000077");
    assert_eq!(&movement[exchange_rate], "3.7500");
    assert_eq!(&movement[glosa], "Cobro banco — Ingreso bancario");
}

#[test]
fn filters_currency_and_respects_range_and_print_options() {
    let fixture = Fixture::new();
    let output = fixture.emit("102", "102", "MN", "movimientos", "2", "S");
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let account = index("account");
    let us_debit = index("us_debit");
    let report_date = index("report_date");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows[0][report_date].len(), 10);
    let movements = rows
        .iter()
        .filter(|row| &row[record_type] == "movement")
        .collect::<Vec<_>>();
    assert_eq!(movements.len(), 1);
    assert_eq!(&movements[0][account], "102");
    assert_eq!(&movements[0][us_debit], "");
    let invalid = fixture.emit("102", "101", "MN", "principal", "1", "N");
    assert!(!invalid.status.success());
}

#[test]
fn renders_typst_report_when_available() {
    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        return;
    }
    let fixture = Fixture::new();
    let output = fixture.emit("101", "102", "XX", "ambas", "2", "S");
    assert_success(&output);
    let csv = fixture.directory.join("report.csv");
    let pdf = fixture.directory.join("report.pdf");
    fs::write(&csv, output.stdout).unwrap();
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/"])
        .arg(format!("--input=data={}", csv.display()))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/reports/ctregb04.typ"))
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
    assert!(text.contains("CTREGB04"));
    assert!(text.contains("Paridad parcial"));
    assert!(text.contains("3.7500"));
}
