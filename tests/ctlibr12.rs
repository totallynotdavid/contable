use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    bank_accounts: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctlibr12-{}-{}",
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
            rates: directory.join("rates.csv"),
            bank_accounts: directory.join("bank-accounts.csv"),
            annexes: directory.join("annexes.csv"),
            document_types: directory.join("document-types.csv"),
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
                "2023-12-31,01,000001,P,,Apertura\n",
                "2024-01-15,01,000002,P,,Pago al proveedor\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.accounts,
            concat!(
                "code,name,type,annex_type,requires_payment_method\n",
                "101,Banco MN,A,,S\n",
                "201,Proveedores,P,P,N\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.bank_accounts,
            concat!(
                "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n",
                "BCP,Cuenta corriente,BCP,001234567890,MN,02,C,1,101\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status\n",
                "P,P0001,Proveedor Uno S.A.,-,20123456789,MN,V\n",
            ),
        )
        .unwrap();
        fs::write(&self.document_types, "table,code,name,side\n").unwrap();
        fs::write(
            &self.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,memo,payment_method,bank_reference,annex\n",
                "2023-12-31,01,000001,MN,101,D,1000.00,Saldo anterior,001,,\n",
                "2023-12-31,01,000001,MN,201,H,1000.00,Apertura,,,P0001\n",
                "2024-01-15,01,000002,MN,101,H,50.00,Transferencia a proveedor,003,TRX-556,\n",
                "2024-01-15,01,000002,MN,201,D,50.00,Cancelación de factura,,,P0001\n",
            ),
        )
        .unwrap();
        fs::write(
            &self.rates,
            "date,currency,buy,sell\n2023-12-01,US,3.70,3.80\n2024-01-01,US,3.70,3.80\n",
        )
        .unwrap();
    }

    fn finalize_and_consolidate(&self) {
        for (subjournal, voucher) in [("01", "000001"), ("01", "000002")] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args([subjournal, voucher, "-"])
                .arg(&self.annexes)
                .arg(&self.document_types)
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }

        for month in ["2023-12", "2024-01"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .arg(&self.rates)
                .arg(month)
                .arg("-")
                .arg(&self.annexes)
                .arg(&self.document_types)
                .output()
                .unwrap();
            assert_success(&consolidated);
            fs::write(&self.periods, consolidated.stdout).unwrap();
        }
    }

    fn emit(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctlibr12"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.bank_accounts)
            .args([
                "2024-01",
                "BCP",
                "movimientos",
                "S",
                "S",
                "2024-01-31",
                "--references",
            ])
            .arg(&self.annexes)
            .arg(&self.document_types)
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

fn compile(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("company=Example Company")
        .arg("--input")
        .arg("company_extended=Example Company SAC")
        .arg(format!(
            "{}/reports/ctlibr12.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn reports_selected_bank_movements_with_payment_and_counterparty_details() {
    let fixture = Fixture::new();
    let output = fixture.emit();
    assert_success(&output);
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|value| value == name).unwrap();
    let record_type = index("record_type");
    let bank_name = index("bank_name");
    let financial_entity = index("financial_entity");
    let account_number = index("account_number");
    let payment_method = index("payment_method");
    let bank_reference = index("bank_reference");
    let counterparty_name = index("counterparty_name");
    let counterparty_ruc = index("counterparty_ruc");
    let debit = index("debit");
    let credit = index("credit");
    let opening = index("opening_balance");
    let running = index("running_balance");
    let closing = index("closing_balance");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();

    let movement = rows
        .iter()
        .find(|row| &row[record_type] == "movement")
        .unwrap();
    assert_eq!(&movement[bank_name], "BCP");
    assert_eq!(&movement[financial_entity], "02");
    assert_eq!(&movement[account_number], "001234567890");
    assert_eq!(&movement[payment_method], "003");
    assert_eq!(&movement[bank_reference], "TRX-556");
    assert_eq!(&movement[counterparty_name], "Proveedor Uno S.A.");
    assert_eq!(&movement[counterparty_ruc], "20123456789");
    assert_eq!(&movement[debit], "0.00");
    assert_eq!(&movement[credit], "50.00");
    assert_eq!(&movement[running], "950.00");

    let opening_row = rows
        .iter()
        .find(|row| &row[record_type] == "opening_balance")
        .unwrap();
    assert_eq!(&opening_row[opening], "1000.00");
    let total = rows
        .iter()
        .find(|row| &row[record_type] == "general_total")
        .unwrap();
    assert_eq!(&total[closing], "950.00");

    if available("typst", &["--version"]) && available("pdftotext", &["-v"]) {
        let report = fixture.directory.join("bank.csv");
        let pdf = fixture.directory.join("bank.pdf");
        let text = fixture.directory.join("bank.txt");
        fs::write(&report, output.stdout).unwrap();
        let rendered = compile(&report, &pdf);
        assert_success(&rendered);
        let extracted = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg(&text)
            .output()
            .unwrap();
        assert_success(&extracted);
        let report_text = fs::read_to_string(text).unwrap();
        assert!(report_text.contains("Cuenta corriente"));
        assert!(report_text.contains("Proveedor Uno S.A."));
        assert!(report_text.contains("20123456789"));
        assert!(report_text.contains("TRX-556"));
    }
}

#[test]
fn rejects_bank_accounts_that_share_a_ledger_account_and_currency() {
    let fixture = Fixture::new();
    let mut data = fs::read_to_string(&fixture.bank_accounts).unwrap();
    data.push_str("BCP2,Otra cuenta,BCP,998877,MN,02,C,2,101\n");
    fs::write(&fixture.bank_accounts, data).unwrap();
    let output = fixture.emit();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("journal rows cannot distinguish the bank accounts")
    );
}
