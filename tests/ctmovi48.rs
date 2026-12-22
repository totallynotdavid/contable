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
                std::env::temp_dir().join(format!("contable-ctmovi48-{}-{id}", std::process::id()));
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

fn cli_args(paths: &[PathBuf], start: &str, end: &str) -> Vec<String> {
    let mut args = vec!["ctmovi48".to_owned(), "generar".to_owned()];
    args.extend(paths[..10].iter().map(|path| path.display().to_string()));
    args.extend(paths[10..14].iter().map(|path| path.display().to_string()));
    args.extend([start.to_owned(), end.to_owned()]);
    args
}

#[test]
fn ctmovi48_selects_inclusive_document_dates_through_its_cli_route() {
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
            "code,name,type,annex_type,requires_cost_center,registration_mode,requires_document_reference\n",
            "421001,Accounts payable,P,P,false,M,N\n",
            "401111,IGV,P,,false,M,N\n",
            "630101,Office expense,G,,false,M,S\n",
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
    let parts = fixture.write(
        "warehouse-parts.csv",
        concat!(
            "entry_part,entry_date,entry_item,provider,account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
            "PE-START,2024-12-31,001,P001,630101,D,50.00,-,-,-,-,-,01,F001-START,2025-01-01,-,-,-,-,-,At start\n",
            "PE-END,2025-02-01,001,P001,630101,D,50.00,-,-,-,-,-,01,F001-END,2025-01-31,-,-,-,-,-,At end\n",
        ),
    );
    let selected = fixture.write("selected-parts.csv", "entry_part\nPE-START\nPE-END\n");
    let prepared_journal = fixture.0.join("journal-parts.csv");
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
        parts,
        selected,
    ];
    let source_paths = [
        &paths[0], &paths[1], &paths[2], &paths[3], &paths[4], &paths[5], &paths[6], &paths[7],
        &paths[8], &paths[9], &journal, &paths[11], &paths[12], &paths[13],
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
        "ctmovi48".to_owned(),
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
        "source_entry_part",
        "source_entry_date",
        "source_entry_item",
    ] {
        assert!(prepared_headers.iter().any(|header| header == field));
    }
    fs::write(&prepared_journal, prepared.stdout).expect("write prepared journal");

    let output = run(&cli_args(&paths, "2025-01-01", "2025-01-31"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().expect("voucher output headers").clone();
    let column = |name: &str| {
        headers
            .iter()
            .position(|header| header == name)
            .unwrap_or_else(|| panic!("missing output column {name}"))
    };
    let source_part = column("source_entry_part");
    let source_date = column("source_entry_date");
    let source_item = column("source_entry_item");
    let account = column("account");
    let side = column("side");
    let amount = column("amount");
    let rows = reader
        .records()
        .map(|record| record.expect("voucher output row"))
        .collect::<Vec<_>>();
    let details = rows
        .iter()
        .filter(|row| !row[source_part].is_empty())
        .map(|row| {
            (
                row[source_part].to_owned(),
                row[source_date].to_owned(),
                row[source_item].to_owned(),
                row[account].to_owned(),
                row[side].to_owned(),
                row[amount].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        details,
        [
            (
                "PE-START".to_owned(),
                "2024-12-31".to_owned(),
                "001".to_owned(),
                "630101".to_owned(),
                "D".to_owned(),
                "50.00".to_owned(),
            ),
            (
                "PE-END".to_owned(),
                "2025-02-01".to_owned(),
                "001".to_owned(),
                "630101".to_owned(),
                "D".to_owned(),
                "50.00".to_owned(),
            ),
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
}
