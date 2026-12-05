use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
}

fn fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-copy-{}-{}",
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
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,reference,memo\n",
            "2024-12-31,01,000123,MN,101,D,10.00,INV-1,Invoice one\n",
            "2024-12-31,01,000123,MN,201,H,10.00,INV-2,Invoice two\n",
            "2024-12-31,01,000123,US,101,D,25.00,INV-1,Invoice one\n",
            "2024-12-31,01,000123,US,201,H,25.00,INV-2,Invoice two\n",
            "2023-12-31,01,000124,MN,101,D,50.00,OLD-1,Older voucher\n",
            "2023-12-31,01,000124,MN,201,H,50.00,OLD-2,Older voucher\n",
        ),
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    Fixture {
        directory,
        periods,
        states,
        journal,
        accounts,
        subjournals,
    }
}

fn copy(fixture: &Fixture, source_date: &str, new_date: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "copiar"])
        .arg(&fixture.journal)
        .args(["01", "000123", source_date, new_date])
        .output()
        .unwrap()
}

fn register_automatic(fixture: &Fixture, voucher: &Path) -> Output {
    let numbering = fixture.directory.join("numbering.csv");
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2025-01,01,0000\n",
    )
    .unwrap();
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(voucher)
        .arg(&fixture.accounts)
        .arg(numbering)
        .arg(fixture.directory.join("journal-new.csv"))
        .arg(fixture.directory.join("states-new.csv"))
        .arg(fixture.directory.join("numbering-new.csv"))
        .arg(&fixture.subjournals)
        .output()
        .unwrap()
}

#[test]
fn copies_all_currency_details_and_registers_with_a_new_automatic_number() {
    let fixture = fixture();
    let copied = copy(&fixture, "2024-12-31", "2025-01-02");
    assert!(
        copied.status.success(),
        "{}",
        String::from_utf8_lossy(&copied.stderr)
    );
    assert_eq!(
        String::from_utf8(copied.stdout.clone()).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,reference,memo\n",
            "2025-01-02,01,AUTO,101,D,10.00,,INV-1,Invoice one\n",
            "2025-01-02,01,AUTO,201,H,10.00,,INV-2,Invoice two\n",
            "2025-01-02,01,AUTO,101,D,,25.00,INV-1,Invoice one\n",
            "2025-01-02,01,AUTO,201,H,,25.00,INV-2,Invoice two\n",
        )
    );

    let template = fixture.directory.join("voucher-template.csv");
    fs::write(&template, copied.stdout).unwrap();
    let registered = register_automatic(&fixture, &template);
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(
        String::from_utf8(registered.stdout).unwrap(),
        "subjournal,voucher\n01,010001\n"
    );
    let journal = fs::read_to_string(fixture.directory.join("journal-new.csv")).unwrap();
    assert!(journal.contains("2025-01-02,01,010001,MN,101,D,10.00,INV-1"));
    assert!(journal.contains("2025-01-02,01,010001,US,201,H,25.00,INV-2"));
    let states = fs::read_to_string(fixture.directory.join("states-new.csv")).unwrap();
    assert!(states.contains("2025-01-02,01,010001,P,,"));

    let missing = copy(&fixture, "2022-12-31", "2025-01-02");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("voucher not found"));
    fs::remove_dir_all(fixture.directory).unwrap();
}

#[test]
fn rejects_an_unbalanced_source_voucher() {
    let fixture = fixture();
    let journal = fs::read_to_string(&fixture.journal)
        .unwrap()
        .replace("MN,201,H,10.00", "MN,201,H,9.00");
    fs::write(&fixture.journal, journal).unwrap();
    let result = copy(&fixture, "2024-12-31", "2025-01-02");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("source voucher is unbalanced"));
    fs::remove_dir_all(fixture.directory).unwrap();
}
