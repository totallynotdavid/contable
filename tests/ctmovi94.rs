use std::{
    fs,
    path::{Path, PathBuf},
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
                std::env::temp_dir().join(format!("contable-ctmovi94-{}-{id}", std::process::id()));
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

fn path_arg(path: &Path) -> String {
    path.to_str().expect("UTF-8 fixture path").to_owned()
}

fn set_field(row: &mut [String], name: &str, value: &str) {
    let index = NATIVE_HEADERS
        .iter()
        .position(|header| *header == name)
        .expect("native template field");
    row[index] = value.to_owned();
}

fn write_voucher(path: &Path, voucher: &str) {
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(NATIVE_HEADERS).unwrap();
    for (account, side) in [("101", "D"), ("201", "H")] {
        let mut row = vec![String::new(); NATIVE_HEADERS.len()];
        for (name, value) in [
            ("subjournal", "01"),
            ("voucher", voucher),
            ("date", "2025-01-02"),
            ("currency", "MN"),
            ("voucher_description", "Cheque batch import"),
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
}

fn validation_args(
    periods: &Path,
    states: &Path,
    journal: &Path,
    input: &Path,
    accounts: &Path,
    subjournals: &Path,
    numbering_mode: &str,
    numbering_input: Option<&Path>,
    general_tables: &Path,
) -> Vec<String> {
    [
        "ctmovi94".to_owned(),
        "carga-csv".to_owned(),
        "validar".to_owned(),
        path_arg(periods),
        path_arg(states),
        path_arg(journal),
        path_arg(input),
        path_arg(accounts),
        path_arg(subjournals),
        numbering_mode.to_owned(),
        numbering_input
            .map(path_arg)
            .unwrap_or_else(|| "-".to_owned()),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(general_tables),
    ]
    .into()
}

fn import_args(
    periods: &Path,
    states: &Path,
    journal: &Path,
    input: &Path,
    accounts: &Path,
    subjournals: &Path,
    numbering_mode: &str,
    numbering_input: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: Option<&Path>,
    general_tables: &Path,
) -> Vec<String> {
    [
        "ctmovi94".to_owned(),
        "carga-csv".to_owned(),
        "importar".to_owned(),
        path_arg(periods),
        path_arg(states),
        path_arg(journal),
        path_arg(input),
        path_arg(accounts),
        path_arg(subjournals),
        numbering_mode.to_owned(),
        numbering_input
            .map(path_arg)
            .unwrap_or_else(|| "-".to_owned()),
        "-".to_owned(),
        path_arg(journal_output),
        path_arg(states_output),
        numbering_output
            .map(path_arg)
            .unwrap_or_else(|| "-".to_owned()),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        "-".to_owned(),
        path_arg(general_tables),
    ]
    .into()
}

fn assert_imported_voucher(journal: &Path, states: &Path, voucher: &str) {
    let mut journal_reader = csv::Reader::from_path(journal).unwrap();
    let headers = journal_reader.headers().unwrap().clone();
    let column = |name: &str| {
        headers
            .iter()
            .position(|header| header == name)
            .expect("journal output field")
    };
    let rows = journal_reader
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
        rows,
        [
            (
                "2025-01-02".to_owned(),
                "01".to_owned(),
                voucher.to_owned(),
                "MN".to_owned(),
                "101".to_owned(),
                "D".to_owned(),
                "100.00".to_owned(),
            ),
            (
                "2025-01-02".to_owned(),
                "01".to_owned(),
                voucher.to_owned(),
                "MN".to_owned(),
                "201".to_owned(),
                "H".to_owned(),
                "100.00".to_owned(),
            ),
        ]
    );

    let mut states_reader = csv::Reader::from_path(states).unwrap();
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
        Some(voucher)
    );
}

#[test]
fn ctmovi94_emits_the_native_voucher_import_template() {
    let output = run(&[
        "ctmovi94".to_owned(),
        "carga-csv".to_owned(),
        "plantilla".to_owned(),
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(output.stdout.as_slice())
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].iter().collect::<Vec<_>>(), NATIVE_HEADERS);
}

#[test]
fn ctmovi94_validates_and_imports_preserved_or_generated_numbers() {
    let fixture = Fixture::new();
    let periods = fixture.path("periods.csv");
    let states = fixture.path("states.csv");
    let journal = fixture.path("journal.csv");
    let accounts = fixture.path("accounts.csv");
    let subjournals = fixture.path("subjournals.csv");
    let general_tables = fixture.path("general-tables.csv");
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

    let scenarios = [
        ("keep", "010001", None, "010001"),
        ("auto", "AUTO", Some("numbering.csv"), "010001"),
    ];
    let mut source_paths = vec![
        periods.clone(),
        states.clone(),
        journal.clone(),
        accounts.clone(),
        subjournals.clone(),
        general_tables.clone(),
    ];
    for (label, source_voucher, numbering_file, expected_voucher) in scenarios {
        let input = fixture.path(&format!("voucher-{label}.csv"));
        let journal_output = fixture.path(&format!("journal-{label}-new.csv"));
        let states_output = fixture.path(&format!("states-{label}-new.csv"));
        let numbering_input = numbering_file.map(|name| fixture.path(name));
        let numbering_output = numbering_file.map(|_| fixture.path("numbering-new.csv"));
        if let Some(path) = &numbering_input {
            fs::write(path, "month,subjournal,last_number\n2025-01,01,0000\n").unwrap();
            source_paths.push(path.clone());
        }
        write_voucher(&input, source_voucher);
        source_paths.push(input.clone());
        let source_before = source_paths
            .iter()
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect::<Vec<_>>();

        let validation = run(&validation_args(
            &periods,
            &states,
            &journal,
            &input,
            &accounts,
            &subjournals,
            label,
            numbering_input.as_deref(),
            &general_tables,
        ));
        assert!(
            validation.status.success(),
            "{label} validation failed: {}",
            String::from_utf8_lossy(&validation.stderr)
        );
        assert_eq!(
            String::from_utf8(validation.stdout).unwrap(),
            format!(
                "source_subjournal,source_voucher,subjournal,voucher,detail_lines\n01,{source_voucher},01,{expected_voucher},2\n"
            )
        );

        let imported = run(&import_args(
            &periods,
            &states,
            &journal,
            &input,
            &accounts,
            &subjournals,
            label,
            numbering_input.as_deref(),
            &journal_output,
            &states_output,
            numbering_output.as_deref(),
            &general_tables,
        ));
        assert!(
            imported.status.success(),
            "{label} import failed: {}",
            String::from_utf8_lossy(&imported.stderr)
        );
        assert_imported_voucher(&journal_output, &states_output, expected_voucher);
        if let Some(path) = numbering_output {
            assert_eq!(
                fs::read_to_string(path).unwrap(),
                "month,subjournal,last_number\n2025-01,01,0001\n"
            );
        }
        for (path, expected) in source_before {
            assert_eq!(
                fs::read(&path).unwrap(),
                expected,
                "source changed: {}",
                path.display()
            );
        }
    }
}
