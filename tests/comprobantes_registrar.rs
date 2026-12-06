use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    voucher: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-register-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let voucher = directory.join("voucher.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
    )
    .unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,10.00\n",
            "2025-01-02,01,000001,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(
        &subjournals,
        concat!(
            "code,name\n",
            "00,Opening entry\n",
            "01,General\n",
            "11,Purchases\n",
            "55,Exchange adjustment\n",
            "56,Exchange difference\n",
            "92,Other opening entry\n",
            "99,Closing entry\n",
            "A1,Alphanumeric\n",
        ),
    )
    .unwrap();
    Fixture {
        directory,
        periods,
        states,
        journal,
        voucher,
        accounts,
        subjournals,
    }
}

fn register(fixture: &Fixture, journal_out: &Path, states_out: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(journal_out)
        .arg(states_out)
        .arg(&fixture.subjournals)
        .output()
        .unwrap()
}

#[test]
fn registers_an_automatically_numbered_voucher_and_advances_numbering() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
            "2025-01-02,01,AUTO,101,D,10.00,3.00\n",
            "2025-01-02,01,AUTO,201,H,10.00,3.00\n",
        ),
    )
    .unwrap();
    let numbering = fixture.directory.join("numbering.csv");
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");
    let numbering_out = fixture.directory.join("numbering-new.csv");
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2025-01,01,0000\n",
    )
    .unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&numbering)
        .arg(&journal_out)
        .arg(&states_out)
        .arg(&numbering_out)
        .arg(&fixture.subjournals)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "subjournal,voucher\n01,010001\n"
    );
    assert_eq!(
        fs::read_to_string(&journal_out).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,010001,MN,101,D,10.00\n",
            "2025-01-02,01,010001,US,101,D,3.00\n",
            "2025-01-02,01,010001,MN,201,H,10.00\n",
            "2025-01-02,01,010001,US,201,H,3.00\n",
        )
    );
    assert!(
        fs::read_to_string(&states_out)
            .unwrap()
            .contains("2025-01-02,01,010001,P,,")
    );
    assert_eq!(
        fs::read_to_string(&numbering_out).unwrap(),
        "month,subjournal,last_number\n2025-01,01,0001\n"
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_voucher_subjournals_missing_from_table_02() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,02,000001,MN,101,D,10.00\n",
            "2025-01-02,02,000001,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");
    let result = register(&fixture, &journal_out, &states_out);
    assert!(!result.status.success());
    assert_eq!(
        String::from_utf8(result.stderr).unwrap().trim(),
        "contable: row 2: unknown subjournal 02"
    );
    assert!(!journal_out.exists());
    assert!(!states_out.exists());
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn registers_alphanumeric_subjournal_with_automatic_numbering() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
            "2025-01-02,A1,AUTO,101,D,10.00,\n",
            "2025-01-02,A1,AUTO,201,H,10.00,\n",
        ),
    )
    .unwrap();
    let numbering = fixture.directory.join("numbering.csv");
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");
    let numbering_out = fixture.directory.join("numbering-new.csv");
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2025-01,A1,0000\n",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&numbering)
        .arg(&journal_out)
        .arg(&states_out)
        .arg(&numbering_out)
        .arg(&fixture.subjournals)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "subjournal,voucher\nA1,010001\n"
    );
    assert!(
        fs::read_to_string(&journal_out)
            .unwrap()
            .contains("2025-01-02,A1,010001,MN")
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn accepts_manual_listed_system_subjournal_omitted_from_legacy_export() {
    let fixture = fixture();
    fs::write(&fixture.subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-02-02,92,020001,MN,101,D,10.00\n",
            "2025-02-02,92,020001,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");
    let result = register(&fixture, &journal_out, &states_out);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read_to_string(&journal_out)
            .unwrap()
            .contains(",92,020001,")
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn registers_a_pending_voucher_that_can_be_finalized() {
    let fixture = fixture();
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");
    let original_journal = fs::read(&fixture.journal).unwrap();
    let original_states = fs::read(&fixture.states).unwrap();

    let result = register(&fixture, &journal_out, &states_out);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "subjournal,voucher\n01,000001\n"
    );
    assert_eq!(
        fs::read_to_string(&states_out).unwrap(),
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
            "2025-01-02,01,000001,P,,,N\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&journal_out).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,10.00\n",
            "2025-01-02,01,000001,MN,201,H,10.00\n",
        )
    );
    assert_eq!(fs::read(&fixture.journal).unwrap(), original_journal);
    assert_eq!(fs::read(&fixture.states).unwrap(), original_states);

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&fixture.periods)
        .arg(&states_out)
        .arg(&journal_out)
        .arg(&fixture.accounts)
        .args(["01", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let mut finalized_states = csv::Reader::from_reader(finalized.stdout.as_slice());
    let headers = finalized_states.headers().unwrap().clone();
    let status = headers.iter().position(|name| name == "status").unwrap();
    let finalized_row = finalized_states.records().next().unwrap().unwrap();
    assert_eq!(&finalized_row[status], "F");
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn registers_manual_bimonetary_lines_and_finalizes_both_currency_totals() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
            "2025-01-02,01,000001,101,D,100.00,25.00\n",
            "2025-01-02,01,000001,201,H,100.00,\n",
            "2025-01-02,01,000001,101,D,,25.00\n",
            "2025-01-02,01,000001,201,H,,25.00\n",
            "2025-01-02,01,000001,201,H,,25.00\n",
        ),
    )
    .unwrap();
    let journal_out = fixture.directory.join("journal-bimonetary.csv");
    let states_out = fixture.directory.join("states-bimonetary.csv");

    let registered = register(&fixture, &journal_out, &states_out);
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(
        fs::read_to_string(&journal_out).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,100.00\n",
            "2025-01-02,01,000001,US,101,D,25.00\n",
            "2025-01-02,01,000001,MN,201,H,100.00\n",
            "2025-01-02,01,000001,US,101,D,25.00\n",
            "2025-01-02,01,000001,US,201,H,25.00\n",
            "2025-01-02,01,000001,US,201,H,25.00\n",
        )
    );

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&fixture.periods)
        .arg(&states_out)
        .arg(&journal_out)
        .arg(&fixture.accounts)
        .args(["01", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    let check = Command::new(env!("CARGO_BIN_EXE_contable"))
        .arg("journal-check")
        .arg(&journal_out)
        .arg(&fixture.accounts)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert_eq!(
        String::from_utf8(check.stdout).unwrap(),
        concat!(
            "subdiario,comprobante,moneda,debe,haber,diferencia\n",
            "01,000001,MN,100.00,100.00,0.00\n",
            "01,000001,US,50.00,50.00,0.00\n",
        )
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_manual_bimonetary_rows_without_an_amount() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount\n",
            "2025-01-02,01,000001,101,D,,\n",
        ),
    )
    .unwrap();
    let journal_out = fixture.directory.join("journal-invalid.csv");
    let states_out = fixture.directory.join("states-invalid.csv");

    let rejected = register(&fixture, &journal_out, &states_out);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("at least one currency amount"));
    assert!(!journal_out.exists());
    assert!(!states_out.exists());
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_duplicate_status_and_output_collision_without_partial_files() {
    let fixture = fixture();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
            "2025-01-02,01,000001,P,,,\n",
        ),
    )
    .unwrap();
    let journal_out = fixture.directory.join("journal-new.csv");
    let states_out = fixture.directory.join("states-new.csv");

    let duplicate = register(&fixture, &journal_out, &states_out);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("voucher status already exists"));
    assert!(!journal_out.exists());
    assert!(!states_out.exists());

    fs::write(
        &fixture.states,
        "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
    )
    .unwrap();
    fs::write(&states_out, "keep existing file\n").unwrap();
    let collision = register(&fixture, &journal_out, &states_out);
    assert!(!collision.status.success());
    assert!(String::from_utf8_lossy(&collision.stderr).contains("output file already exists"));
    assert!(!journal_out.exists());
    assert_eq!(
        fs::read_to_string(states_out).unwrap(),
        "keep existing file\n"
    );
    fs::remove_dir_all(fixture.directory).unwrap();
}
