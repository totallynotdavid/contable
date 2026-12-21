use std::{
    fs,
    path::Path,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

const HEADER_FIELDS: [&str; 15] = [
    "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL", "CTIPO",
    "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
];

const DETAIL_FIELDS: [&str; 18] = [
    "DSUBDIA", "DCOMPRO", "DSECUE", "DFECCOM", "DCUENTA", "DCODANE", "DCENCOS", "DCODMON", "DDH",
    "DIMPORT", "DTIPDOC", "DNUMDOC", "DFECDOC", "DFECVEN", "DAREA", "DFLAG", "DXGLOSA", "DCTAORI",
];

fn fixture_dir() -> std::path::PathBuf {
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let directory =
        std::env::temp_dir().join(format!("contable-ctmovi32-{}-{id}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    directory
}

fn row(fields: &[&str], values: &[(&str, &str)]) -> Vec<String> {
    let mut row = vec![String::new(); fields.len()];
    for (name, value) in values {
        let index = fields.iter().position(|field| field == name).unwrap();
        row[index] = (*value).to_owned();
    }
    row
}

fn write_csv(path: &Path, headers: &[&str], rows: &[Vec<String>]) {
    let mut writer = csv::Writer::from_path(path).unwrap();
    writer.write_record(headers).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    writer.flush().unwrap();
}

fn write_char_dbf(path: &Path, headers: &[&str], rows: &[(bool, Vec<String>)]) {
    const FIELD_WIDTH: usize = 64;
    let header_len = 32 + headers.len() * 32 + 1;
    let record_len = 1 + headers.len() * FIELD_WIDTH;
    let mut dbf = vec![0; header_len + rows.len() * record_len + 1];
    dbf[0] = 0x03;
    dbf[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
    dbf[8..10].copy_from_slice(&(header_len as u16).to_le_bytes());
    dbf[10..12].copy_from_slice(&(record_len as u16).to_le_bytes());
    for (index, name) in headers.iter().enumerate() {
        let descriptor = 32 + index * 32;
        let name_bytes = name.as_bytes();
        assert!(name_bytes.len() <= 11);
        dbf[descriptor..descriptor + name_bytes.len()].copy_from_slice(name_bytes);
        dbf[descriptor + 11] = b'C';
        dbf[descriptor + 16] = FIELD_WIDTH as u8;
    }
    dbf[header_len - 1] = 0x0d;
    for (index, (deleted, row)) in rows.iter().enumerate() {
        assert_eq!(row.len(), headers.len());
        let start = header_len + index * record_len;
        dbf[start] = if *deleted { b'*' } else { b' ' };
        for (field_index, value) in row.iter().enumerate() {
            let value_bytes = value.as_bytes();
            assert!(value_bytes.len() <= FIELD_WIDTH);
            let field_start = start + 1 + field_index * FIELD_WIDTH;
            dbf[field_start..field_start + FIELD_WIDTH].fill(b' ');
            dbf[field_start..field_start + value_bytes.len()].copy_from_slice(value_bytes);
        }
    }
    dbf[header_len + rows.len() * record_len] = 0x1a;
    fs::write(path, dbf).unwrap();
}

#[test]
fn imports_legacy_cc_cd_csv_through_the_ctmovi32_cli_route() {
    let directory = fixture_dir();
    let headers = directory.join("CC.csv");
    let details = directory.join("CD.csv");
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let general_tables = directory.join("general-tables.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");

    write_csv(
        &headers,
        &HEADER_FIELDS,
        &[row(
            &HEADER_FIELDS,
            &[
                ("CSUBDIA", "01"),
                ("CCOMPRO", "010001"),
                ("CFECCOM", "250102"),
                ("CCODMON", "MN"),
                ("CSITUA", "P"),
                ("CGLOSA", "Opening purchase"),
                ("CTOTAL", "100.00"),
                ("CTIPO", "M"),
                ("CFLAG", "N"),
                ("CORIG", "CC"),
                ("CFORM", "01"),
                ("CTIPCOM", "01"),
                ("CEXTOR", "N"),
            ],
        )],
    );
    write_csv(
        &details,
        &DETAIL_FIELDS,
        &[
            row(
                &DETAIL_FIELDS,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "010001"),
                    ("DSECUE", "0001"),
                    ("DFECCOM", "250102"),
                    ("DCUENTA", "101"),
                    ("DCODMON", "MN"),
                    ("DDH", "D"),
                    ("DIMPORT", "100.00"),
                    ("DFLAG", "N"),
                    ("DXGLOSA", "Cash"),
                    ("DCTAORI", "601001"),
                ],
            ),
            row(
                &DETAIL_FIELDS,
                &[
                    ("DSUBDIA", "01"),
                    ("DCOMPRO", "010001"),
                    ("DSECUE", "0002"),
                    ("DFECCOM", "250102"),
                    ("DCUENTA", "201"),
                    ("DCODMON", "MN"),
                    ("DDH", "H"),
                    ("DIMPORT", "100.00"),
                    ("DFLAG", "N"),
                    ("DXGLOSA", "Payable"),
                    ("DCTAORI", "602001"),
                ],
            ),
        ],
    );
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &general_tables,
        "table,code,name\n03,MN,Soles\n03,US,Dólares\n",
    )
    .unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi32", "importar", "2025"])
        .arg(&headers)
        .arg(&details)
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&subjournals)
        .arg("-")
        .arg(&journal_output)
        .arg(&states_output)
        .args(["-", "-", "-", "-"])
        .arg(&general_tables)
        .arg("-")
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut reader = csv::Reader::from_path(&journal_output).unwrap();
    let journal_headers = reader.headers().unwrap().clone();
    let imported = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(imported.len(), 2);
    let account = journal_headers
        .iter()
        .position(|field| field == "account")
        .unwrap();
    let amount = journal_headers
        .iter()
        .position(|field| field == "amount")
        .unwrap();
    let origin = journal_headers
        .iter()
        .position(|field| field == "legacy_dctaori")
        .unwrap();
    assert_eq!(&imported[0][account], "101");
    assert_eq!(&imported[0][amount], "100.00");
    assert_eq!(&imported[0][origin], "601001");
    assert_eq!(&imported[1][account], "201");
    assert_eq!(&imported[1][origin], "602001");
    assert!(
        fs::read_to_string(&states_output)
            .unwrap()
            .contains("2025-01-02,01,010001,P,")
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn imports_active_dbf_rows_and_skips_deleted_rows_through_the_ctmovi32_cli_route() {
    let directory = fixture_dir();
    let headers = directory.join("CC.DBF");
    let details = directory.join("CD.DBF");
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let general_tables = directory.join("general-tables.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");

    write_char_dbf(
        &headers,
        &HEADER_FIELDS,
        &[
            (
                false,
                row(
                    &HEADER_FIELDS,
                    &[
                        ("CSUBDIA", "01"),
                        ("CCOMPRO", "010001"),
                        ("CFECCOM", "250102"),
                        ("CCODMON", "MN"),
                        ("CSITUA", "P"),
                        ("CGLOSA", "Opening purchase"),
                        ("CTOTAL", "100.00"),
                        ("CTIPO", "M"),
                        ("CFLAG", "N"),
                        ("CEXTOR", "N"),
                    ],
                ),
            ),
            (
                true,
                row(
                    &HEADER_FIELDS,
                    &[
                        ("CSUBDIA", "99"),
                        ("CCOMPRO", "999999"),
                        ("CFECCOM", "250102"),
                        ("CCODMON", "MN"),
                        ("CSITUA", "P"),
                        ("CTOTAL", "100.00"),
                        ("CTIPO", "M"),
                        ("CFLAG", "N"),
                        ("CEXTOR", "N"),
                    ],
                ),
            ),
        ],
    );
    write_char_dbf(
        &details,
        &DETAIL_FIELDS,
        &[
            (
                false,
                row(
                    &DETAIL_FIELDS,
                    &[
                        ("DSUBDIA", "01"),
                        ("DCOMPRO", "010001"),
                        ("DSECUE", "0001"),
                        ("DFECCOM", "250102"),
                        ("DCUENTA", "101"),
                        ("DCODMON", "MN"),
                        ("DDH", "D"),
                        ("DIMPORT", "100.00"),
                        ("DFLAG", "N"),
                        ("DXGLOSA", "Cash"),
                        ("DCTAORI", "601001"),
                    ],
                ),
            ),
            (
                false,
                row(
                    &DETAIL_FIELDS,
                    &[
                        ("DSUBDIA", "01"),
                        ("DCOMPRO", "010001"),
                        ("DSECUE", "0002"),
                        ("DFECCOM", "250102"),
                        ("DCUENTA", "201"),
                        ("DCODMON", "MN"),
                        ("DDH", "H"),
                        ("DIMPORT", "100.00"),
                        ("DFLAG", "N"),
                        ("DXGLOSA", "Payable"),
                        ("DCTAORI", "602001"),
                    ],
                ),
            ),
            (
                true,
                row(
                    &DETAIL_FIELDS,
                    &[
                        ("DSUBDIA", "99"),
                        ("DCOMPRO", "999999"),
                        ("DSECUE", "0001"),
                        ("DFECCOM", "250102"),
                        ("DCUENTA", "999"),
                        ("DCODMON", "MN"),
                        ("DDH", "D"),
                        ("DIMPORT", "100.00"),
                        ("DFLAG", "N"),
                    ],
                ),
            ),
        ],
    );
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &general_tables,
        "table,code,name\n03,MN,Soles\n03,US,Dolares\n",
    )
    .unwrap();

    let validation = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi32", "validar-dbf", "2025", "cp1252"])
        .arg(&headers)
        .arg(&details)
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&subjournals)
        .args(["-", "-", "-", "-", "-"])
        .arg(&general_tables)
        .output()
        .unwrap();
    assert!(
        validation.status.success(),
        "{}",
        String::from_utf8_lossy(&validation.stderr)
    );

    let imported = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi32", "importar-dbf", "2025", "cp1252"])
        .arg(&headers)
        .arg(&details)
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&subjournals)
        .arg("-")
        .arg(&journal_output)
        .arg(&states_output)
        .args(["-", "-", "-", "-"])
        .arg(&general_tables)
        .output()
        .unwrap();
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let mut reader = csv::Reader::from_path(&journal_output).unwrap();
    let journal_headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 2);
    let origin = journal_headers
        .iter()
        .position(|field| field == "legacy_dctaori")
        .unwrap();
    assert_eq!(&rows[0][origin], "601001");
    assert_eq!(&rows[1][origin], "602001");

    fs::remove_dir_all(directory).unwrap();
}
