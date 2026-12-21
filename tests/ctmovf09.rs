use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "contable-ctmovf09-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create {}: {error}", path.display()),
            }
        }
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).expect("write fixture CSV");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run contable")
}

fn generate(paths: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command.args(["ctmovf09", "generar"]);
    for path in paths {
        command.arg(path);
    }
    command.output().expect("run CTMOVF09 generator")
}

#[test]
fn ctmovf09_posts_igv_to_expense_and_rejects_other_purchase_columns() {
    let fixture = Fixture::new();
    let purchase_accounts = fixture.write("purchase-accounts.csv", "account,currency\n421001,MN\n");
    let purchase_documents = fixture.write(
        "purchase-documents.csv",
        "document_type,side,requires_due_date\n01,D,N\n",
    );
    let purchase_subjournals = fixture.write(
        "purchase-subjournals.csv",
        "subjournal,purchase_column,pdb_destination,external_purchase\n08,4,,N\n",
    );
    let invalid_purchase_subjournals = fixture.write(
        "purchase-subjournals-invalid.csv",
        "subjournal,purchase_column,pdb_destination,external_purchase\n08,1,,N\n",
    );
    let settings = fixture.write(
        "purchase-settings.csv",
        "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account\nP999,,401111,18,,,\n",
    );
    let accounts = fixture.write(
        "accounts.csv",
        concat!(
            "code,name,type,annex_type,requires_cost_center,registration_mode\n",
            "421001,Accounts payable,P,P,false,M\n",
            "401111,IGV,P,,false,M\n",
            "630101,Office expense,G,,false,M\n",
        ),
    );
    let annexes = fixture.write(
        "annexes.csv",
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "P,P001,Supplier,,20123456789,MN,V\n",
            "P,P999,Generic supplier,,20111111111,MN,V\n",
        ),
    );
    let document_types = fixture.write(
        "document-types.csv",
        "table,code,name,side\n06,01,Invoice,\n",
    );
    let subjournals = fixture.write("subjournals.csv", "code,name\n08,Purchases\n");
    let cost_centers = fixture.write("centers.csv", "code,name\n");
    let areas = fixture.write("areas.csv", "code,name\n");
    let journal = fixture.write(
        "journal.csv",
        "date,subjournal,voucher,currency,account,side,amount\n",
    );
    let header = fixture.write(
        "purchase-header.csv",
        concat!(
            "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo\n",
            "2025-01-15,000001,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,-,-,0.00,-,-,-,-,Factura F001-000123\n",
        ),
    );
    let details = fixture.write(
        "purchase-details.csv",
        concat!(
            "account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
            "630101,D,118.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Office expense\n",
        ),
    );

    let prepared = cli(&["ctmovf09", "preparar-journal", journal.to_str().unwrap()]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let prepared_journal = fixture.write(
        "journal-prepared.csv",
        std::str::from_utf8(&prepared.stdout).expect("prepared journal is UTF-8"),
    );

    let source_paths = [
        &purchase_accounts,
        &purchase_documents,
        &purchase_subjournals,
        &settings,
        &accounts,
        &annexes,
        &document_types,
        &subjournals,
        &cost_centers,
        &areas,
        &journal,
        &header,
        &details,
    ];
    let original_sources = source_paths
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();
    let paths = [
        purchase_accounts.as_path(),
        purchase_documents.as_path(),
        purchase_subjournals.as_path(),
        settings.as_path(),
        accounts.as_path(),
        annexes.as_path(),
        document_types.as_path(),
        subjournals.as_path(),
        cost_centers.as_path(),
        areas.as_path(),
        prepared_journal.as_path(),
        header.as_path(),
        details.as_path(),
    ];
    let output = generate(&paths);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account_column = headers.iter().position(|field| field == "account").unwrap();
    let side_column = headers.iter().position(|field| field == "side").unwrap();
    let amount_column = headers.iter().position(|field| field == "amount").unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][account_column], "421001");
    assert_eq!(&rows[0][side_column], "H");
    assert_eq!(&rows[0][amount_column], "118.00");
    assert_eq!(&rows[1][account_column], "630101");
    assert_eq!(&rows[1][side_column], "D");
    assert_eq!(&rows[1][amount_column], "118.00");
    assert!(
        !rows
            .iter()
            .any(|row| row.get(account_column) == Some("401111"))
    );

    let mut invalid_paths = paths;
    invalid_paths[2] = invalid_purchase_subjournals.as_path();
    let invalid = generate(&invalid_paths);
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&invalid.stderr)
            .contains("CTMOVF09 requires purchase subjournal 08 to use register column 4")
    );

    for (path, original) in source_paths.iter().zip(original_sources) {
        assert_eq!(fs::read(path).unwrap(), original);
    }
}
