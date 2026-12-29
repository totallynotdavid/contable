use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ctmovi02-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn assert_inquiry(directory: PathBuf, args: &[&str], expected_fields: &[(&str, &str)]) {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .current_dir(&directory)
        .arg("ctmovi02")
        .args(args)
        .output()
        .unwrap();
    fs::remove_dir_all(directory).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let mut records = reader.records();
    let voucher = records.next().expect("expected one voucher").unwrap();
    assert!(
        records.next().is_none(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    for &(field, expected) in expected_fields {
        let index = headers
            .iter()
            .position(|header| header == field)
            .unwrap_or_else(|| panic!("missing CSV column {field}"));
        assert_eq!(&voucher[index], expected, "{field}");
    }
}

#[test]
fn sql_inquiry_matches_the_seeded_legacy_voucher() {
    let directory = temp_dir();
    // Concar verification/step11-sql-transaction records this voucher in
    // seed-voucher.sql and shows the populated inquiry in ctmovi02-sqltx.png.
    fs::write(
        directory.join("CTCOMC.csv"),
        concat!(
            "CSUBDIA,CCOMPRO,CFECCOM2,CCODMON,CTOTAL,CGLOSA,CFLAG,CSITUA,CORIG\n",
            "11,990001,15/01/2016,MN,100.00,SEEDED SQL VOUCHER,S,F,CC\n",
        ),
    )
    .unwrap();
    fs::write(
        directory.join("CTTABL.csv"),
        "TCOD,TCLAVE,TDESCRI\n53,SUB11,11  \n",
    )
    .unwrap();
    fs::write(
        directory.join("CPCARX.csv"),
        "CP_CSUBDIA,CP_CCOMPRO,CP_CVANEXO,CP_CCODIGO,CP_CTIPDOC,CP_CNUMDOC\n",
    )
    .unwrap();
    fs::write(
        directory.join("UTFREC.csv"),
        "UV_CSUBDIA,UV_CCOMPRO,UV_CIMATDO,UV_CIMANDO,UV_BARCHIVO_HEX\n",
    )
    .unwrap();

    assert_inquiry(
        directory,
        &[
            "consulta-sql",
            "CTCOMC.csv",
            "CTTABL.csv",
            "CPCARX.csv",
            "UTFREC.csv",
            "2016",
            "00",
            "todos",
            "-",
            "-",
        ],
        &[
            ("CSUBDIA", "11"),
            ("CCOMPRO", "990001"),
            ("CFECCOM2", "15/01/2016"),
            ("CCODMON", "MN"),
            ("CTOTAL", "100.00"),
            ("CGLOSA", "SEEDED SQL VOUCHER"),
            ("CP_CTIPDOC", r"\N"),
            ("CP_CNUMDOC", r"\N"),
            ("CFLAG", "S"),
            ("CSITUA", "F"),
            ("CP_FLGXML", ""),
            ("CP_FLGPDF", ""),
            ("CORIG", "CC"),
        ],
    );
}

#[test]
fn voucher_lookup_matches_the_seeded_legacy_dbf_inquiry() {
    let directory = temp_dir();
    // Concar verification/step7-seeded-voucher/ctmovi02-seeded-month.png
    // shows the ad hoc capture for voucher 990005.
    fs::write(
        directory.join("states.csv"),
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
            "2019-01-15,01,990005,P,,ASIENTO DE PRUEBA SMOKE,S\n",
        ),
    )
    .unwrap();
    fs::write(
        directory.join("journal.csv"),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2019-01-15,01,990005,MN,10401,D,100.00\n",
            "2019-01-15,01,990005,MN,10101,H,100.00\n",
        ),
    )
    .unwrap();

    assert_inquiry(
        directory,
        &["states.csv", "journal.csv", "2019", "01", "01", "990005"],
        &[
            ("subjournal", "01"),
            ("voucher", "990005"),
            ("date", "2019-01-15"),
            ("currency", "MN"),
            ("debit_total", "100.00"),
            ("credit_total", "100.00"),
            ("description", "ASIENTO DE PRUEBA SMOKE"),
            ("conversion", "S"),
            ("status", "P"),
        ],
    );
}
