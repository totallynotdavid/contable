use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    receipt: PathBuf,
    concepts: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    bank_accounts: PathBuf,
    movements: PathBuf,
    details: PathBuf,
    subjournals: PathBuf,
    bank_subjournals: PathBuf,
    document_types: PathBuf,
    rates: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let fixture = Self {
            receipt: directory.join("receipt.csv"),
            concepts: directory.join("concepts.csv"),
            journal: directory.join("journal.csv"),
            accounts: directory.join("accounts.csv"),
            bank_accounts: directory.join("bank-accounts.csv"),
            movements: directory.join("movements.csv"),
            details: directory.join("details.csv"),
            subjournals: directory.join("subjournals.csv"),
            bank_subjournals: directory.join("bank-subjournals.csv"),
            document_types: directory.join("document-types.csv"),
            rates: directory.join("rates.csv"),
            directory,
        };
        fs::write(
            &fixture.receipt,
            concat!(
                "date,subjournal,voucher,bank_account,movement_type,movement_code,conversion_type,rate_date,rate_selection,custom_rate,document_number,document_date,reference_annex,cost_center,area,payment_method,memo\n",
                "2025-01-31,90,AUTO,011,E,01,M,,,,001234,2025-01-31,,,,,INTERESES\n",
            ),
        )
        .unwrap();
        fs::write(&fixture.concepts, "movement_sequence,amount_mn\n1,150.00\n").unwrap();
        fs::write(
            &fixture.journal,
            "date,subjournal,voucher,sequence,account,annex,document_type,document_number,document_date,mn_amount,us_amount,side,memo\n",
        )
        .unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,bank_reconciliation\n",
                "10401,Banco,A,S\n",
                "70101,Intereses,G,N\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.bank_accounts,
            "code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account\n011,Cuenta corriente,Banco Uno,001,MN,002,1,,10401\n",
        )
        .unwrap();
        fs::write(
            &fixture.movements,
            "movement_type,movement_code,description,document_type,legacy_created_at,legacy_modified_at,legacy_user\nE,01,Ingreso por intereses,EN,,,\n",
        )
        .unwrap();
        fs::write(
            &fixture.details,
            "movement_type,movement_code,sequence,description,account,side,line_type\nE,01,1,Intereses,70101,H,S\n",
        )
        .unwrap();
        fs::write(&fixture.subjournals, "code,name\n90,Bancos\n").unwrap();
        fs::write(&fixture.bank_subjournals, "code,name\n90,Bancos\n").unwrap();
        fs::write(
            &fixture.document_types,
            "table,code,name,side\n15,EN,Depósito,D\n06,01,Factura,\n",
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2025-01-31,US,3.7000000,3.8000000\n",
        )
        .unwrap();
        fixture
    }

    fn paths<'a>(&'a self, bank_subjournals: &'a Path) -> [&'a Path; 11] {
        [
            &self.receipt,
            &self.concepts,
            &self.journal,
            &self.accounts,
            &self.bank_accounts,
            &self.movements,
            &self.details,
            &self.subjournals,
            bank_subjournals,
            &self.document_types,
            &self.rates,
        ]
    }

    fn sources(&self) -> [&Path; 11] {
        [
            &self.receipt,
            &self.concepts,
            &self.journal,
            &self.accounts,
            &self.bank_accounts,
            &self.movements,
            &self.details,
            &self.subjournals,
            &self.bank_subjournals,
            &self.document_types,
            &self.rates,
        ]
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctmanb04-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTMANB04 test directory");
}

fn generate(paths: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.arg("ctmanb04");
    for path in paths {
        command.arg(path);
    }
    command.output().unwrap()
}

fn value<'a>(headers: &csv::StringRecord, row: &'a csv::StringRecord, field: &str) -> &'a str {
    let index = headers
        .iter()
        .position(|header| header == field)
        .unwrap_or_else(|| panic!("missing CTMANB04 output column {field}"));
    row.get(index).unwrap()
}

#[test]
fn ctmanb04_generates_bank_voucher_rows_through_legacy_route() {
    let fixture = Fixture::new();
    let source_bytes = fixture
        .sources()
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let output = generate(&fixture.paths(&fixture.bank_subjournals));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(value(&headers, &rows[0], "date"), "2025-01-31");
    assert_eq!(value(&headers, &rows[0], "subjournal"), "90");
    assert_eq!(value(&headers, &rows[0], "voucher"), "AUTO");
    assert_eq!(value(&headers, &rows[0], "sequence"), "0001");
    assert_eq!(value(&headers, &rows[0], "account"), "10401");
    assert_eq!(value(&headers, &rows[0], "annex"), "011");
    assert_eq!(value(&headers, &rows[0], "document_type"), "EN");
    assert_eq!(value(&headers, &rows[0], "document_number"), "001234");
    assert_eq!(value(&headers, &rows[0], "document_date"), "2025-01-31");
    assert_eq!(value(&headers, &rows[0], "side"), "D");
    assert_eq!(value(&headers, &rows[0], "mn_amount"), "150.00");
    assert_eq!(value(&headers, &rows[0], "us_amount"), "40.54");
    assert_eq!(value(&headers, &rows[0], "memo"), "INTERESES");

    assert_eq!(value(&headers, &rows[1], "sequence"), "0002");
    assert_eq!(value(&headers, &rows[1], "account"), "70101");
    assert_eq!(value(&headers, &rows[1], "side"), "H");
    assert_eq!(value(&headers, &rows[1], "mn_amount"), "150.00");
    assert_eq!(value(&headers, &rows[1], "us_amount"), "40.54");

    let sources_after = fixture
        .sources()
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(sources_after, source_bytes);

    let missing_bank_subjournal = fixture.directory.join("bank-subjournals-missing.csv");
    fs::write(&missing_bank_subjournal, "code,name\n01,General\n").unwrap();
    let rejected = generate(&fixture.paths(&missing_bank_subjournal));
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("bank subjournal 90 must exist in Tables 02 and 42")
    );
}
