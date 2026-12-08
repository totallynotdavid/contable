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
            std::env::temp_dir().join(format!("contable-ctmovi38-{}-{nonce}", std::process::id()));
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

fn fixture() -> (Fixture, Vec<PathBuf>) {
    let fixture = Fixture::new();
    let purchase_accounts = fixture.write("purchase-accounts.csv", "account,currency\n421001,MN\n");
    let purchase_documents = fixture.write(
        "purchase-documents.csv",
        "document_type,side,requires_due_date\n01,D,N\n",
    );
    let purchase_subjournals = fixture.write(
        "purchase-subjournals.csv",
        "subjournal,purchase_column,pdb_destination,external_purchase\n08,1,,N\n",
    );
    let settings = fixture.write(
        "purchase-settings.csv",
        "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account\nP999,,401111,18,,,-\n",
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
    let centers = fixture.write("centers.csv", "code,name\n");
    let areas = fixture.write("areas.csv", "code,name\n");
    let journal = fixture.write(
        "journal.csv",
        "date,subjournal,voucher,currency,account,side,amount\n",
    );
    let header = fixture.write(
        "purchase-header.csv",
        concat!(
            "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo\n",
            "2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,-,-,0.00,-,-,-,-,Factura F001-000123\n",
        ),
    );
    let parts = fixture.write(
        "warehouse-parts.csv",
        concat!(
            "entry_part,entry_date,entry_item,provider,account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
            "PE-000014,2025-01-12,001,P001,630101,D,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Insumos\n",
        ),
    );
    let selected = fixture.write("selected-parts.csv", "entry_part\nPE-000014\n");
    let journal_prepared = fixture.0.join("journal-parts.csv");
    let paths = vec![
        purchase_accounts,
        purchase_documents,
        purchase_subjournals,
        settings,
        accounts,
        annexes,
        document_types,
        subjournals,
        centers,
        areas,
        journal,
        header,
        parts,
        selected,
        journal_prepared,
    ];
    (fixture, paths)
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

fn prepare_journal(paths: &[PathBuf]) {
    let output = run(["ctmovi38", "preparar-journal", paths[10].to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(&paths[14], output.stdout).expect("write prepared journal");
}

fn generate_args(paths: &[PathBuf], start: &str, end: &str) -> Vec<String> {
    let mut args = vec!["ctmovi38".to_owned(), "generar".to_owned()];
    args.extend(paths[..10].iter().map(|path| path.display().to_string()));
    args.push(paths[14].display().to_string());
    args.extend(paths[11..14].iter().map(|path| path.display().to_string()));
    args.push(start.to_owned());
    args.push(end.to_owned());
    args
}

#[test]
fn cli_generates_voucher_with_selected_pe_provenance_and_blocks_reposting() {
    let (fixture, mut paths) = fixture();
    prepare_journal(&paths);
    let output = run(generate_args(&paths, "2025-01-01", "2025-01-31"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let columns = [
        "source_entry_part",
        "source_entry_date",
        "source_entry_item",
    ]
    .map(|field| headers.iter().position(|header| header == field).unwrap());
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 3);
    let detail = rows.last().unwrap();
    assert_eq!(&detail[columns[0]], "PE-000014");
    assert_eq!(&detail[columns[1]], "2025-01-12");
    assert_eq!(&detail[columns[2]], "001");

    let voucher = fixture.write(
        "voucher.csv",
        &String::from_utf8(output.stdout.clone()).unwrap(),
    );
    let periods = fixture.write("periods.csv", "month,status\n");
    let states = fixture.write(
        "states.csv",
        "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
    );
    let numbering = fixture.write(
        "numbering.csv",
        "month,subjournal,last_number\n2025-01,08,0000\n",
    );
    let journal_out = fixture.0.join("journal-registered.csv");
    let states_out = fixture.0.join("states-registered.csv");
    let numbering_out = fixture.0.join("numbering-registered.csv");
    let registration = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(periods)
        .arg(states)
        .arg(&paths[14])
        .arg(voucher)
        .arg(&paths[4])
        .arg(numbering)
        .arg(&journal_out)
        .arg(states_out)
        .arg(numbering_out)
        .arg(&paths[7])
        .arg(&paths[8])
        .arg(&paths[5])
        .arg(&paths[6])
        .output()
        .unwrap();
    assert!(
        registration.status.success(),
        "{}",
        String::from_utf8_lossy(&registration.stderr)
    );
    let mut registered = csv::Reader::from_path(&journal_out).unwrap();
    let registered_headers = registered.headers().unwrap().clone();
    let source_index = registered_headers
        .iter()
        .position(|header| header == "source_entry_part")
        .unwrap();
    assert!(registered.records().any(|record| {
        record
            .as_ref()
            .is_ok_and(|row| row.get(source_index) == Some("PE-000014"))
    }));

    paths[14] = journal_out;
    let repost = run(generate_args(&paths, "2025-01-01", "2025-01-31"));
    assert!(!repost.status.success());
    assert!(String::from_utf8_lossy(&repost.stderr).contains("already present in the journal"));
}

#[test]
fn cli_rejects_selected_parts_outside_supplier_date_filter() {
    let (_fixture, paths) = fixture();
    prepare_journal(&paths);
    let output = run(generate_args(&paths, "2025-02-01", "2025-02-28"));
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("outside the supplier or date range"));
}

#[test]
fn journal_preparation_appends_source_columns() {
    let (_fixture, paths) = fixture();
    let output = run(["ctmovi38", "preparar-journal", paths[10].to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap();
    assert!(headers.iter().any(|header| header == "source_entry_part"));
    assert!(headers.iter().any(|header| header == "source_entry_date"));
    assert!(headers.iter().any(|header| header == "source_entry_item"));
}
