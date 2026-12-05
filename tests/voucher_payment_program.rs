use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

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
    let directory = std::env::temp_dir().join(format!(
        "contable-voucher-payment-program-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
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

fn add(fixture: &Fixture, payment_method: &str, program: &str) -> Output {
    fs::write(
        &fixture.voucher,
        format!(
            "date,subjournal,voucher,currency,account,side,amount,payment_method\n\
             2025-01-02,01,000001,MN,101,D,10.00,{payment_method}\n\
             2025-01-02,01,000001,MN,201,H,10.00,\n"
        ),
    )
    .unwrap();
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "agregar"])
        .arg(&fixture.periods)
        .arg(&fixture.journal)
        .arg(&fixture.voucher)
        .arg(&fixture.accounts)
        .arg(&fixture.subjournals)
        .args(["-", "-", "-", "--payment-program"])
        .arg(&fixture.settings)
        .arg(&fixture.methods)
        .args(["PGP01", "SP", program])
        .output()
        .unwrap()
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
