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

fn run_preview_with_dfeccom2(date: &str) -> (PathBuf, Output) {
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
    let detail_fields = DETAIL_FIELDS
        .into_iter()
        .chain(["DFECCOM2"])
        .collect::<Vec<_>>();
    write_csv(
        &detail_path,
        &detail_fields,
        &[
            csv_row(
                &detail_fields,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "010001"),
                    ("DSECUE", "0001"),
                    ("DFECCOM", "010116"),
                    ("DFECCOM2", date),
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
                &detail_fields,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "010001"),
                    ("DSECUE", "0002"),
                    ("DFECCOM", "010116"),
                    ("DFECCOM2", date),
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
        .expect("run CTMOVI40 preview with DFECCOM2");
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
    let (directory, output) = run_preview_with_dfeccom2("150216");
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

    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let general_tables = directory.join("general-tables.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        "code,name,type\n101001,Cash,A\n421001,Payable,P\n",
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &general_tables,
        "table,code,name\n03,MN,Sol\n03,US,Dollar\n",
    )
    .unwrap();
    let imported = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args([
            "ctmovi40",
            "importar",
            "2016",
            directory.join("CC.csv").to_str().unwrap(),
            directory.join("CD.csv").to_str().unwrap(),
            directory.join("year-map.csv").to_str().unwrap(),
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
        ])
        .output()
        .expect("import CTMOVI40 voucher containing DFECCOM2");
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut journal_reader = csv::Reader::from_path(journal_output).unwrap();
    let journal_headers = journal_reader.headers().unwrap().clone();
    let journal_dfeccom2 = journal_headers
        .iter()
        .position(|header| header == "dfeccom2")
        .unwrap();
    for row in journal_reader.records() {
        assert_eq!(row.unwrap().get(journal_dfeccom2), Some("2016-02-15"));
    }
    fs::remove_dir_all(directory).unwrap();
}
