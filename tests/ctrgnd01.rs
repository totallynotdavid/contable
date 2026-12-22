use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_FIXTURE_ID: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    voucher: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
    non_domiciled_subjournals: PathBuf,
    annexes: PathBuf,
    documents: PathBuf,
    currencies: PathBuf,
    other_taxes: PathBuf,
    expenses: PathBuf,
    settings: PathBuf,
    records: PathBuf,
    entry: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctrgnd01-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTRGND01 fixture directory: {error}"),
            }
        };
        let fixture = Self {
            periods: directory.join("periods.csv"),
            states: directory.join("states.csv"),
            journal: directory.join("journal.csv"),
            voucher: directory.join("voucher.csv"),
            accounts: directory.join("accounts.csv"),
            subjournals: directory.join("subjournals.csv"),
            non_domiciled_subjournals: directory.join("non-domiciled-subjournals.csv"),
            annexes: directory.join("annexes.csv"),
            documents: directory.join("non-domiciled-documents.csv"),
            currencies: directory.join("reference-currencies.csv"),
            other_taxes: directory.join("non-domiciled-other-taxes.csv"),
            expenses: directory.join("non-domiciled-expenses.csv"),
            settings: directory.join("non-domiciled-settings.csv"),
            records: directory.join("CTGND.csv"),
            entry: directory.join("purchase-entry.csv"),
            directory,
        };
        fixture.write_inputs();
        fixture
    }

    fn write_inputs(&self) {
        fs::write(&self.periods, "month,status\n").unwrap();
        fs::write(
            &self.states,
            "date,subjournal,voucher,status,finalized_hash\n",
        )
        .unwrap();
        fs::write(
            &self.journal,
            "date,subjournal,voucher,currency,account,side,amount\n",
        )
        .unwrap();
        fs::write(
            &self.accounts,
            "code,name,type\n101,Expense,A\n201,Payable,P\n",
        )
        .unwrap();
        fs::write(&self.subjournals, "code,name\n01,General\n").unwrap();
        fs::write(&self.non_domiciled_subjournals, "subjournal\n01\n").unwrap();
        fs::write(
            &self.annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status,identity_document_number,nationality,tax_residency_status\n",
                "P,P0001,Foreign provider,,,MN,V,FOREIGN-01,US01,non_domiciled\n",
            ),
        )
        .unwrap();
        fs::write(&self.documents, "document_type,side\n91,H\n").unwrap();
        fs::write(&self.currencies, "currency,description,account\n").unwrap();
        fs::write(&self.other_taxes, "account\n").unwrap();
        fs::write(&self.expenses, "account\n101\n").unwrap();
        fs::write(
            &self.settings,
            "income_tax_account,beneficiary_annex_type\n,P\n",
        )
        .unwrap();

        let initialized = cli(&["ctrgnd01", "inicializar"]);
        assert_success(&initialized);
        fs::write(&self.records, initialized.stdout).unwrap();

        let template = cli(&["ctrgnd01", "plantilla"]);
        assert_success(&template);
        let mut reader = csv::Reader::from_reader(template.stdout.as_slice());
        let headers = reader.headers().unwrap().clone();
        let mut row = vec![String::new(); headers.len()];
        for (name, value) in [
            ("ND_CSUBDIA", "01"),
            ("ND_CCOMPRO", "000001"),
            ("ND_TIPREG", "S"),
            ("ND_FECCOM", "2025-01-15"),
            ("ND_CODMON", "MN"),
            ("ND_AVANEXO", "P"),
            ("ND_CCODANE", "P0001"),
            ("ND_TIPDOC", "91"),
            ("ND_NUMDOC", "F001-123"),
            ("ND_FECDOC", "2025-01-15"),
            ("ND_CNUMIDP", "FOREIGN-01"),
            ("ND_CRAZSOP", "Foreign provider"),
            ("ND_CNACIOP", "US01"),
            ("ND_CTIPORG", "1"),
        ] {
            let column = headers.iter().position(|header| header == name).unwrap();
            row[column] = value.to_owned();
        }
        let mut writer = csv::Writer::from_path(&self.entry).unwrap();
        writer.write_record(headers.iter()).unwrap();
        writer.write_record(row).unwrap();
        writer.flush().unwrap();

        fs::write(
            &self.voucher,
            concat!(
                "date,subjournal,voucher,account,side,mn_amount,us_amount,ctgnd_account_role\n",
                "2025-01-15,01,000001,101,D,100.00,,acquisition\n",
                "2025-01-15,01,000001,201,H,100.00,,\n",
            ),
        )
        .unwrap();
    }

    fn register(&self, annexes: &Path, suffix: &str) -> Output {
        let journal_output = self.directory.join(format!("journal-{suffix}.csv"));
        let states_output = self.directory.join(format!("states-{suffix}.csv"));
        let records_output = self.directory.join(format!("CTGND-{suffix}.csv"));
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctrgnd01", "registrar"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.voucher)
            .arg(&self.accounts)
            .arg(&self.subjournals)
            .arg(&self.non_domiciled_subjournals)
            .arg("-")
            .arg(annexes)
            .arg("-")
            .arg(&self.documents)
            .arg(&self.currencies)
            .arg(&self.other_taxes)
            .arg(&self.expenses)
            .arg(&self.settings)
            .arg(&self.records)
            .arg(&self.entry)
            .arg(&journal_output)
            .arg(&states_output)
            .arg(&records_output)
            .output()
            .unwrap();
        output
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn field_value(path: &Path, key_name: &str, key: &str, field_name: &str) -> String {
    let mut reader = csv::Reader::from_path(path).unwrap();
    let headers = reader.headers().unwrap().clone();
    let key_column = headers.iter().position(|name| name == key_name).unwrap();
    let field_column = headers.iter().position(|name| name == field_name).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[key_column] == key)
        .unwrap()[field_column]
        .to_owned()
}

