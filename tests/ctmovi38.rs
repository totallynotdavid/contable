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

fn mark_source_part_deleted(journal: &PathBuf, part: &str) {
    let mut reader = csv::Reader::from_path(journal).unwrap();
    let headers = reader.headers().unwrap().clone();
    let part_column = headers
        .iter()
        .position(|header| header == "source_entry_part")
        .unwrap();
    let deleted_column = headers
        .iter()
        .position(|header| header == "_deleted")
        .unwrap_or(headers.len());
    let add_deleted_column = deleted_column == headers.len();
    let mut headers = headers;
    if add_deleted_column {
        headers.push_field("_deleted");
    }
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    drop(reader);

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers).unwrap();
    let mut found = false;
    for record in rows {
        let mut row = record.iter().map(str::to_owned).collect::<Vec<_>>();
        if add_deleted_column {
            row.push("false".to_owned());
        }
        if row[part_column] == part {
            row[deleted_column] = "true".to_owned();
            found = true;
        }
        writer.write_record(row).unwrap();
    }
    assert!(found, "source part {part} was not in the journal");
    fs::write(journal, writer.into_inner().unwrap()).unwrap();
}

#[test]
fn cli_generates_voucher_with_selected_pe_provenance_and_blocks_active_reposting() {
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

    mark_source_part_deleted(&paths[14], "PE-000014");
    let repost_deleted = run(generate_args(&paths, "2025-01-01", "2025-01-31"));
    assert!(
        repost_deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&repost_deleted.stderr)
    );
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
fn cli_requires_pudetra_and_uses_invoice_total_for_detraction_minimum() {
    let (fixture, paths) = fixture();
    fs::write(
        &paths[3],
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,,,-,422001,DR,100.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths[4],
        concat!(
            "code,name,type,annex_type,requires_cost_center,registration_mode\n",
            "421001,Accounts payable,P,P,false,M\n",
            "401111,IGV,P,,false,M\n",
            "422001,Detraction payable,P,P,false,M\n",
            "630101,Office expense,G,,false,M\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths[6],
        "table,code,name,side\n06,01,Invoice,\n06,DR,Detraction receipt,\n",
    )
    .unwrap();
    fs::write(
        &paths[11],
        concat!(
            "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo\n",
            "2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,D001,2025-01-12,20.00,-,-,-,-,Factura F001-000123\n",
        ),
    )
    .unwrap();
    prepare_journal(&paths);

    let disabled = run(generate_args(&paths, "2025-01-01", "2025-01-31"));
    assert!(!disabled.status.success());
    assert!(String::from_utf8_lossy(&disabled.stderr).contains("Table 93 PUDETRA"));

    let system_settings = fixture.write(
        "CTG.csv",
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,PUDETRA,N\n",
    );
    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let disabled_setting = run(args);
    assert!(!disabled_setting.status.success());
    assert!(String::from_utf8_lossy(&disabled_setting.stderr).contains("Table 93 PUDETRA"));

    fs::write(
        &system_settings,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,PUDETRA,S\n",
    )
    .unwrap();
    fs::write(
        &paths[3],
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,,,-,422001,DR,100.00\n",
        ),
    )
    .unwrap();
    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let above_minimum = run(args);
    assert!(
        above_minimum.status.success(),
        "{}",
        String::from_utf8_lossy(&above_minimum.stderr)
    );
    let mut reader = csv::Reader::from_reader(above_minimum.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let side = headers.iter().position(|header| header == "side").unwrap();
    let amount = headers
        .iter()
        .position(|header| header == "amount")
        .unwrap();
    let document_type = headers
        .iter()
        .position(|header| header == "document_type")
        .unwrap();
    let document_number = headers
        .iter()
        .position(|header| header == "document_number")
        .unwrap();
    let rows: Vec<_> = reader.records().map(Result::unwrap).collect();
    let detraction = rows
        .iter()
        .find(|row| row.get(account) == Some("422001"))
        .unwrap();
    assert_eq!(&detraction[side], "H");
    assert_eq!(&detraction[amount], "20.00");
    assert_eq!(&detraction[document_type], "DR");
    assert_eq!(&detraction[document_number], "D001");
    assert!(rows.iter().any(|row| {
        row.get(account) == Some("421001")
            && row.get(side) == Some("D")
            && row.get(amount) == Some("20.00")
    }));

    fs::write(
        &paths[3],
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,,,-,422001,DR,118.00\n",
        ),
    )
    .unwrap();
    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let output = run(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    assert!(
        !reader
            .records()
            .map(Result::unwrap)
            .any(|row| row.get(account) == Some("422001"))
    );
}

#[test]
fn cli_converts_the_detraction_minimum_for_us_vouchers() {
    let (fixture, paths) = fixture();
    fs::write(&paths[0], "account,currency\n421001,US\n").unwrap();
    fs::write(
        &paths[3],
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,,,-,422001,DR,354.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths[4],
        concat!(
            "code,name,type,annex_type,requires_cost_center,registration_mode\n",
            "421001,Accounts payable,P,P,false,M\n",
            "401111,IGV,P,,false,M\n",
            "422001,Detraction payable,P,P,false,M\n",
            "630101,Office expense,G,,false,M\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths[6],
        "table,code,name,side\n06,01,Invoice,\n06,DR,Detraction receipt,\n",
    )
    .unwrap();
    fs::write(
        &paths[11],
        concat!(
            "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo,conversion_type,rate_date,rate_selection,custom_rate\n",
            "2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,D001,2025-01-12,20.00,-,-,-,-,Factura F001-000123,C,,,3.00\n",
        ),
    )
    .unwrap();
    prepare_journal(&paths);
    let system_settings = fixture.write(
        "CTG.csv",
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,PUDETRA,S\n",
    );

    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let at_threshold = run(args);
    assert!(
        at_threshold.status.success(),
        "{}",
        String::from_utf8_lossy(&at_threshold.stderr)
    );
    let mut reader = csv::Reader::from_reader(at_threshold.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    assert!(
        !reader
            .records()
            .map(Result::unwrap)
            .any(|row| row.get(account) == Some("422001"))
    );

    fs::write(
        &paths[3],
        concat!(
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account,detraction_account,detraction_document,detraction_minimum\n",
            "P999,,401111,18,,,-,422001,DR,353.97\n",
        ),
    )
    .unwrap();
    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let above_threshold = run(args);
    assert!(
        above_threshold.status.success(),
        "{}",
        String::from_utf8_lossy(&above_threshold.stderr)
    );
    let mut reader = csv::Reader::from_reader(above_threshold.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    assert!(
        reader
            .records()
            .map(Result::unwrap)
            .any(|row| row.get(account) == Some("422001"))
    );

    fs::write(
        &paths[11],
        concat!(
            "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo,conversion_type,rate_date,rate_selection,custom_rate\n",
            "2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,D001,2025-01-12,0.00,-,-,-,-,Factura F001-000123,C,,,3.00\n",
        ),
    )
    .unwrap();
    let mut args = generate_args(&paths, "2025-01-01", "2025-01-31");
    args.extend([
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    let zero_amount = run(args);
    assert!(
        zero_amount.status.success(),
        "{}",
        String::from_utf8_lossy(&zero_amount.stderr)
    );
    let mut reader = csv::Reader::from_reader(zero_amount.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let mn_amount = headers
        .iter()
        .position(|header| header == "mn_amount")
        .unwrap();
    let us_amount = headers
        .iter()
        .position(|header| header == "us_amount")
        .unwrap();
    let detraction = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(account) == Some("422001"))
        .unwrap();
    assert_eq!(&detraction[mn_amount], "0.00");
    assert_eq!(&detraction[us_amount], "0.00");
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
