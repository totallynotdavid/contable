use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn finalize(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournal: &str,
    voucher: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(subjournal)
        .arg(voucher)
        .output()
        .unwrap()
}

#[test]
fn emits_cumulative_balances_only_after_consolidation() {
    let dir = std::env::temp_dir().join(format!(
        "contable-balance-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &accounts,
        "code,name,type\n101,Cash,A\n201,Liability,P\n301,Sales,G\n",
    )
    .unwrap();
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n2024-03-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-02,00,000001,MN,101,D,100.00\n",
            "2024-01-02,00,000001,MN,201,H,100.00\n",
            "2024-01-02,00,000002,US,101,D,10.00\n",
            "2024-01-02,00,000002,US,201,H,10.00\n",
            "2024-02-02,01,000001,MN,101,D,40.00\n",
            "2024-02-02,01,000001,MN,301,H,40.00\n",
            "2024-03-02,01,000002,MN,101,H,25.00\n",
            "2024-03-02,01,000002,MN,301,D,25.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-02,00,000001,P,\n",
            "2024-01-02,00,000002,P,\n",
            "2024-02-02,01,000001,P,\n",
            "2024-03-02,01,000002,P,\n",
        ),
    )
    .unwrap();

    for (subjournal, voucher) in [
        ("00", "000001"),
        ("00", "000002"),
        ("01", "000001"),
        ("01", "000002"),
    ] {
        let finalized = finalize(&periods, &states, &journal, &accounts, subjournal, voucher);
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&states, finalized.stdout).unwrap();
    }

    let balance = |month: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["balance-comprobacion"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg(&rates)
            .arg(month)
            .output()
            .unwrap()
    };
    let unprocessed = balance("2024-02");
    assert!(!unprocessed.status.success());
    assert!(String::from_utf8_lossy(&unprocessed.stderr).contains("has not been consolidated"));

    for month in ["2024-01", "2024-02", "2024-03"] {
        let preview = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["consolidacion", "previo"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg(&rates)
            .arg(month)
            .output()
            .unwrap();
        assert!(
            preview.status.success(),
            "{}",
            String::from_utf8_lossy(&preview.stderr)
        );
        fs::write(&periods, preview.stdout).unwrap();
    }

    let period_input = fs::read(&periods).unwrap();
    let state_input = fs::read(&states).unwrap();
    let journal_input = fs::read(&journal).unwrap();
    let account_input = fs::read(&accounts).unwrap();
    let rate_input = fs::read(&rates).unwrap();
    let report = balance("2024-02");
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    assert_eq!(fs::read(&periods).unwrap(), period_input);
    assert_eq!(fs::read(&states).unwrap(), state_input);
    assert_eq!(fs::read(&journal).unwrap(), journal_input);
    assert_eq!(fs::read(&accounts).unwrap(), account_input);
    assert_eq!(fs::read(&rates).unwrap(), rate_input);
    assert_eq!(
        String::from_utf8(report.stdout).unwrap(),
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,MN,140.00,0.00,140.00,0.00\n",
            "101,Cash,A,US,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,MN,0.00,100.00,0.00,100.00\n",
            "201,Liability,P,US,0.00,10.00,0.00,10.00\n",
            "301,Sales,G,MN,0.00,40.00,0.00,40.00\n",
        )
    );

    let orphan_periods = dir.join("periods-orphan.csv");
    let orphan_states = dir.join("states-orphan.csv");
    let april_rates = dir.join("rates-april.csv");
    let orphan_period_data = format!("{}2024-04,P\n", String::from_utf8(period_input).unwrap());
    let orphan_state_data = format!(
        "{}2024-04-01,01,000003,P,\n",
        String::from_utf8(state_input).unwrap()
    );
    let april_rate_data = format!(
        "{}2024-04-01,US,3.70,3.80\n",
        fs::read_to_string(&rates).unwrap()
    );
    fs::write(&orphan_periods, orphan_period_data).unwrap();
    fs::write(&orphan_states, orphan_state_data).unwrap();
    fs::write(&april_rates, april_rate_data).unwrap();
    let orphan = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["balance-comprobacion"])
        .arg(&orphan_periods)
        .arg(&orphan_states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&april_rates)
        .arg("2024-04")
        .output()
        .unwrap();
    assert!(!orphan.status.success());
    assert!(String::from_utf8_lossy(&orphan.stderr).contains("pending voucher 01/000003"));
    fs::remove_dir_all(dir).unwrap();
}
