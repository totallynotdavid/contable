use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADER_FIELDS: [&str; 15] = [
    "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL", "CTIPO",
    "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
];

const DETAIL_FIELDS: [&str; 41] = [
    "DSUBDIA", "DCOMPRO", "DSECUE", "DFECCOM", "DCUENTA", "DCODANE", "DCENCOS", "DCODMON", "DDH",
    "DIMPORT", "DTIPDOC", "DNUMDOC", "DFECDOC", "DFECVEN", "DAREA", "DFLAG", "DXGLOSA", "DUSIMPOR",
    "DMNIMPOR", "DCODARC", "DCODANE2", "DTIPCAM", "DMONCOM", "DCOLCOM", "DBASCOM", "DINACOM",
    "DIGVCOM", "DTPCONV", "DFLGCOM", "DANECOM", "DTIPACO", "DMEDPAG", "DTIDREF", "DNDOREF",
    "DFECREF", "DBIMREF", "DIGVREF", "DTIPDOR", "DNUMDOR", "DFECDO2", "DMAQREF",
];

fn fixture_dir() -> PathBuf {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("contable-ctmovi40-{}-{id}", std::process::id()));
    fs::create_dir(&path).expect("create fixture directory");
    path
}

fn csv_row(fields: &[&str], values: &[(&str, &str)]) -> Vec<String> {
    let mut row = vec![String::new(); fields.len()];
    for (name, value) in values {
        let index = fields.iter().position(|field| field == name).unwrap();
        row[index] = (*value).to_owned();
    }
    row
}

fn write_csv(path: &Path, fields: &[&str], rows: &[Vec<String>]) {
    let mut writer = csv::Writer::from_path(path).expect("open fixture CSV");
    writer.write_record(fields).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

fn run_preview(status: &str, total: &str) -> (PathBuf, Output) {
    let directory = fixture_dir();
    let header_path = directory.join("CC.csv");
    let detail_path = directory.join("CD.csv");
    let year_map_path = directory.join("year-map.csv");
    write_csv(
        &header_path,
        &HEADER_FIELDS,
        &[csv_row(
            &HEADER_FIELDS,
            &[
                ("CSUBDIA", "01"),
                ("CCOMPRO", "160001"),
                ("CFECCOM", "010116"),
                ("CCODMON", "MN"),
                ("CSITUA", status),
                ("CTOTAL", total),
                ("CFLAG", "N"),
            ],
        )],
    );
    write_csv(
        &detail_path,
        &DETAIL_FIELDS,
        &[
            csv_row(
                &DETAIL_FIELDS,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "160001"),
                    ("DSECUE", "0001"),
                    ("DFECCOM", "010116"),
                    ("DCUENTA", "101001"),
                    ("DCODMON", "MN"),
                    ("DDH", "D"),
                    ("DIMPORT", "100.00"),
                    ("DMNIMPOR", "100.00"),
                    ("DUSIMPOR", "0.00"),
                    ("DFLAG", "N"),
                ],
            ),
            csv_row(
                &DETAIL_FIELDS,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "160001"),
                    ("DSECUE", "0002"),
                    ("DFECCOM", "010116"),
                    ("DCUENTA", "421001"),
                    ("DCODMON", "MN"),
                    ("DDH", "H"),
                    ("DIMPORT", "100.00"),
                    ("DMNIMPOR", "100.00"),
                    ("DUSIMPOR", "0.00"),
                    ("DFLAG", "N"),
                ],
            ),
        ],
    );
    write_csv(
        &year_map_path,
        &["year_suffix", "year"],
        &[vec!["16".to_owned(), "2016".to_owned()]],
    );
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctmovi40",
            "previsualizar",
            "2016",
            header_path.to_str().unwrap(),
            detail_path.to_str().unwrap(),
            year_map_path.to_str().unwrap(),
        ])
        .output()
        .expect("run CTMOVI40 preview");
    (directory, output)
}

