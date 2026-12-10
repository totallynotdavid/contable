use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("contable-ctmovi45-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&path).expect("create fixture directory");
        Self(path)
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, contents).expect("write fixture");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run contable")
}

#[test]
fn cash_purchase_posts_icbper_and_other_tax_and_registers_them() {
    let fixture = Fixture::new();
    let purchase_accounts = fixture.write("purchase-accounts.csv", "account,currency\n632101,MN\n");
    let purchase_documents = fixture.write(
        "purchase-documents.csv",
        "document_type,side,requires_due_date\n01,D,N\n",
    );
    let purchase_subjournals = fixture.write(
        "purchase-subjournals.csv",
        "subjournal,purchase_column,pdb_destination,external_purchase\n08,1,,N\n",
    );
    let unaffected_accounts = fixture.write("unaffected-accounts.csv", "account\n");
    let purchase_settings = fixture.write(
        "purchase-settings.csv",
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,401111,,401112,,,0.00\n",
        ),
    );
    let accounts = fixture.write(
        "accounts.csv",
        concat!(
            "code,name,type,annex_type,requires_cost_center,registration_mode\n",
            "101101,Cash,A,,false,M\n",
            "401111,IGV,P,,false,M\n",
            "401112,Perception,A,,false,M\n",
            "401113,ICBPER,G,,false,M\n",
            "401114,Other tax,G,,false,M\n",
            "632101,Expense,G,,false,M\n",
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
    let centers = fixture.write("centers.csv", "code,name\n");
    let areas = fixture.write("areas.csv", "code,name\n");
    let journal_source = fixture.write(
        "journal.csv",
        "date,subjournal,voucher,currency,account,side,amount\n",
    );
    let header = fixture.write(
        "header.csv",
        concat!(
            "date,voucher,subjournal,currency,cancellation_account,cancellation_annex,cancellation_cost_center,cancellation_area,cancellation_due_date,cancellation_reference_annex,cancellation_document_type,cancellation_document_number,cancellation_document_date,cancellation_document_reference_2_type,cancellation_document_reference_2_number,cancellation_document_reference_2_date,cancellation_payment_method,cancellation_memo\n",
            "2025-01-15,000001,08,MN,101101,-,-,-,-,-,-,-,-,-,-,-,-,-\n",
        ),
    );
    let purchases = fixture.write(
        "purchases.csv",
        concat!(
            "account,unaffected_account,provider,ruc,provider_name,document_type,document_number,document_date,due_date,document_currency,purchase_column,taxable_base,unaffected_base,igv_amount,perception_amount,total_paid,igv_rate,account_tax_rate_type,igv_annex,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,memo,conversion_type,rate_date,rate_selection,custom_rate,icbper_account,icbper_amount,other_tax_account,other_tax_amount\n",
            "632101,-,P001,-,-,01,F001-000001,2025-01-10,-,MN,1,100.00,0.00,18.00,0.00,121.50,18.00,-,-,-,-,-,-,-,-,-,Compra,,,,,401113,1.50,401114,2.00\n",
        ),
    );
    let details = fixture.write(
        "details.csv",
        "account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
    );
    let other_tax_accounts = fixture.write("other-tax-accounts.csv", "account\n401114\n");
    let journal_prepared = fixture.0.join("journal-prepared.csv");

    let prepared = run([
        "ctmovi45",
        "preparar-journal",
        journal_source.to_str().unwrap(),
    ]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    fs::write(&journal_prepared, prepared.stdout).expect("write prepared journal");

    let args = vec![
        "ctmovi45".to_owned(),
        "generar".to_owned(),
        purchase_accounts.display().to_string(),
        purchase_documents.display().to_string(),
        purchase_subjournals.display().to_string(),
        unaffected_accounts.display().to_string(),
        purchase_settings.display().to_string(),
        accounts.display().to_string(),
        annexes.display().to_string(),
        document_types.display().to_string(),
        subjournals.display().to_string(),
        centers.display().to_string(),
        areas.display().to_string(),
        journal_prepared.display().to_string(),
        header.display().to_string(),
        purchases.display().to_string(),
        details.display().to_string(),
        "-".to_owned(),
        "-".to_owned(),
        other_tax_accounts.display().to_string(),
    ];
    let voucher = run(args);
    assert!(
        voucher.status.success(),
        "{}",
        String::from_utf8_lossy(&voucher.stderr)
    );
    let mut reader = csv::Reader::from_reader(voucher.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let index = |name: &str| headers.iter().position(|field| field == name).unwrap();
    let account = index("account");
    let side = index("side");
    let amount = index("amount");
    let icbper_metadata = index("cash_purchase_icbper_amount");
    let other_tax_metadata = index("cash_purchase_other_tax_amount");
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    let icbper = rows
        .iter()
        .find(|row| row.get(account) == Some("401113"))
        .unwrap();
    let other_tax = rows
        .iter()
        .find(|row| row.get(account) == Some("401114"))
        .unwrap();
    let cancellation = rows
        .iter()
        .find(|row| row.get(account) == Some("101101"))
        .unwrap();
    assert_eq!(icbper.get(side), Some("D"));
    assert_eq!(icbper.get(amount), Some("1.50"));
    assert_eq!(other_tax.get(side), Some("D"));
    assert_eq!(other_tax.get(amount), Some("2.00"));
    assert_eq!(&cancellation[amount], "121.50");
    assert_eq!(&icbper[icbper_metadata], "1.50");
    assert_eq!(&other_tax[other_tax_metadata], "2.00");

    let voucher_path = fixture.write(
        "voucher.csv",
        std::str::from_utf8(&voucher.stdout).expect("voucher CSV is UTF-8"),
    );
    let journal_path = voucher_path.display().to_string();
    let subjournals_path = purchase_subjournals.display().to_string();
    let unaffected_path = unaffected_accounts.display().to_string();
    let workpaper = run([
        "ctregc27",
        "generar",
        journal_path.as_str(),
        subjournals_path.as_str(),
        unaffected_path.as_str(),
        "2025-01",
        "MN",
        "normal",
    ]);
    assert!(
        workpaper.status.success(),
        "{}",
        String::from_utf8_lossy(&workpaper.stderr)
    );
    let mut reader = csv::Reader::from_reader(workpaper.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let other_taxes = headers
        .iter()
        .position(|field| field == "other_taxes_amount")
        .unwrap();
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(&rows[0][other_taxes], "3.50");
}
