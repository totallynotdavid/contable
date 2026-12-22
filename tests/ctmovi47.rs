use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

const NATIVE_HEADERS: [&str; 40] = [
    "subjournal",
    "voucher",
    "date",
    "currency",
    "voucher_description",
    "custom_rate",
    "conversion_kind",
    "conversion_flag",
    "conversion_date",
    "account",
    "annex",
    "cost_center",
    "side",
    "original_amount",
    "us_amount",
    "mn_amount",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "memo",
    "reference_annex",
    "payment_method",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "cash_register_machine_number",
    "document_reference_2_base",
    "document_reference_2_igv",
    "machine_reference_type",
    "cash_register_number",
    "operation_date",
    "tax_rate_type",
    "tax_rate",
    "tax_base_usd",
    "tax_base_mn",
    "conversion_rate_selection",
    "igv_without_credit",
    "igv_rate",
];

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        loop {
            let id = NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("contable-ctmovi47-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create fixture directory: {error}"),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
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

fn csv_records(bytes: &[u8]) -> Vec<csv::StringRecord> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(bytes)
        .records()
        .collect::<Result<_, _>>()
        .expect("parse CSV output")
}

fn set_field(row: &mut [String], name: &str, value: &str) {
    let index = NATIVE_HEADERS
        .iter()
        .position(|header| *header == name)
        .expect("native template field");
    row[index] = value.to_owned();
}

fn path_arg(path: &std::path::Path) -> String {
    path.to_str().expect("UTF-8 fixture path").to_owned()
}

#[test]
fn ctmovi47_emits_the_native_voucher_import_template() {
    let output = run(&[
        "ctmovi47".to_owned(),
        "carga-csv".to_owned(),
        "plantilla".to_owned(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let rows = csv_records(&output.stdout);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].iter().collect::<Vec<_>>(), NATIVE_HEADERS);
}

#[test]
fn ctmovi47_validates_and_imports_csv_vouchers_without_changing_sources() {
    let fixture = Fixture::new();
    let periods = fixture.path("periods.csv");
    let states = fixture.path("states.csv");
    let journal = fixture.path("journal.csv");
    let input = fixture.path("voucher-import.csv");
    let accounts = fixture.path("accounts.csv");
    let subjournals = fixture.path("subjournals.csv");
    let general_tables = fixture.path("general-tables.csv");
    let journal_output = fixture.path("journal-new.csv");
    let states_output = fixture.path("states-new.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Equity,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &general_tables,
        "table,code,name\n03,MN,National currency\n",
    )
    .unwrap();

    let mut writer = csv::Writer::from_path(&input).unwrap();
    writer.write_record(NATIVE_HEADERS).unwrap();
    for (account, side) in [("101", "D"), ("201", "H")] {
        let mut row = vec![String::new(); NATIVE_HEADERS.len()];
        for (name, value) in [
            ("subjournal", "01"),
            ("voucher", "010001"),
            ("date", "2025-01-02"),
            ("currency", "MN"),
            ("voucher_description", "Batch import"),
            ("conversion_kind", "M"),
            ("conversion_flag", "N"),
            ("mn_amount", "100.00"),
        ] {
            set_field(&mut row, name, value);
        }
        set_field(&mut row, "account", account);
        set_field(&mut row, "side", side);
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();

    let source_paths = [
        &periods,
        &states,
        &journal,
        &input,
        &accounts,
        &subjournals,
        &general_tables,
    ];
    let source_before = source_paths
        .iter()
        .map(|path| (path.to_path_buf(), fs::read(path).unwrap()))
        .collect::<Vec<_>>();

    let validation = run(&[
        "ctmovi47".to_owned(),
        "carga-csv".to_owned(),
        "validar".to_owned(),
        path_arg(&periods),
        path_arg(&states),
        path_arg(&journal),
        path_arg(&input),
        path_arg(&accounts),
        path_arg(&subjournals),
        "keep".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(&general_tables),
    ]);
    assert!(
        validation.status.success(),
        "{}",
        String::from_utf8_lossy(&validation.stderr)
    );
    assert_eq!(
        String::from_utf8(validation.stdout).unwrap(),
        "source_subjournal,source_voucher,subjournal,voucher,detail_lines\n01,010001,01,010001,2\n"
    );

    let missing_currency_tables = fixture.path("general-tables-missing-currency.csv");
    fs::write(
        &missing_currency_tables,
        "table,code,name\n02,01,General journal\n",
    )
    .unwrap();
    let rejected = run(&[
        "ctmovi47".to_owned(),
        "carga-csv".to_owned(),
        "validar".to_owned(),
        path_arg(&periods),
        path_arg(&states),
        path_arg(&journal),
        path_arg(&input),
        path_arg(&accounts),
        path_arg(&subjournals),
        "keep".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(&missing_currency_tables),
    ]);
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("general-tables CSV must contain Table 03"),
        "{}",
        String::from_utf8_lossy(&rejected.stderr)
    );

    let imported = run(&[
        "ctmovi47".to_owned(),
        "carga-csv".to_owned(),
        "importar".to_owned(),
        path_arg(&periods),
        path_arg(&states),
        path_arg(&journal),
        path_arg(&input),
        path_arg(&accounts),
        path_arg(&subjournals),
        "keep".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(&journal_output),
        path_arg(&states_output),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(&general_tables),
    ]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    assert_eq!(
        String::from_utf8(imported.stdout).unwrap(),
        "source_subjournal,source_voucher,subjournal,voucher,detail_lines\n01,010001,01,010001,2\n"
    );

    let mut journal_reader = csv::Reader::from_path(&journal_output).unwrap();
    let journal_headers = journal_reader.headers().unwrap().clone();
    let column = |name: &str| {
        journal_headers
            .iter()
            .position(|header| header == name)
            .expect("journal output field")
    };
    let actual = journal_reader
        .records()
        .map(|record| {
            let row = record.unwrap();
            (
                row[column("date")].to_owned(),
                row[column("subjournal")].to_owned(),
                row[column("voucher")].to_owned(),
                row[column("currency")].to_owned(),
                row[column("account")].to_owned(),
                row[column("side")].to_owned(),
                row[column("amount")].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [
            (
                "2025-01-02".to_owned(),
                "01".to_owned(),
                "010001".to_owned(),
                "MN".to_owned(),
                "101".to_owned(),
                "D".to_owned(),
                "100.00".to_owned(),
            ),
            (
                "2025-01-02".to_owned(),
                "01".to_owned(),
                "010001".to_owned(),
                "MN".to_owned(),
                "201".to_owned(),
                "H".to_owned(),
                "100.00".to_owned(),
            ),
        ]
    );

    let mut states_reader = csv::Reader::from_path(&states_output).unwrap();
    let state_headers = states_reader.headers().unwrap().clone();
    let state = states_reader.records().next().unwrap().unwrap();
    assert_eq!(
        state.get(
            state_headers
                .iter()
                .position(|name| name == "status")
                .unwrap()
        ),
        Some("P")
    );
    assert_eq!(
        state.get(
            state_headers
                .iter()
                .position(|name| name == "voucher")
                .unwrap()
        ),
        Some("010001")
    );

    for (path, expected) in source_before {
        assert_eq!(
            fs::read(&path).unwrap(),
            expected,
            "source changed: {}",
            path.display()
        );
    }
}
