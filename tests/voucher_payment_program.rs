use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    periods: PathBuf,
    journal: PathBuf,
    voucher: PathBuf,
    accounts: PathBuf,
    subjournals: PathBuf,
    settings: PathBuf,
    methods: PathBuf,
}

fn fixture() -> Fixture {
    let directory = loop {
        let counter = NEXT_FIXTURE_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "contable-voucher-payment-program-{}-{counter}",
            std::process::id()
        ));
        match fs::create_dir(&directory) {
            Ok(()) => break directory,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create test directory {}: {error}", directory.display()),
        }
    };
    let paths = Fixture {
        periods: directory.join("periods.csv"),
        journal: directory.join("journal.csv"),
        voucher: directory.join("voucher.csv"),
        accounts: directory.join("accounts.csv"),
        subjournals: directory.join("subjournals.csv"),
        settings: directory.join("payment-programs.csv"),
        methods: directory.join("payment-methods.csv"),
    };
    fs::write(&paths.periods, "month,status\n").unwrap();
    fs::write(
        &paths.journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,payment_method\n",
            "2025-01-01,01,000000,MN,101,D,5.00,CASH\n",
            "2025-01-01,01,000000,MN,201,H,5.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths.accounts,
        "code,name,type,requires_payment_method\n101,Bank,A,S\n201,Payable,P,N\n",
    )
    .unwrap();
    fs::write(&paths.subjournals, "code,name\n01,General\n").unwrap();
    fs::write(
        &paths.settings,
        concat!(
            "source_table,program,payment_method,module,created_by,created_date\n",
            "PGP01,CTMOVI09,TRANSFER,SP,ADMIN,2025-01-03\n",
        ),
    )
    .unwrap();
    fs::write(
        &paths.methods,
        "code,name\nCASH,Cash\nTRANSFER,Transfer\nCHECK,Check\n",
    )
    .unwrap();
    paths
}

fn voucher(payment_method: &str, number: &str, date: &str) -> String {
    format!(
        "date,subjournal,voucher,currency,account,side,amount,payment_method\n\
         {date},01,{number},MN,101,D,10.00,{payment_method}\n\
         {date},01,{number},MN,201,H,10.00,\n"
    )
}

fn append_payment_program(command: &mut Command, fixture: &Fixture, program: &str) {
    command
        .args(["-", "-", "-", "--payment-program"])
        .arg(&fixture.settings)
        .arg(&fixture.methods)
        .args(["PGP01", "SP", program]);
}

fn add(fixture: &Fixture, payment_method: &str, program: &str) -> Output {
    fs::write(
        &fixture.voucher,
        voucher(payment_method, "000001", "2025-01-02"),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["comprobantes", "agregar"])
        .arg(&fixture.periods)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&fixture.subjournals);
    append_payment_program(&mut command, fixture, program);
    command.output().unwrap()
}

#[test]
fn voucher_add_applies_program_payment_methods_only_to_the_input_voucher() {
    let fixture = fixture();

    let allowed = add(&fixture, "TRANSFER", "CTMOVI09");
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    let output = String::from_utf8(allowed.stdout).unwrap();
    assert!(output.contains("000000,MN,101,D,5.00,CASH"));
    assert!(output.contains("000001,MN,101,D,10.00,TRANSFER"));

    let rejected = add(&fixture, "CHECK", "CTMOVI09");
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("payment method CHECK is not enabled for PGP01/SP/CTMOVI09")
    );
}

#[test]
fn empty_program_selection_falls_back_to_table_51_and_unknown_codes_fail() {
    let fixture = fixture();

    let fallback = add(&fixture, "CHECK", "CTCHEQ01");
    assert!(
        fallback.status.success(),
        "{}",
        String::from_utf8_lossy(&fallback.stderr)
    );

    let unknown = add(&fixture, "CASHX", "CTCHEQ01");
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("unknown Table 51 payment method CASHX")
    );
}

