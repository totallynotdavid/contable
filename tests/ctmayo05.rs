use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    states: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "contable-ctmayo05-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            states: directory.join("states.csv"),
            directory,
        };
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type\n",
                "101,Caja y bancos,A\n",
                "201,Ingresos,G\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,memo\n",
                "2024-01-02,01,000001,MN,101,D,100.00,Detalle de caja\n",
                "2024-01-02,01,000001,MN,201,H,100.00,Ingreso por venta\n",
                "2024-01-03,01,000002,US,101,D,10.00,Detalle en dólares\n",
                "2024-01-03,01,000002,US,201,H,10.00,Venta en dólares\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash,description\n",
                "2024-01-02,01,000001,P,,Venta mostrador\n",
                "2024-01-03,01,000002,P,,Venta exportación\n",
            ),
        )
        .unwrap();
        fixture
    }

    fn report(&self, glosa: &str, print_date: &str, report_date: &str) -> Output {
        let states = if glosa == "movimientos" {
            "-"
        } else {
            self.states.to_str().unwrap()
        };
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctmayo05"])
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(states)
            .args(["MN", "101", "101", glosa, print_date, report_date])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn assert_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

#[test]
fn emits_selected_currency_with_both_glosas_and_renders_large_ledger() {
    let fixture = Fixture::new();
    let output = fixture.report("ambas", "S", "2024-12-31");
    assert_success(&output);

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|header| header == name).unwrap();
    let kind = index("record_type");
    let currency = index("currency");
    let account = index("account");
    let principal = index("principal_glosa");
    let movement = index("movement_glosa");
    let debit = index("debit");
    let balance = index("balance");
    let report_date = index("report_date");
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].get(kind), Some("criteria"));
    assert_eq!(rows[0].get(report_date), Some("2024-12-31"));
    assert_eq!(rows[1].get(kind), Some("movement"));
    assert_eq!(rows[1].get(currency), Some("MN"));
    assert_eq!(rows[1].get(account), Some("101"));
    assert_eq!(rows[1].get(principal), Some("Venta mostrador"));
    assert_eq!(rows[1].get(movement), Some("Detalle de caja"));
    assert_eq!(rows[1].get(debit), Some("100.00"));
    assert_eq!(rows[1].get(balance), Some("100.00"));
    assert_eq!(rows[2].get(kind), Some("account_total"));
    assert_eq!(rows[3].get(kind), Some("general_total"));

    let no_date = fixture.report("movimientos", "N", "-");
    assert_success(&no_date);
    let mut reader = csv::Reader::from_reader(no_date.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let principal = headers
        .iter()
        .position(|header| header == "principal_glosa")
        .unwrap();
    let movement = headers
        .iter()
        .position(|header| header == "movement_glosa")
        .unwrap();
    let row = reader.records().nth(1).unwrap().unwrap();
    assert_eq!(row.get(principal), Some(""));
    assert_eq!(row.get(movement), Some("Detalle de caja"));

    let principal_only = fixture.report("principal", "N", "-");
    assert_success(&principal_only);
    let mut reader = csv::Reader::from_reader(principal_only.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let principal = headers
        .iter()
        .position(|header| header == "principal_glosa")
        .unwrap();
    let movement = headers
        .iter()
        .position(|header| header == "movement_glosa")
        .unwrap();
    let row = reader.records().nth(1).unwrap().unwrap();
    assert_eq!(row.get(principal), Some("Venta mostrador"));
    assert_eq!(row.get(movement), Some(""));

    if !available("typst", &["--version"]) {
        eprintln!("skipping Typst/PDF check: typst is not installed");
        return;
    }
    let csv_path = fixture.directory.join("ctmayo05.csv");
    let pdf = fixture.directory.join("ctmayo05.pdf");
    fs::write(&csv_path, output.stdout).unwrap();
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", csv_path.display()))
        .args(["--input", "currency=MN", "--input", "glosa=ambas"])
        .arg(format!(
            "{}/reports/ctmayo05.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert_success(&compiled);
    if available("pdftotext", &["-v"]) {
        let text = Command::new("pdftotext")
            .args(["-layout"])
            .arg(&pdf)
            .arg("-")
            .output()
            .unwrap();
        assert_success(&text);
        let text = String::from_utf8(text.stdout).unwrap();
        for expected in [
            "Libro Mayor",
            "Formato grande",
            "Paridad parcial",
            "Venta mostrador",
            "Detalle de caja",
            "100.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
    }
}
