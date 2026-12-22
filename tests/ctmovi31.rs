use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctmovi31-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture directory: {error}"),
            }
        }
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

fn run(args: &[String]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn generate_args(paths: &[PathBuf], system_settings: &PathBuf) -> Vec<String> {
    let mut args = vec!["ctmovi31".to_owned(), "generar".to_owned()];
    args.extend(paths.iter().map(|path| path.display().to_string()));
    args.extend([
        "001".to_owned(),
        "000014".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "--system-settings".to_owned(),
        system_settings.display().to_string(),
    ]);
    args
}

#[test]
fn ctmovi31_checks_sispag_and_preserves_order_receipt_provenance() {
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
        "type,code,name,reference,ruc,currency,status\nP,P001,Supplier,,20123456789,MN,V\nP,P999,Generic supplier,,20111111111,MN,V\n",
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
    let suppliers = fixture.write("sispag-suppliers.csv", "provider\nP001\n");
    let orders = fixture.write(
        "orders.csv",
        "company,number,type,status,currency,provider\n001,000014,OC,1,MN,P001\n",
    );
    let receipts = fixture.write(
        "warehouse-receipts.csv",
        "warehouse,receipt_type,receipt_number,order_company,order_number,receipt_date,currency\n001,PE,PE-000014,001,000014,2025-01-12,MN\n",
    );
    let receipt_lines = fixture.write(
        "order-lines.csv",
        concat!(
            "warehouse,receipt_type,receipt_number,item,inventory_code,description,quantity,unit_price,currency,account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
            "001,PE,PE-000014,001,INV-001,Office supplies,2.00,50.00,MN,630101,D,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Purchase item\n",
        ),
    );
    let selected_receipts = fixture.write(
        "selected-receipts.csv",
        "warehouse,receipt_type,receipt_number\n001,PE,PE-000014\n",
    );
    let prepared_journal = fixture.0.join("journal-orders.csv");
    let system_settings = fixture.write(
        "CTG.csv",
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,SISPAG,S\n",
    );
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
        prepared_journal.clone(),
        header,
        suppliers.clone(),
        orders,
        receipts,
        receipt_lines,
        selected_receipts,
    ];
    let source_paths = [
        &paths[0],
        &paths[1],
        &paths[2],
        &paths[3],
        &paths[4],
        &paths[5],
        &paths[6],
        &paths[7],
        &paths[8],
        &paths[9],
        &journal,
        &paths[11],
        &paths[12],
        &paths[13],
        &paths[14],
        &paths[15],
        &paths[16],
        &system_settings,
    ];
    let source_before = source_paths
        .iter()
        .map(|path| {
            (
                path.to_path_buf(),
                fs::read(path).expect("read source snapshot"),
            )
        })
        .collect::<Vec<_>>();

    let prepared = run(&[
        "ctmovi31".to_owned(),
        "preparar-journal".to_owned(),
        journal.display().to_string(),
    ]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let prepared_headers = csv::Reader::from_reader(prepared.stdout.as_slice())
        .headers()
        .expect("prepared journal headers")
        .clone();
    for field in [
        "source_order_company",
        "source_order_number",
        "source_receipt_warehouse",
        "source_receipt_type",
        "source_receipt_number",
        "source_receipt_item",
    ] {
        assert!(prepared_headers.iter().any(|header| header == field));
    }
    fs::write(&prepared_journal, prepared.stdout).expect("write prepared journal");

    let output = run(&generate_args(&paths, &system_settings));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().expect("voucher output headers").clone();
    let index = |name: &str| {
        headers
            .iter()
            .position(|header| header == name)
            .unwrap_or_else(|| panic!("missing output column {name}"))
    };
    let item_index = index("source_receipt_item");
    let row = reader
        .records()
        .map(|record| record.expect("voucher output row"))
        .find(|row| row.get(item_index) == Some("001"))
        .expect("generated order receipt detail");
    let fields = [
        "source_order_company",
        "source_order_number",
        "source_receipt_warehouse",
        "source_receipt_type",
        "source_receipt_number",
        "source_receipt_item",
        "source_inventory_code",
        "source_item_description",
        "source_item_quantity",
        "source_item_unit_price",
        "source_item_amount",
        "source_item_currency",
        "account",
        "side",
        "amount",
    ]
    .map(index);
    let actual = fields
        .iter()
        .map(|field| row.get(*field).unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [
            "001",
            "000014",
            "001",
            "PE",
            "PE-000014",
            "001",
            "INV-001",
            "Office supplies",
            "2.00",
            "50.00",
            "100.00",
            "MN",
            "630101",
            "D",
            "100.00",
        ]
    );
    for (path, expected) in source_before {
        assert_eq!(
            fs::read(&path).expect("read source after CLI"),
            expected,
            "source changed: {}",
            path.display()
        );
    }

    fs::write(
        &system_settings,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,SISPAG,N\n",
    )
    .expect("disable SISPAG");
    let disabled = run(&generate_args(&paths, &system_settings));
    assert!(!disabled.status.success());
    assert!(String::from_utf8_lossy(&disabled.stderr).contains("SISPAG"));
    assert!(disabled.stdout.is_empty());

    fs::write(
        &system_settings,
        "_deleted,TCOD,TCLAVE,TDESCRI\nfalse,93,SISPAG,S\n",
    )
    .expect("enable SISPAG");
    fs::write(&suppliers, "provider\nP999\n").expect("remove purchase provider from SISPAG");
    let missing_provider = run(&generate_args(&paths, &system_settings));
    assert!(!missing_provider.status.success());
    assert!(
        String::from_utf8_lossy(&missing_provider.stderr)
            .contains("provider P001 is not registered in SISPAG")
    );
    assert!(missing_provider.stdout.is_empty());
}