fn run_preview_with_optional_fields(
    optional_fields: &[(&str, &str)],
    cli_options: &[&str],
) -> (PathBuf, Output) {
    let directory = fixture_dir();
    let header_path = directory.join("CC.csv");
    let detail_path = directory.join("CD.csv");
    let year_map_path = directory.join("year-map.csv");
    write_csv(
        &header_path,
        &HEADER_FIELDS,
        &[csv_row(
            &HEADER_FIELDS,
            &[
                ("CSUBDIA", "01"),
                ("CCOMPRO", "010001"),
                ("CFECCOM", "010116"),
                ("CCODMON", "MN"),
                ("CSITUA", "P"),
                ("CGLOSA", "Pending voucher"),
                ("CTOTAL", "0.00"),
                ("CFLAG", "N"),
            ],
        )],
    );
    let mut detail_fields = DETAIL_FIELDS.to_vec();
    detail_fields.extend(optional_fields.iter().map(|(name, _)| *name));
    let detail = |sequence, account, side| {
        let mut values = vec![
            ("DSUBDIA", "01"),
            ("DCOMPRO", "010001"),
            ("DSECUE", sequence),
            ("DFECCOM", "010116"),
            ("DCUENTA", account),
            ("DCODMON", "MN"),
            ("DDH", side),
            ("DIMPORT", "100.00"),
            ("DMNIMPOR", "100.00"),
            ("DUSIMPOR", "0.00"),
            ("DFLAG", "N"),
        ];
        values.extend(optional_fields.iter().copied());
        csv_row(&detail_fields, &values)
    };
    write_csv(
        &detail_path,
        &detail_fields,
        &[detail("0001", "101001", "D"), detail("0002", "421001", "H")],
    );
    write_csv(
        &year_map_path,
        &["year_suffix", "year"],
        &[vec!["16".to_owned(), "2016".to_owned()]],
    );
    let mut args = vec![
        "ctmovi40",
        "previsualizar",
        "2016",
        header_path.to_str().unwrap(),
        detail_path.to_str().unwrap(),
        year_map_path.to_str().unwrap(),
    ];
    args.extend_from_slice(cli_options);
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run CTMOVI40 preview with optional SQL detail fields");
    (directory, output)
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn csv_records(output: &Output) -> Vec<csv::StringRecord> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(output.stdout.as_slice())
        .records()
        .collect::<Result<_, _>>()
        .expect("parse CSV output")
}

#[test]
fn sql_templates_are_available_through_the_ctmovi40_cli_route() {
    let header = run(&["ctmovi40", "plantilla", "cc"]);
    assert!(
        header.status.success(),
        "{}",
        String::from_utf8_lossy(&header.stderr)
    );
    let rows = csv_records(&header);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].iter().collect::<Vec<_>>(),
        [
            "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL",
            "CTIPO", "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
        ]
    );

    let year_map = run(&["ctmovi40", "plantilla", "year-map", "2016"]);
    assert!(
        year_map.status.success(),
        "{}",
        String::from_utf8_lossy(&year_map.stderr)
    );
    assert_eq!(
        csv_records(&year_map),
        [
            csv::StringRecord::from(vec!["year_suffix", "year"]),
            csv::StringRecord::from(vec!["16", "2016"]),
        ]
    );
}

#[test]
fn finalized_sql_voucher_total_matches_debit_dimport_and_pending_total_is_not_assumed() {
    let (matching_dir, matching) = run_preview("F", "100.00");
    assert!(
        matching.status.success(),
        "{}",
        String::from_utf8_lossy(&matching.stderr)
    );
    assert_eq!(csv_records(&matching).len(), 3);
    fs::remove_dir_all(matching_dir).unwrap();

    let (mismatch_dir, mismatch) = run_preview("F", "99.99");
    assert!(!mismatch.status.success());
    let error = String::from_utf8_lossy(&mismatch.stderr);
    assert!(error.contains("CTOTAL 99.99"), "{error}");
    assert!(error.contains("debit DIMPORT total 100.00"), "{error}");
    fs::remove_dir_all(mismatch_dir).unwrap();

    let (pending_dir, pending) = run_preview("P", "0.00");
    assert!(
        pending.status.success(),
        "{}",
        String::from_utf8_lossy(&pending.stderr)
    );
    fs::remove_dir_all(pending_dir).unwrap();
}

