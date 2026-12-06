use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    voucher: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
}

fn fixture() -> Fixture {
    let dir = std::env::temp_dir().join(format!(
        "contable-voucher-description-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let paths = Fixture {
        periods: dir.join("periods.csv"),
        states: dir.join("states.csv"),
        journal: dir.join("journal.csv"),
        voucher: dir.join("voucher.csv"),
        accounts: dir.join("accounts.csv"),
        subjournals: dir.join("subjournals.csv"),
        dir,
    };
    fs::write(&paths.periods, "month,status\n").unwrap();
    fs::write(
        &paths.states,
        "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
    )
    .unwrap();
    fs::write(
        &paths.journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &paths.accounts,
        "code,name,type\n101,Cash,A\n201,Payable,P\n",
    )
    .unwrap();
    fs::write(&paths.subjournals, "code,name\n01,General\n").unwrap();
    paths
}

fn register(fixture: &Fixture, journal_out: &str, states_out: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(fixture.dir.join(journal_out))
        .arg(fixture.dir.join(states_out))
        .arg(&fixture.subjournals)
        .output()
        .unwrap()
}

#[test]
fn carries_the_voucher_description_into_situation_reports() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,voucher_description,currency,account,side,amount\n",
            "2025-01-02,01,000001,\"Compra enero, almacén\",MN,101,D,10.00\n",
            "2025-01-02,01,000001,\"Compra enero, almacén\",MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let registered = register(&fixture, "journal-new.csv", "states-new.csv");
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    let states = fixture.dir.join("states-new.csv");
    let mut state_reader = csv::Reader::from_path(&states).unwrap();
    let state_row = state_reader.records().next().unwrap().unwrap();
    let state_headers = state_reader.headers().unwrap().clone();
    let description = state_headers
        .iter()
        .position(|header| header == "description")
        .unwrap();
    assert_eq!(&state_row[description], "Compra enero, almacén");
    let conversion = state_headers
        .iter()
        .position(|header| header == "conversion")
        .unwrap();
    assert_eq!(&state_row[conversion], "N");

    let report = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "situacion"])
        .arg(&states)
        .arg(fixture.dir.join("journal-new.csv"))
        .args(["2025", "01"])
        .output()
        .unwrap();
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let mut report_reader = csv::Reader::from_reader(report.stdout.as_slice());
    let report_headers = report_reader.headers().unwrap().clone();
    let description = report_headers
        .iter()
        .position(|header| header == "description")
        .unwrap();
    let report_row = report_reader.records().next().unwrap().unwrap();
    assert_eq!(&report_row[description], "Compra enero, almacén");
    fs::remove_dir_all(fixture.dir).unwrap();
}

#[test]
fn validates_header_metadata_and_adds_missing_state_fields() {
    let fixture = fixture();
    let description = "x".repeat(41);
    fs::write(
        &fixture.voucher,
        format!(
            "date,subjournal,voucher,voucher_description,currency,account,side,amount\n\
             2025-01-02,01,000001,{description},MN,101,D,10.00\n\
             2025-01-02,01,000001,{description},MN,201,H,10.00\n"
        ),
    )
    .unwrap();
    let too_long = register(&fixture, "journal-long.csv", "states-long.csv");
    assert!(!too_long.status.success());
    assert!(String::from_utf8_lossy(&too_long.stderr).contains("at most 40 characters"));

    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,voucher_description,currency,account,side,amount\n",
            "2025-01-02,01,000001,First,MN,101,D,10.00\n",
            "2025-01-02,01,000001,Second,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let inconsistent = register(&fixture, "journal-different.csv", "states-different.csv");
    assert!(!inconsistent.status.success());
    assert!(String::from_utf8_lossy(&inconsistent.stderr).contains("identical on every row"));

    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-01,01,000000,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,voucher_description,currency,account,side,amount\n",
            "2025-01-02,01,000001,Purchase,MN,101,D,10.00\n",
            "2025-01-02,01,000001,Purchase,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let legacy_state = register(
        &fixture,
        "journal-no-description.csv",
        "states-no-description.csv",
    );
    assert!(
        legacy_state.status.success(),
        "{}",
        String::from_utf8_lossy(&legacy_state.stderr)
    );
    let mut state_reader =
        csv::Reader::from_path(fixture.dir.join("states-no-description.csv")).unwrap();
    let state_headers = state_reader.headers().unwrap().clone();
    let description = state_headers
        .iter()
        .position(|header| header == "description")
        .unwrap();
    let states = state_reader
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(&states[0][description], "");
    assert_eq!(&states[1][description], "Purchase");

    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-01,01,000000,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,voucher_conversion,currency,account,side,amount\n",
            "2025-01-02,01,000001,S,MN,101,D,10.00\n",
            "2025-01-02,01,000001,S,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let legacy_conversion = register(
        &fixture,
        "journal-no-conversion.csv",
        "states-no-conversion.csv",
    );
    assert!(
        legacy_conversion.status.success(),
        "{}",
        String::from_utf8_lossy(&legacy_conversion.stderr)
    );
    let mut state_reader =
        csv::Reader::from_path(fixture.dir.join("states-no-conversion.csv")).unwrap();
    let state_headers = state_reader.headers().unwrap().clone();
    let conversion = state_headers
        .iter()
        .position(|header| header == "conversion")
        .unwrap();
    let states = state_reader
        .records()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(&states[0][conversion], "");
    assert_eq!(&states[1][conversion], "S");
    fs::remove_dir_all(fixture.dir).unwrap();
}
