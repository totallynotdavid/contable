use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ctmovi01-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn ctmovi01_converts_and_registers_a_standard_voucher_through_its_legacy_route() {
    let directory = temp_dir();
    let rates = directory.join("rates.csv");
    let voucher = directory.join("voucher.csv");
    fs::write(
        &rates,
        "date,currency,buy,sell\n2025-01-15,US,3.7000000,3.8000000\n",
    )
    .unwrap();
    fs::write(
        &voucher,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-15,01,000001,101,D,100.00\n",
            "2025-01-15,01,000001,201,H,100.00\n",
        ),
    )
    .unwrap();
    let original_rates = fs::read(&rates).unwrap();
    let original_voucher = fs::read(&voucher).unwrap();

    let converted = cli(&[
        "ctmovi01",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "M",
        voucher.to_str().unwrap(),
    ]);
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert!(String::from_utf8_lossy(&converted.stdout).contains("100.00,27.03"));
    let converted_voucher = directory.join("converted-voucher.csv");
    fs::write(&converted_voucher, &converted.stdout).unwrap();

    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let subjournals = directory.join("subjournals.csv");
    let journal_output = directory.join("journal-new.csv");
    let states_output = directory.join("states-new.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash,conversion\n",
    )
    .unwrap();
    fs::write(
        &journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&accounts, "code,name,type\n101,Cash,A\n201,Payable,P\n").unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();

    let registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi01", "registrar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&converted_voucher)
        .arg(&accounts)
        .arg(&journal_output)
        .arg(&states_output)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(
        fs::read_to_string(&journal_output).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-15,01,000001,MN,101,D,100.00\n",
            "2025-01-15,01,000001,US,101,D,27.03\n",
            "2025-01-15,01,000001,MN,201,H,100.00\n",
            "2025-01-15,01,000001,US,201,H,27.03\n",
        )
    );
    assert_eq!(fs::read(&rates).unwrap(), original_rates);
    assert_eq!(fs::read(&voucher).unwrap(), original_voucher);

    fs::remove_dir_all(directory).unwrap();
}
