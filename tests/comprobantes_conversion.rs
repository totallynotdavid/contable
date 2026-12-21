use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-voucher-conversion-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "could not create test directory {}: {error}",
                path.display()
            ),
        }
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn amount(output: &Output, name: &str) -> String {
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let value = headers.iter().position(|header| header == name).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[account] == "101")
        .unwrap()[value]
        .to_owned()
}

fn assert_converted(output: &Output, column: &str, expected: &str) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(amount(output, column), expected);
}

#[test]
fn converts_standard_vouchers_and_registers_the_bimonetary_template() {
    let dir = temp_dir();
    let rates = dir.join("rates.csv");
    let voucher = dir.join("voucher.csv");
    fs::write(
        &rates,
        concat!(
            "date,currency,buy,sell\n",
            "2025-01-15,US,3.7000000,3.8000000\n",
            "2025-01-14,US,3.6000000,3.7500000\n",
        ),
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

    let daily = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "M",
        voucher.to_str().unwrap(),
    ]);
    assert_converted(&daily, "us_amount", "27.03");
    assert_eq!(amount(&daily, "mn_amount"), "100.00");
    let converted = dir.join("voucher-bimonetary.csv");
    fs::write(&converted, &daily.stdout).unwrap();

    let sell = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "V",
        voucher.to_str().unwrap(),
    ]);
    assert!(sell.status.success());
    assert_eq!(amount(&sell, "us_amount"), "26.32");

    let by_date = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "F",
        "2025-01-14",
        "sell",
        voucher.to_str().unwrap(),
    ]);
    assert!(by_date.status.success());
    assert_eq!(amount(&by_date, "us_amount"), "26.67");

    let special = cli(&[
        "comprobantes",
        "convertir",
        "MN",
        "C",
        "4.0000000",
        voucher.to_str().unwrap(),
    ]);
    assert!(special.status.success());
    assert_eq!(amount(&special, "us_amount"), "25.00");

    let voucher_us = dir.join("voucher-us.csv");
    fs::write(
        &voucher_us,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-15,01,000002,101,D,25.00\n",
            "2025-01-15,01,000002,201,H,25.00\n",
        ),
    )
    .unwrap();
    let from_dollars = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "US",
        "M",
        voucher_us.to_str().unwrap(),
    ]);
    assert!(from_dollars.status.success());
    assert_eq!(amount(&from_dollars, "mn_amount"), "92.50");
    let mut from_dollars_reader = csv::Reader::from_reader(from_dollars.stdout.as_slice());
    let from_dollars_headers = from_dollars_reader.headers().unwrap().clone();
    let source_currency = from_dollars_headers
        .iter()
        .position(|header| header == "voucher_source_currency")
        .unwrap();
    assert_eq!(
        &from_dollars_reader.records().next().unwrap().unwrap()[source_currency],
        "US"
    );

    let rounding_voucher = dir.join("rounding.csv");
    fs::write(
        &rounding_voucher,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-15,01,000003,101,D,0.02\n",
            "2025-01-15,01,000003,201,H,0.02\n",
        ),
    )
    .unwrap();
    let rounded = cli(&[
        "comprobantes",
        "convertir",
        "US",
        "C",
        "3.75",
        rounding_voucher.to_str().unwrap(),
    ]);
    assert!(rounded.status.success());
    assert_eq!(amount(&rounded, "mn_amount"), "0.08");

    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let journal_out = dir.join("journal-new.csv");
    let states_out = dir.join("states-new.csv");
    let subjournals = dir.join("subjournals.csv");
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
        .args(["comprobantes", "registrar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&converted)
        .arg(&accounts)
        .arg(&journal_out)
        .arg(&states_out)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        registered.status.success(),
        "{}",
        String::from_utf8_lossy(&registered.stderr)
    );
    assert_eq!(
        fs::read_to_string(&journal_out).unwrap(),
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2025-01-15,01,000001,MN,101,D,100.00\n",
            "2025-01-15,01,000001,US,101,D,27.03\n",
            "2025-01-15,01,000001,MN,201,H,100.00\n",
            "2025-01-15,01,000001,US,201,H,27.03\n",
        )
    );
    let mut state_reader = csv::Reader::from_path(&states_out).unwrap();
    let state_headers = state_reader.headers().unwrap().clone();
    let conversion = state_headers
        .iter()
        .position(|header| header == "conversion")
        .unwrap();
    let source_currency = state_headers
        .iter()
        .position(|header| header == "source_currency")
        .unwrap();
    let state = state_reader.records().next().unwrap().unwrap();
    assert_eq!(&state[conversion], "S");
    assert_eq!(&state[source_currency], "MN");
    for (header, expected) in [
        ("conversion_type", "M"),
        ("exchange_rate", "3.7000000"),
        ("exchange_date", "2025-01-15"),
        ("rate_selection", "buy"),
    ] {
        let column = state_headers
            .iter()
            .position(|name| name == header)
            .unwrap();
        assert_eq!(&state[column], expected);
    }

    let manual_source = dir.join("manual-source.csv");
    fs::write(
        &manual_source,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,voucher_source_currency\n",
            "2025-01-15,01,000005,101,D,0.00,25.00,US\n",
            "2025-01-15,01,000005,201,H,0.00,25.00,US\n",
        ),
    )
    .unwrap();
    let manual_journal_out = dir.join("journal-manual.csv");
    let manual_states_out = dir.join("states-manual.csv");
    let manually_registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar"])
        .arg(&periods)
        .arg(&states_out)
        .arg(&journal_out)
        .arg(&manual_source)
        .arg(&accounts)
        .arg(&manual_journal_out)
        .arg(&manual_states_out)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        manually_registered.status.success(),
        "{}",
        String::from_utf8_lossy(&manually_registered.stderr)
    );
    let mut manual_state_reader = csv::Reader::from_path(&manual_states_out).unwrap();
    let manual_state_headers = manual_state_reader.headers().unwrap().clone();
    let manual_source_currency = manual_state_headers
        .iter()
        .position(|header| header == "source_currency")
        .unwrap();
    let manual_state = manual_state_reader.records().last().unwrap().unwrap();
    assert_eq!(&manual_state[manual_source_currency], "US");

    let missing_rate_voucher = dir.join("missing-rate.csv");
    fs::write(
        &missing_rate_voucher,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-16,01,000004,101,D,100.00\n",
        ),
    )
    .unwrap();
    let missing_rate = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "M",
        missing_rate_voucher.to_str().unwrap(),
    ]);
    assert!(!missing_rate.status.success());
    assert!(missing_rate.stdout.is_empty());
    let invalid_currency = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "PEN",
        "M",
        voucher.to_str().unwrap(),
    ]);
    assert!(!invalid_currency.status.success());
    assert!(invalid_currency.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rounds_conversion_midpoints_to_even_in_both_currency_directions() {
    let dir = temp_dir();
    let rates = dir.join("rates.csv");
    fs::write(
        &rates,
        concat!(
            "date,currency,buy,sell\n",
            "2025-01-15,US,2.000000,2.000000\n",
            "2025-01-16,US,2.500000,2.500000\n",
        ),
    )
    .unwrap();

    let voucher_mn = dir.join("voucher-mn.csv");
    fs::write(
        &voucher_mn,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-15,01,000001,101,D,0.05\n",
            "2025-01-15,01,000001,201,H,0.05\n",
        ),
    )
    .unwrap();
    let mn_to_us = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "MN",
        "M",
        voucher_mn.to_str().unwrap(),
    ]);
    assert_converted(&mn_to_us, "us_amount", "0.02");

    let voucher_us = dir.join("voucher-us.csv");
    fs::write(
        &voucher_us,
        concat!(
            "date,subjournal,voucher,account,side,amount\n",
            "2025-01-16,01,000002,101,D,0.01\n",
            "2025-01-16,01,000002,201,H,0.01\n",
        ),
    )
    .unwrap();
    let us_to_mn = cli(&[
        "comprobantes",
        "convertir",
        rates.to_str().unwrap(),
        "US",
        "M",
        voucher_us.to_str().unwrap(),
    ]);
    assert_converted(&us_to_mn, "mn_amount", "0.02");
    fs::remove_dir_all(dir).unwrap();
}