#[test]
fn registration_and_modification_apply_the_supplied_program_context() {
    let fixture = fixture();
    let states = fixture.periods.with_file_name("states.csv");
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2025-01-01,01,000000,P,\n",
    )
    .unwrap();
    let journal_out = fixture.periods.with_file_name("journal-new.csv");
    let states_out = fixture.periods.with_file_name("states-new.csv");
    fs::write(&fixture.voucher, voucher("CHECK", "000001", "2025-01-02")).unwrap();
    let mut register = Command::new(env!("CARGO_BIN_EXE_contable"));
    register
        .args(["comprobantes", "registrar"])
        .arg(&fixture.periods)
        .arg(&states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&journal_out)
        .arg(&states_out)
        .arg(&fixture.subjournals);
    append_payment_program(&mut register, &fixture, "CTMOVI09");
    let rejected = register.output().unwrap();
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("payment method CHECK is not enabled for PGP01/SP/CTMOVI09")
    );
    assert!(!journal_out.exists());
    assert!(!states_out.exists());

    fs::write(&fixture.voucher, voucher("CHECK", "000000", "2025-01-01")).unwrap();
    let mut modify = Command::new(env!("CARGO_BIN_EXE_contable"));
    modify
        .args(["comprobantes", "modificar"])
        .arg(&fixture.periods)
        .arg(&states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&fixture.subjournals);
    append_payment_program(&mut modify, &fixture, "CTMOVI09");
    let rejected = modify.output().unwrap();
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("payment method CHECK is not enabled for PGP01/SP/CTMOVI09")
    );
}

#[test]
fn automatic_numbering_entry_paths_apply_the_supplied_program_context() {
    let fixture = fixture();
    fs::write(
        &fixture.voucher,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,payment_method\n",
            "2025-01-02,01,AUTO,101,D,10.00,,CHECK\n",
            "2025-01-02,01,AUTO,201,H,10.00,,\n",
        ),
    )
    .unwrap();
    let numbering = fixture.periods.with_file_name("numbering.csv");
    fs::write(
        &numbering,
        "month,subjournal,last_number\n2025-01,01,0000\n",
    )
    .unwrap();
    let journal_out = fixture.periods.with_file_name("journal-new.csv");
    let numbering_out = fixture.periods.with_file_name("numbering-new.csv");
    let mut add = Command::new(env!("CARGO_BIN_EXE_contable"));
    add.args(["comprobantes", "agregar-auto"])
        .arg(&fixture.periods)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&numbering)
        .arg(&journal_out)
        .arg(&numbering_out)
        .arg(&fixture.subjournals);
    append_payment_program(&mut add, &fixture, "CTMOVI09");
    let rejected = add.output().unwrap();
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("payment method CHECK is not enabled for PGP01/SP/CTMOVI09")
    );
    assert!(!journal_out.exists());
    assert!(!numbering_out.exists());

    let states = fixture.periods.with_file_name("states.csv");
    fs::write(&states, "date,subjournal,voucher,status,finalized_hash\n").unwrap();
    let journal_registration_out = fixture.periods.with_file_name("register-journal-new.csv");
    let states_out = fixture.periods.with_file_name("states-new.csv");
    let numbering_registration_out = fixture.periods.with_file_name("register-numbering-new.csv");
    let mut register = Command::new(env!("CARGO_BIN_EXE_contable"));
    register
        .args(["comprobantes", "registrar-auto"])
        .arg(&fixture.periods)
        .arg(&states)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&numbering)
        .arg(&journal_registration_out)
        .arg(&states_out)
        .arg(&numbering_registration_out)
        .arg(&fixture.subjournals);
    append_payment_program(&mut register, &fixture, "CTMOVI09");
    let rejected = register.output().unwrap();
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr)
            .contains("payment method CHECK is not enabled for PGP01/SP/CTMOVI09")
    );
    assert!(!journal_registration_out.exists());
    assert!(!states_out.exists());
    assert!(!numbering_registration_out.exists());
}
