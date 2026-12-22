use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    directory: PathBuf,
    purchase_accounts: PathBuf,
    purchase_documents: PathBuf,
    purchase_subjournals: PathBuf,
    settings: PathBuf,
    accounts: PathBuf,
    annexes: PathBuf,
    document_types: PathBuf,
    subjournals: PathBuf,
    centers: PathBuf,
    areas: PathBuf,
    journal: PathBuf,
    prepared_journal: PathBuf,
    header: PathBuf,
    details: PathBuf,
    import: PathBuf,
    general_tables: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let directory = temp_dir();
        let fixture = Self {
            purchase_accounts: directory.join("purchase-accounts.csv"),
            purchase_documents: directory.join("purchase-documents.csv"),
            purchase_subjournals: directory.join("purchase-subjournals.csv"),
            settings: directory.join("purchase-settings.csv"),
            accounts: directory.join("accounts.csv"),
            annexes: directory.join("annexes.csv"),
            document_types: directory.join("document-types.csv"),
            subjournals: directory.join("subjournals.csv"),
            centers: directory.join("centers.csv"),
            areas: directory.join("areas.csv"),
            journal: directory.join("journal.csv"),
            prepared_journal: directory.join("journal-prepared.csv"),
            header: directory.join("purchase-header.csv"),
            details: directory.join("purchase-details.csv"),
            import: directory.join("import.csv"),
            general_tables: directory.join("general-tables.csv"),
            directory,
        };
        fs::write(&fixture.purchase_accounts, "account,currency\n421001,MN\n").unwrap();
        fs::write(
            &fixture.purchase_documents,
            "document_type,side,requires_due_date\n01,D,N\n",
        )
        .unwrap();
        fs::write(
            &fixture.purchase_subjournals,
            "subjournal,purchase_column,pdb_destination,external_purchase\n08,1,,N\n",
        )
        .unwrap();
        fs::write(
            &fixture.settings,
            "generic_supplier,isc_account,igv_account,igv_rate,cash_igv_account,reference_annex,perception_account\nP999,,401111,18,,,-\n",
        )
        .unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,annex_type,requires_cost_center,registration_mode\n",
                "421001,Accounts payable,P,P,false,M\n",
                "401111,IGV,P,,false,M\n",
                "630101,Office expense,G,,false,M\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.annexes,
            concat!(
                "type,code,name,reference,ruc,currency,status\n",
                "P,P001,Supplier,,20123456789,MN,V\n",
                "P,P999,Generic supplier,,20111111111,MN,V\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.document_types,
            "table,code,name,side\n06,01,Invoice,\n",
        )
        .unwrap();
        fs::write(&fixture.subjournals, "code,name\n08,Purchases\n").unwrap();
        fs::write(&fixture.centers, "code,name\n").unwrap();
        fs::write(&fixture.areas, "code,name\n").unwrap();
        fs::write(
            &fixture.journal,
            "date,subjournal,voucher,currency,account,side,amount\n",
        )
        .unwrap();
        fs::write(
            &fixture.header,
            concat!(
                "date,voucher,payable_account,subjournal,provider,ruc,provider_name,document_type,document_number,document_date,due_date,reference_annex,cost_center,area,document_reference_2_type,document_reference_2_number,document_reference_2_date,net_amount,igv_amount,igv_rate,isc_amount,total_amount,igv_annex,isc_annex,deduction_number,deduction_date,deduction_amount,tax_rate_type,tax_rate,tax_base,payment_method,memo\n",
                "2025-01-15,AUTO,421001,08,P001,-,-,01,F001-000123,2025-01-10,-,-,-,-,-,-,-,100.00,18.00,18.00,0.00,118.00,-,-,-,-,0.00,-,-,-,-,Factura F001-000123\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.details,
            concat!(
                "account,side,amount,annex,cost_center,area,due_date,reference_annex,document_type,document_number,document_date,document_reference_2_type,document_reference_2_number,document_reference_2_date,payment_method,account_tax_rate_type,memo\n",
                "630101,D,100.00,-,-,-,-,-,-,-,-,-,-,-,-,-,Importación\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.import,
            concat!(
                "customs_declaration,liquidation_type,liquidation_destination,purchase_order,shipment,liquidation_memo\n",
                "DUA-0001,01,,OC-0001,EMB-0001,Importación de repuestos\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.general_tables,
            "table,code,name\n86,01,Destino Aduanero\n",
        )
        .unwrap();
        fixture
    }

    fn base_args(&self) -> Vec<String> {
        [
            &self.purchase_accounts,
            &self.purchase_documents,
            &self.purchase_subjournals,
            &self.settings,
            &self.accounts,
            &self.annexes,
            &self.document_types,
            &self.subjournals,
            &self.centers,
            &self.areas,
            &self.prepared_journal,
            &self.header,
            &self.details,
            &self.import,
        ]
        .into_iter()
        .map(|path| path.display().to_string())
        .collect()
    }

    fn input_paths(&self) -> [&Path; 16] {
        [
            &self.purchase_accounts,
            &self.purchase_documents,
            &self.purchase_subjournals,
            &self.settings,
            &self.accounts,
            &self.annexes,
            &self.document_types,
            &self.subjournals,
            &self.centers,
            &self.areas,
            &self.journal,
            &self.prepared_journal,
            &self.header,
            &self.details,
            &self.import,
            &self.general_tables,
        ]
    }

    fn set_custom_conversion(&self) {
        let mut reader = csv::Reader::from_path(&self.header).unwrap();
        let headers = reader.headers().unwrap().clone();
        let source = reader.records().next().unwrap().unwrap();
        let conversion = [
            ("conversion_type", "C"),
            ("rate_date", ""),
            ("rate_selection", ""),
            ("custom_rate", "3.70"),
        ];
        let mut output_headers = csv::StringRecord::new();
        let mut output_row = csv::StringRecord::new();
        for (index, field) in headers.iter().enumerate() {
            output_headers.push_field(field);
            output_row.push_field(
                conversion
                    .iter()
                    .find_map(|(name, value)| (*name == field).then_some(*value))
                    .unwrap_or_else(|| source.get(index).unwrap()),
            );
        }
        for (field, value) in conversion {
            if !headers.iter().any(|header| header == field) {
                output_headers.push_field(field);
                output_row.push_field(value);
            }
        }
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(&output_headers).unwrap();
        writer.write_record(&output_row).unwrap();
        let bytes = writer.into_inner().unwrap();
        fs::write(&self.header, bytes).unwrap();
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
        let path = root.join(format!("contable-ctmovi36-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique CTMOVI36 test directory");
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn output_value<'a>(
    headers: &csv::StringRecord,
    row: &'a csv::StringRecord,
    field: &str,
) -> &'a str {
    let index = headers
        .iter()
        .position(|header| header == field)
        .unwrap_or_else(|| panic!("missing CTMOVI36 output column {field}"));
    row.get(index).unwrap()
}

#[test]
fn ctmovi36_requires_general_tables_and_preserves_import_references() {
    let fixture = Fixture::new();
    let prepared = run([
        "ctmovi36",
        "preparar-journal",
        fixture.journal.to_str().unwrap(),
    ]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    let prepared_text = String::from_utf8(prepared.stdout).unwrap();
    for field in [
        "source_import_customs_declaration",
        "source_import_liquidation_type",
        "source_import_liquidation_destination",
        "source_import_purchase_order",
        "source_import_shipment",
        "source_import_liquidation_memo",
    ] {
        assert!(prepared_text.lines().next().unwrap().contains(field));
    }
    fs::write(&fixture.prepared_journal, prepared_text).unwrap();

    let missing_general_tables = run(["ctmovi36".to_owned(), "generar".to_owned()]
        .into_iter()
        .chain(fixture.base_args()));
    assert!(!missing_general_tables.status.success());
    assert!(missing_general_tables.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing_general_tables.stderr).contains("GENERAL_TABLES.csv"));
    assert!(
        String::from_utf8_lossy(&missing_general_tables.stderr)
            .contains("contable ctmovi36 preparar-journal JOURNAL.csv | generar")
    );

    let source_bytes = fixture
        .input_paths()
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();
    let output = run(["ctmovi36".to_owned(), "generar".to_owned()]
        .into_iter()
        .chain(fixture.base_args())
        .chain(["-".to_owned(), fixture.general_tables.display().to_string()]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 3);
    let payable = rows
        .iter()
        .find(|row| output_value(&headers, row, "account") == "421001")
        .unwrap();
    assert_eq!(output_value(&headers, payable, "side"), "H");
    assert_eq!(output_value(&headers, payable, "amount"), "118.00");
    let expense = rows
        .iter()
        .find(|row| output_value(&headers, row, "account") == "630101")
        .unwrap();
    assert_eq!(output_value(&headers, expense, "side"), "D");
    assert_eq!(output_value(&headers, expense, "amount"), "100.00");
    let igv = rows
        .iter()
        .find(|row| output_value(&headers, row, "account") == "401111")
        .unwrap();
    assert_eq!(output_value(&headers, igv, "side"), "D");
    assert_eq!(output_value(&headers, igv, "amount"), "18.00");

    for row in &rows {
        assert_eq!(
            output_value(&headers, row, "legacy_dimport"),
            output_value(&headers, row, "amount")
        );
        assert_eq!(
            output_value(&headers, row, "source_import_customs_declaration"),
            "DUA-0001"
        );
        assert_eq!(
            output_value(&headers, row, "source_import_liquidation_type"),
            "01"
        );
        assert_eq!(
            output_value(&headers, row, "source_import_liquidation_destination"),
            "Destino Aduanero"
        );
        assert_eq!(
            output_value(&headers, row, "source_import_purchase_order"),
            "OC-0001"
        );
        assert_eq!(
            output_value(&headers, row, "source_import_shipment"),
            "EMB-0001"
        );
        assert_eq!(
            output_value(&headers, row, "source_import_liquidation_memo"),
            "Importación de repuestos"
        );
    }
    assert_eq!(
        fixture
            .input_paths()
            .iter()
            .map(|path| fs::read(path).unwrap())
            .collect::<Vec<_>>(),
        source_bytes
    );

    let invalid_general_tables = fixture.directory.join("general-tables-invalid.csv");
    fs::write(
        &invalid_general_tables,
        "table,code,name\n86,02,Otro destino\n",
    )
    .unwrap();
    let rejected = run(["ctmovi36".to_owned(), "generar".to_owned()]
        .into_iter()
        .chain(fixture.base_args())
        .chain(["-".to_owned(), invalid_general_tables.display().to_string()]));
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("Table 86 has no liquidation type 01")
    );
}

#[test]
fn ctmovi36_preserves_dimport_when_conversion_replaces_source_amount() {
    let fixture = Fixture::new();
    fixture.set_custom_conversion();
    let prepared = run([
        "ctmovi36",
        "preparar-journal",
        fixture.journal.to_str().unwrap(),
    ]);
    assert!(
        prepared.status.success(),
        "{}",
        String::from_utf8_lossy(&prepared.stderr)
    );
    fs::write(&fixture.prepared_journal, prepared.stdout).unwrap();

    let output = run(["ctmovi36".to_owned(), "generar".to_owned()]
        .into_iter()
        .chain(fixture.base_args())
        .chain(["-".to_owned(), fixture.general_tables.display().to_string()]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    let expense = rows
        .iter()
        .find(|row| output_value(&headers, row, "account") == "630101")
        .unwrap();
    assert_eq!(output_value(&headers, expense, "legacy_dimport"), "100.00");
    assert_eq!(output_value(&headers, expense, "mn_amount"), "100.00");
    assert_eq!(output_value(&headers, expense, "us_amount"), "27.03");
}