#[test]
fn normalizes_optional_dfeccom2_into_the_journal_import() {
    let (directory, output) = run_preview_with_optional_fields(&[("DFECCOM2", "150216")], &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let dfeccom2 = headers
        .iter()
        .position(|header| header == "dfeccom2")
        .unwrap();
    for row in reader.records() {
        assert_eq!(row.unwrap().get(dfeccom2), Some("2016-02-15"));
    }

    let (journal_headers, journal_rows) = import_preview(&directory);
    let journal_dfeccom2 = journal_headers
        .iter()
        .position(|header| header == "dfeccom2")
        .unwrap();
    for row in journal_rows {
        assert_eq!(row.get(journal_dfeccom2), Some("2016-02-15"));
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn preserves_every_optional_sql_detail_field_subset_through_import() {
    let available = [
        ("DTEIMPOR", "42.50", "te_amount", "42.50"),
        ("DFECCOM2", "150216", "dfeccom2", "2016-02-15"),
        (
            "DFECDOC2",
            "2016-01-15 00:00:00.000",
            "legacy_dfecdoc2",
            "2016-01-15 00:00:00.000",
        ),
        (
            "DFECVEN2",
            "2016-02-14 00:00:00.000",
            "legacy_dfecven2",
            "2016-02-14 00:00:00.000",
        ),
    ];

    for mask in 1..(1 << available.len()) {
        let mut optional_fields = available
            .iter()
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, (source, value, _, _))| (*source, *value))
            .collect::<Vec<_>>();
        if mask % 2 == 1 {
            optional_fields.reverse();
        }
        let (directory, output) = run_preview_with_optional_fields(&optional_fields, &[]);
        assert!(
            output.status.success(),
            "mask {mask}: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let (journal_headers, journal_rows) = import_preview(&directory);
        for (source, _, journal_field, expected) in available
            .iter()
            .filter(|(source, _, _, _)| optional_fields.iter().any(|(field, _)| field == source))
        {
            let column = journal_headers
                .iter()
                .position(|header| header == *journal_field)
                .unwrap_or_else(|| panic!("mask {mask}: missing journal field {journal_field}"));
            for row in &journal_rows {
                assert_eq!(
                    row.get(column),
                    Some(*expected),
                    "mask {mask}: {source} was not preserved as {journal_field}"
                );
            }
        }
        fs::remove_dir_all(directory).unwrap();
    }
}

#[test]
fn configured_te_currency_flows_through_preview_and_import_and_uses_table_03() {
    let (directory, preview) = run_preview_with_optional_fields(
        &[
            ("DTEIMPOR", "42.50"),
            ("DFECCOM2", "150216"),
            ("DFECDOC2", "2016-01-15 00:00:00.000"),
        ],
        &["--te-currency", "EUR"],
    );
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let mut preview_reader = csv::Reader::from_reader(preview.stdout.as_slice());
    let preview_headers = preview_reader.headers().unwrap().clone();
    let preview_te_currency = preview_headers
        .iter()
        .position(|header| header == "te_currency")
        .expect("preview includes configured terminal currency");
    for row in preview_reader.records() {
        assert_eq!(row.unwrap().get(preview_te_currency), Some("EUR"));
    }

    let imported = run_import_preview(
        &directory,
        &["--te-currency", "EUR"],
        "table,code,name\n03,MN,Sol\n03,US,Dollar\n03,EUR,Euro\n",
        true,
    );
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut journal = csv::Reader::from_path(directory.join("journal-new.csv")).unwrap();
    let headers = journal.headers().unwrap().clone();
    let te_currency = headers
        .iter()
        .position(|header| header == "te_currency")
        .expect("journal includes configured terminal currency");
    for row in journal.records() {
        assert_eq!(row.unwrap().get(te_currency), Some("EUR"));
    }

    let unknown = run_import_preview(
        &directory,
        &["--te-currency", "EUR"],
        "table,code,name\n03,MN,Sol\n03,US,Dollar\n",
        false,
    );
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown Table 03 te_currency EUR"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn te_currency_requires_dteimpor_and_rejects_mn_or_us() {
    let (directory, missing_te) = run_preview_with_optional_fields(&[], &["--te-currency", "EUR"]);
    assert!(!missing_te.status.success());
    assert!(String::from_utf8_lossy(&missing_te.stderr).contains("requires the optional DTEIMPOR"));

    let (base_currency_dir, base_currency) =
        run_preview_with_optional_fields(&[("DTEIMPOR", "42.50")], &["--te-currency", "MN"]);
    assert!(!base_currency.status.success());
    assert!(String::from_utf8_lossy(&base_currency.stderr).contains("third currency"));
    fs::remove_dir_all(directory).unwrap();
    fs::remove_dir_all(base_currency_dir).unwrap();
}

fn import_preview(directory: &Path) -> (csv::StringRecord, Vec<csv::StringRecord>) {
    let imported = run_import_preview(
        directory,
        &[],
        "table,code,name\n03,MN,Sol\n03,US,Dollar\n03,EUR,Euro\n",
        false,
    );
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut reader = csv::Reader::from_path(directory.join("journal-new.csv")).unwrap();
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    (headers, rows)
}

fn run_import_preview(
    directory: &Path,
    options: &[&str],
    general_table_data: &str,
    journal_has_te_currency: bool,
) -> Output {
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let general_tables = directory.join("general-tables.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");
    let header_input = directory.join("CC.csv");
    let detail_input = directory.join("CD.csv");
    let year_map = directory.join("year-map.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    let journal_header = if journal_has_te_currency {
        "date,subjournal,voucher,currency,account,side,amount,te_currency\n"
    } else {
        "date,subjournal,voucher,currency,account,side,amount\n"
    };
    fs::write(&journal, journal_header).unwrap();
    fs::write(
        &accounts,
        "code,name,type\n101001,Cash,A\n421001,Payable,P\n",
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(&general_tables, general_table_data).unwrap();
    let mut args = vec![
        "ctmovi40",
        "importar",
        "2016",
        header_input.to_str().unwrap(),
        detail_input.to_str().unwrap(),
        year_map.to_str().unwrap(),
        periods.to_str().unwrap(),
        states.to_str().unwrap(),
        journal.to_str().unwrap(),
        accounts.to_str().unwrap(),
        subjournals.to_str().unwrap(),
        journal_output.to_str().unwrap(),
        states_output.to_str().unwrap(),
        "-",
        "-",
        "-",
        "-",
        general_tables.to_str().unwrap(),
    ];
    args.extend_from_slice(options);
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run CTMOVI40 import")
}
