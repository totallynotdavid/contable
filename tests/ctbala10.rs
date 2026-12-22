use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
const CTBALA10_RECORD_TYPE: usize = 0;
const CTBALA10_TITLE: usize = 11;
const CTBALA10_PERIOD: usize = 12;
const CTBALA10_ACCOUNT: usize = 13;
const CTBALA10_NET_BALANCE: usize = 15;
const CTBALA10_DISPLAY_BALANCE: usize = 16;
const CTBALA10_PERCENTAGE: usize = 17;

struct Fixture {
    directory: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let journal = directory.join("journal.csv");
        let accounts = directory.join("accounts.csv");
        fs::write(
            &journal,
            concat!(
                "date,account,side,mn_amount,us_amount,_deleted\n",
                "2024-12-31,1010,D,100.00,40.00,false\n",
                "2025-01-10,1010,D,50.00,20.00,false\n",
                "2025-01-10,1011,H,25.50,5.00,false\n",
                "2025-02-10,2010,H,50.00,10.00,false\n",
                "2025-03-05,1010,H,25.00,5.00,false\n",
                "2025-04-01,1010,D,90.00,90.00,false\n",
                "2025-02-01,3010,D,80.00,20.00,false\n",
                "2025-01-11,1010,D,999.00,999.00,true\n",
            ),
        )
        .unwrap();
        fs::write(
            &accounts,
            concat!(
                "code,name,type\n",
                "10,Activo,X\n",
                "1010,Caja,A\n",
                "1011,Bancos,A\n",
                "20,Pasivo,X\n",
                "2010,Proveedores,A\n",
                "30,Patrimonio,X\n",
                "3010,Capital,A\n",
            ),
        )
        .unwrap();
        Self {
            directory,
            journal,
            accounts,
        }
    }

    fn report(
        &self,
        currency: &str,
        account_start: &str,
        account_end: &str,
        break_digits: &str,
        decimals: &str,
        percentage_mode: &str,
        spacing: &str,
    ) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg("ctbala10")
            .arg(&self.journal)
            .arg(&self.accounts)
            .args([
                currency,
                account_start,
                account_end,
                "2025-01",
                "2025-03",
                break_digits,
                decimals,
                percentage_mode,
                spacing,
                "Cierre trimestral",
            ])
            .output()
            .unwrap()
    }
}

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctbala10-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTBALA10 test directory");
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn movement_rows(output: &Output) -> Vec<Vec<String>> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    reader
        .records()
        .map(|record| record.unwrap().iter().map(str::to_owned).collect())
        .filter(|record: &Vec<String>| record[CTBALA10_RECORD_TYPE] == "movement")
        .collect()
}

fn row<'a>(rows: &'a [Vec<String>], period: &str, account: &str) -> &'a [String] {
    rows.iter()
        .find(|record| record[CTBALA10_PERIOD] == period && record[CTBALA10_ACCOUNT] == account)
        .unwrap_or_else(|| panic!("missing CTBALA10 row for {period} account {account}"))
}

