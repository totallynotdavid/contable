use std::{
    fs,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    directory: std::path::PathBuf,
    periods: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    voucher: std::path::PathBuf,
    accounts: std::path::PathBuf,
    subjournals: std::path::PathBuf,
}

fn payment_fixture() -> Fixture {
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-payment-method-{}-{}",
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
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount,payment_method\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,payment_method\n",
            "2025-01-02,01,000001,MN,101,D,10.00,TRANSFER\n",
            "2025-01-02,01,000001,MN,201,H,10.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        "code,name,type,requires_payment_method\n101,Bank,A,S\n201,Payable,P,N\n",
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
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

fn journal_check(journal: &std::path::Path, accounts: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["journal-check"])
        .arg(journal)
        .arg(accounts)
        .output()
        .unwrap()
}

#[test]
fn requires_and_persists_payment_method_for_configured_accounts() {
    let fixture = payment_fixture();
    let valid = journal_check(&fixture.voucher, &fixture.accounts);
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );

    let missing = fixture.directory.join("missing-payment.csv");
    fs::write(
        &missing,
        fs::read_to_string(&fixture.voucher)
            .unwrap()
            .replace("10.00,TRANSFER", "10.00,"),
    )
    .unwrap();
    let rejected = journal_check(&missing, &fixture.accounts);
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("account 101 requires payment_method")
    );

    let missing_column = fixture.directory.join("missing-payment-column.csv");
    fs::write(
        &missing_column,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-02,01,000001,MN,101,D,10.00\n",
            "2025-01-02,01,000001,MN,201,H,10.00\n",
        ),
    )
    .unwrap();
    let rejected = journal_check(&missing_column, &fixture.accounts);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("missing payment_method column"));

    let not_configured = fixture.directory.join("not-configured-payment.csv");
    fs::write(
        &not_configured,
        fs::read_to_string(&fixture.voucher)
            .unwrap()
            .replace("10.00,\n", "10.00,CASH\n"),
    )
    .unwrap();
    let rejected = journal_check(&not_configured, &fixture.accounts);
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("account 201 is not configured for payment_method")
    );

    let too_long = fixture.directory.join("long-payment.csv");
    fs::write(
        &too_long,
        fs::read_to_string(&fixture.voucher)
            .unwrap()
            .replace("TRANSFER", "123456789"),
    )
    .unwrap();
    let rejected = journal_check(&too_long, &fixture.accounts);
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("invalid payment_method code"));

    let journal_output = fixture.directory.join("journal-new.csv");
    let states_output = fixture.directory.join("states-new.csv");
    let registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar"])
        .arg(&fixture.periods)
        .arg(&fixture.states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&journal_output)
        .arg(&states_output)
        .arg(&fixture.subjournals)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert!(
        fs::read_to_string(&journal_output)
            .unwrap()
            .contains("2025-01-02,01,000001,MN,101,D,10.00,TRANSFER")
    );

    fs::remove_dir_all(fixture.directory).unwrap();
}