#[test]
fn registers_non_domiciled_service_through_legacy_route() {
    let fixture = Fixture::new();
    let inputs = [
        &fixture.periods,
        &fixture.states,
        &fixture.journal,
        &fixture.voucher,
        &fixture.accounts,
        &fixture.subjournals,
        &fixture.non_domiciled_subjournals,
        &fixture.annexes,
        &fixture.documents,
        &fixture.currencies,
        &fixture.other_taxes,
        &fixture.expenses,
        &fixture.settings,
        &fixture.records,
        &fixture.entry,
    ];
    let originals = inputs
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let registered = fixture.register(&fixture.annexes, "valid");
    assert_success(&registered);
    assert_eq!(
        String::from_utf8(registered.stdout).unwrap(),
        format!(
            "{}\n{}\n{}\n",
            fixture.directory.join("journal-valid.csv").display(),
            fixture.directory.join("states-valid.csv").display(),
            fixture.directory.join("CTGND-valid.csv").display(),
        )
    );
    assert_eq!(
        fs::read_to_string(fixture.directory.join("journal-valid.csv")).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-15,01,000001,MN,101,D,100.00\n",
            "2025-01-15,01,000001,MN,201,H,100.00\n",
        )
    );
    let states = fixture.directory.join("states-valid.csv");
    assert_eq!(
        field_value(&states, "voucher", "000001", "subjournal"),
        "01"
    );
    assert_eq!(
        field_value(&states, "voucher", "000001", "date"),
        "2025-01-15"
    );
    assert_eq!(field_value(&states, "voucher", "000001", "status"), "P");
    let records = fixture.directory.join("CTGND-valid.csv");
    assert_eq!(
        field_value(&records, "ND_CCOMPRO", "000001", "ND_CSUBDIA"),
        "01"
    );
    assert_eq!(
        field_value(&records, "ND_CCOMPRO", "000001", "ND_TIPREG"),
        "S"
    );
    assert_eq!(
        field_value(&records, "ND_CCOMPRO", "000001", "ND_CNUMIDP"),
        "FOREIGN-01"
    );
    assert_eq!(
        field_value(&records, "ND_CCOMPRO", "000001", "ND_CNACIOP"),
        "US01"
    );
    for (path, original) in inputs.iter().zip(originals) {
        assert_eq!(
            fs::read(path).unwrap(),
            original,
            "{} changed",
            path.display()
        );
    }

    let invalid_annexes = fixture.directory.join("annexes-domiciled.csv");
    fs::write(
        &invalid_annexes,
        concat!(
            "type,code,name,reference,ruc,currency,status,identity_document_number,nationality,tax_residency_status\n",
            "P,P0001,Foreign provider,,,MN,V,FOREIGN-01,US01,domiciled\n",
        ),
    )
    .unwrap();
    let rejected = fixture.register(&invalid_annexes, "invalid");
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("must be classified as non_domiciled")
    );
    for name in [
        "journal-invalid.csv",
        "states-invalid.csv",
        "CTGND-invalid.csv",
    ] {
        assert!(
            !fixture.directory.join(name).exists(),
            "{name} was published"
        );
    }
}