fn pdf_text(path: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(path)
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
fn ctbala10_route_emits_month_end_balances_and_selected_percentages() {
    let fixture = Fixture::new();
    let before_journal = fs::read(&fixture.journal).unwrap();
    let before_accounts = fs::read(&fixture.accounts).unwrap();

    let mn = fixture.report("MN", "1010", "2010", "2", "S", "vertical", "1");
    let rows = movement_rows(&mn);
    assert_eq!(rows.len(), 6);
    assert_eq!(row(&rows, "2025-01", "10")[CTBALA10_NET_BALANCE], "124.50");
    assert_eq!(
        row(&rows, "2025-01", "10")[CTBALA10_DISPLAY_BALANCE],
        "124.50"
    );
    assert_eq!(row(&rows, "2025-01", "10")[CTBALA10_PERCENTAGE], "100.00");
    assert_eq!(row(&rows, "2025-02", "10")[CTBALA10_NET_BALANCE], "124.50");
    assert_eq!(row(&rows, "2025-02", "10")[CTBALA10_PERCENTAGE], "167.11");
    assert_eq!(row(&rows, "2025-02", "20")[CTBALA10_NET_BALANCE], "-50.00");
    assert_eq!(row(&rows, "2025-02", "20")[CTBALA10_PERCENTAGE], "-67.11");
    assert_eq!(row(&rows, "2025-03", "10")[CTBALA10_NET_BALANCE], "99.50");
    assert_eq!(row(&rows, "2025-03", "10")[CTBALA10_PERCENTAGE], "201.01");

    let us = movement_rows(&fixture.report("US", "1010", "2010", "2", "S", "horizontal", "1"));
    assert_eq!(row(&us, "2025-01", "10")[CTBALA10_NET_BALANCE], "55.00");
    assert_eq!(row(&us, "2025-02", "20")[CTBALA10_NET_BALANCE], "-10.00");
    assert_eq!(row(&us, "2025-01", "10")[CTBALA10_PERCENTAGE], "34.38");
    assert_eq!(row(&us, "2025-03", "10")[CTBALA10_PERCENTAGE], "31.25");

    let leaf_accounts =
        movement_rows(&fixture.report("MN", "1010", "2010", "0", "N", "vertical", "2"));
    assert_eq!(leaf_accounts.len(), 9);
    assert_eq!(
        row(&leaf_accounts, "2025-01", "1010")[CTBALA10_NET_BALANCE],
        "150.00"
    );
    assert_eq!(
        row(&leaf_accounts, "2025-01", "1011")[CTBALA10_NET_BALANCE],
        "-25.50"
    );
    assert_eq!(
        row(&leaf_accounts, "2025-01", "1011")[CTBALA10_DISPLAY_BALANCE],
        "-26"
    );
    assert!(
        leaf_accounts
            .iter()
            .all(|record| record[CTBALA10_TITLE] == "Cierre trimestral")
    );

    assert_eq!(fs::read(&fixture.journal).unwrap(), before_journal);
    assert_eq!(fs::read(&fixture.accounts).unwrap(), before_accounts);
}

#[test]
fn ctbala10_route_renders_both_spacing_values_and_rejects_bad_arguments() {
    let fixture = Fixture::new();
    let data = fixture.directory.join("report.csv");
    fs::write(
        &data,
        fixture
            .report("MN", "1010", "2010", "2", "S", "vertical", "1")
            .stdout,
    )
    .unwrap();

    for spacing in ["1", "2"] {
        let pdf = fixture.directory.join(format!("report-{spacing}.pdf"));
        let compiled = Command::new("typst")
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", data.display()))
            .arg(format!(
                "{}/reports/ctbala10.typ",
                env!("CARGO_MANIFEST_DIR")
            ))
            .arg(&pdf)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let text = pdf_text(&pdf);
        for expected in [
            "Cierre trimestral",
            "CTBALA10",
            "Paridad parcial",
            "124.50",
            "-50.00",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
        let table = text.split("Año-Mes").nth(1).expect("CTBALA10 table header");
        let mut cursor = 0;
        for expected in [
            "2025-01", "10", "Activo", "124.50", "100.00%", "2025-02", "10", "Activo", "124.50",
            "167.11%", "2025-03", "10", "Activo", "99.50", "201.01%", "2025-01", "20", "Pasivo",
            "0.00", "0.00%", "2025-02", "20", "Pasivo", "-50.00", "-67.11%",
        ] {
            let offset = table[cursor..]
                .find(expected)
                .unwrap_or_else(|| panic!("missing or out-of-order {expected:?} in {table}"));
            cursor += offset + expected.len();
        }
    }

    for arguments in [vec!["ctbala10"], vec!["ctbala10", "extra"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(arguments)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage: contable ctbala10"));
    }
}

#[test]
fn ctbala10_rejects_invalid_amount_outside_selected_range_before_output() {
    let fixture = Fixture::new();
    let mut journal = fs::read_to_string(&fixture.journal).unwrap();
    journal.push_str("2025-04-01,3010,D,invalid,20.00,false\n");
    fs::write(&fixture.journal, journal).unwrap();

    let output = fixture.report("MN", "1010", "2010", "2", "S", "vertical", "1");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
