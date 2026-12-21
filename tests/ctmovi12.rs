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
                "contable-ctmovi12-{}-{}",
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
    command.args(["ctmovi12", "generar"]);
    for path in paths {
        command.arg(path);
    }
    command.output().expect("run CTMOVI12 generator")
}

#[test]
fn ctmovi12_generates_sales_receivable_detail_and_igv_through_legacy_route() {
    let fixture = Fixture::new();
    let receivable_accounts =
        fixture.write("receivable-accounts.csv", "account,currency\n121001,MN\n");
    let sales_documents = fixture.write("sales-documents.csv", "document_type,side\n01,D\n");
    let sales_subjournals = fixture.write(
        "sales-subjournals.csv",
        "subjournal,igv_rate,register_column,pdb_destination,external_sale\n08,18,1,,N\n",
    );
    let settings = fixture.write(
        "sales-settings.csv",
        "igv_account,isc_account,other_non_base_account,discount_account,voided_client,generic_client\n401111,,,,,C999\n",
    );
    let sales_accounts = fixture.write("sales-accounts.csv", "account,sales_type\n701001,\n");
    let igv_rates = fixture.write("igv-rates.csv", "code,rate\n18,18\n");
    let isc_rates = fixture.write("isc-rates.csv", "code,rate\n");
    let accounts = fixture.write(
        "accounts.csv",
        concat!(
            "code,name,type,annex_type,requires_cost_center,registration_mode\n",
            "121001,Customer receivable,A,C,false,M\n",
            "701001,Sales,G,,false,M\n",
            "401111,IGV,G,,false,M\n",
        ),
    );
    let annexes = fixture.write(
        "annexes.csv",
        concat!(
            "type,code,name,reference,ruc,currency,status\n",
            "C,C001,Cliente Uno,,20123456789,MN,V\n",
            "C,C999,Cliente General,,20111111111,MN,V\n",
        ),
    );
    let document_types = fixture.write(
        "document-types.csv",
        "table,code,name,side\n06,01,Factura,\n",
    );
    let subjournals = fixture.write("subjournals.csv", "code,name\n08,Ventas\n");
    let cost_centers = fixture.write("centers.csv", "code,name\n");
    let areas = fixture.write("areas.csv", "code,name\n");
    let journal = fixture.write(
        "journal.csv",
        "date,subjournal,voucher,currency,account,side,amount\n",
    );

    let prepared = cli(&["ctmovi12", "preparar-journal", journal.to_str().unwrap()]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let prepared_text = std::str::from_utf8(&prepared.stdout).expect("prepared journal is UTF-8");
    assert!(prepared_text.contains("sales_total_amount"));
    let prepared_journal = fixture.write("journal-prepared.csv", prepared_text);

    let sales_header = fixture.write(
        "sales-header.csv",
        concat!(
            "date,voucher,receivable_account,subjournal,customer,ruc,customer_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,reference_igv_amount,reference_base_amount,igv_rate_code,igv_amount,isc_rate_code,isc_amount,discount_amount,other_non_base_amount,total_amount,igv_annex,isc_annex,discount_annex,other_annex,payment_method,tax_rate_type,tax_rate,tax_base,memo,detail_memo\n",
            "2025-01-15,000001,121001,08,C001,-,-,01,F001-000123,2025-01-15,-,-,-,-,-,-,-,-,-,18,18.00,-,0.00,0.00,0.00,118.00,-,-,-,-,-,-,-,-,Venta enero,Detalle venta\n",
        ),
    );
    let sales_lines = fixture.write(
        "sales-lines.csv",
        concat!(
            "account,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
            "701001,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Venta enero\n",
        ),
    );

    let source_paths = [
        &receivable_accounts,
        &sales_documents,
        &sales_subjournals,
        &settings,
        &sales_accounts,
        &igv_rates,
        &isc_rates,
        &accounts,
        &annexes,
        &document_types,
        &subjournals,
        &cost_centers,
        &areas,
        &journal,
        &prepared_journal,
        &sales_header,
        &sales_lines,
    ];
    let originals = source_paths
        .iter()
        .map(|path| fs::read(path).expect("read source CSV"))
        .collect::<Vec<_>>();
    let paths = source_paths
        .iter()
        .take(13)
        .copied()
        .chain([&prepared_journal, &sales_header, &sales_lines])
        .map(PathBuf::as_path)
        .collect::<Vec<_>>();
    let output = generate(&paths);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().expect("journal output header").clone();
    let account_column = headers.iter().position(|field| field == "account").unwrap();
    let side_column = headers.iter().position(|field| field == "side").unwrap();
    let currency_column = headers
        .iter()
        .position(|field| field == "currency")
        .unwrap();
    let amount_column = headers.iter().position(|field| field == "amount").unwrap();
    let sales_doc_column = headers
        .iter()
        .position(|field| field == "sales_document_number")
        .unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows.iter()
            .map(|row| (
                row.get(account_column).unwrap(),
                row.get(side_column).unwrap(),
                row.get(currency_column).unwrap(),
                row.get(amount_column).unwrap(),
                row.get(sales_doc_column).unwrap(),
            ))
            .collect::<Vec<_>>(),
        [
            ("121001", "D", "MN", "118.00", "F001-000123"),
            ("701001", "H", "MN", "100.00", "F001-000123"),
            ("401111", "H", "MN", "18.00", "F001-000123"),
        ]
    );
    for (path, original) in source_paths.iter().zip(originals) {
        assert_eq!(fs::read(path).expect("read source CSV"), original);
    }
}
