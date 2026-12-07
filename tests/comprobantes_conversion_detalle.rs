use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "contable-detail-conversion-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn amount_for(data: &[u8], account: &str, name: &str) -> String {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers().unwrap().clone();
    let account_column = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let amount_column = headers.iter().position(|header| header == name).unwrap();
    reader
        .records()
        .map(Result::unwrap)
        .find(|row| &row[account_column] == account)
        .unwrap()[amount_column]
        .to_owned()
}

#[test]
fn converts_per_line_rates_and_manual_amounts_before_registration() {
    let dir = temp_dir();
    let rates = dir.join("rates.csv");
    let voucher = dir.join("voucher-detail.csv");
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
            "date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate\n",
            "2025-01-15,01,000004,101,D,100.00,,M,,,\n",
            "2025-01-15,01,000004,201,H,100.00,,M,,,\n",
            "2025-01-15,01,000004,102,D,100.00,,V,,,\n",
            "2025-01-15,01,000004,202,H,100.00,,V,,,\n",
            "2025-01-15,01,000004,103,D,100.00,,F,2025-01-14,sell,\n",
            "2025-01-15,01,000004,203,H,100.00,,F,2025-01-14,sell,\n",
            "2025-01-15,01,000004,104,D,100.00,,C,,,4.0000000\n",
            "2025-01-15,01,000004,204,H,100.00,,C,,,4.0000000\n",
        ),
    )
    .unwrap();

    let converted = cli(&[
        "comprobantes",
        "convertir-detalle",
        rates.to_str().unwrap(),
        voucher.to_str().unwrap(),
    ]);
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert_eq!(amount_for(&converted.stdout, "101", "us_amount"), "27.03");
    assert_eq!(amount_for(&converted.stdout, "102", "us_amount"), "26.32");
    assert_eq!(amount_for(&converted.stdout, "103", "us_amount"), "26.67");
    assert_eq!(amount_for(&converted.stdout, "104", "us_amount"), "25.00");
    let mut converted_reader = csv::Reader::from_reader(converted.stdout.as_slice());
    let converted_headers = converted_reader.headers().unwrap().clone();
    let source_currency = converted_headers
        .iter()
        .position(|header| header == "voucher_source_currency")
        .unwrap();
    assert_eq!(
        &converted_reader.records().next().unwrap().unwrap()[source_currency],
        "MN"
    );
    let converted_path = dir.join("voucher-bimonetary.csv");
    fs::write(&converted_path, &converted.stdout).unwrap();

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
    fs::write(
        &accounts,
        concat!(
            "code,name,type\n",
            "101,Cash M,A\n",
            "201,Payable M,P\n",
            "102,Cash V,A\n",
            "202,Payable V,P\n",
            "103,Cash F,A\n",
            "203,Payable F,P\n",
            "104,Cash C,A\n",
            "204,Payable C,P\n",
            "105,Cash manual,A\n",
            "205,Payable manual,P\n",
        ),
    )
    .unwrap();
    fs::write(&subjournals, "code,name\n01,General\n").unwrap();
    let registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&converted_path)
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
    let journal_rows = fs::read(&journal_out).unwrap();
    assert!(String::from_utf8_lossy(&journal_rows).contains("US,103,D,26.67"));
    assert!(String::from_utf8_lossy(&journal_rows).contains("US,104,D,25.00"));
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

    let manual = dir.join("manual-detail.csv");
    fs::write(
        &manual,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate\n",
            "2025-01-15,01,000006,101,D,10.00,2.00,,,,\n",
            "2025-01-15,01,000006,201,H,10.00,2.00,,,,\n",
        ),
    )
    .unwrap();
    let manual_output = cli(&[
        "comprobantes",
        "convertir-detalle",
        rates.to_str().unwrap(),
        manual.to_str().unwrap(),
    ]);
    assert!(
        manual_output.status.success(),
        "{}",
        String::from_utf8_lossy(&manual_output.stderr)
    );
    let mut manual_reader = csv::Reader::from_reader(manual_output.stdout.as_slice());
    let manual_headers = manual_reader.headers().unwrap().clone();
    let conversion = manual_headers
        .iter()
        .position(|header| header == "voucher_conversion")
        .unwrap();
    let manual_row = manual_reader.records().next().unwrap().unwrap();
    assert_eq!(&manual_row[conversion], "N");
    let manual_source_currency = manual_headers
        .iter()
        .position(|header| header == "voucher_source_currency")
        .unwrap();
    assert_eq!(&manual_row[manual_source_currency], "");

    let conflicting = dir.join("conflicting.csv");
    fs::write(
        &conflicting,
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,conversion_type,rate_date,rate_selection,exchange_rate\n",
            "2025-01-15,01,000005,101,D,100.00,1.00,M,,,\n",
        ),
    )
    .unwrap();
    let invalid = cli(&[
        "comprobantes",
        "convertir-detalle",
        rates.to_str().unwrap(),
        conflicting.to_str().unwrap(),
    ]);
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}
