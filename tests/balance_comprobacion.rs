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

fn balance_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    filters: Option<(&str, &str, &str)>,
    centers: Option<&Path>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["balance-comprobacion"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month);
    if let Some((start, end, currency)) = filters {
        command.args([start, end, currency]);
    }
    if let Some(centers) = centers {
        command.arg(centers);
    }
    command.output().unwrap()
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
    let centers = dir.join("centers.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(&centers, "code,name\n").unwrap();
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
        balance_report(
            &periods, &states, &journal, &accounts, &rates, month, None, None,
        )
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
    let report_csv = String::from_utf8(report.stdout).unwrap();
    assert_eq!(
        report_csv,
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,MN,140.00,0.00,140.00,0.00\n",
            "101,Cash,A,US,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,MN,0.00,100.00,0.00,100.00\n",
            "201,Liability,P,US,0.00,10.00,0.00,10.00\n",
            "301,Sales,G,MN,0.00,40.00,0.00,40.00\n",
        )
    );
    assert_eq!(
        String::from_utf8(
            balance_report(
                &periods,
                &states,
                &journal,
                &accounts,
                &rates,
                "2024-02",
                Some(("-", "-", "-")),
                None,
            )
            .stdout
        )
        .unwrap(),
        report_csv
    );
    let unfiltered_with_centers = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        None,
        Some(&centers),
    );
    assert!(unfiltered_with_centers.status.success());
    assert_eq!(
        String::from_utf8(unfiltered_with_centers.stdout).unwrap(),
        report_csv
    );
    let filtered = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("101", "101", "US")),
        None,
    );
    assert!(filtered.status.success());
    let filtered_csv = concat!(
        "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
        "101,Cash,A,US,10.00,0.00,10.00,0.00\n",
    );
    assert_eq!(String::from_utf8(filtered.stdout).unwrap(), filtered_csv);
    let filtered_with_centers = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("101", "101", "US")),
        Some(&centers),
    );
    assert!(filtered_with_centers.status.success());
    assert_eq!(
        String::from_utf8(filtered_with_centers.stdout).unwrap(),
        filtered_csv
    );
    let open_upper_bound = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("201", "-", "MN")),
        None,
    );
    assert!(open_upper_bound.status.success());
    assert_eq!(
        String::from_utf8(open_upper_bound.stdout).unwrap(),
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "201,Liability,P,MN,0.00,100.00,0.00,100.00\n",
            "301,Sales,G,MN,0.00,40.00,0.00,40.00\n",
        )
    );
    let no_matches = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("999", "999", "MN")),
        None,
    );
    assert!(no_matches.status.success());
    assert_eq!(
        String::from_utf8(no_matches.stdout).unwrap(),
        "account,name,type,currency,debit,credit,debit_balance,credit_balance\n"
    );
    let invalid_range = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("201", "101", "MN")),
        None,
    );
    assert!(!invalid_range.status.success());
    assert!(String::from_utf8_lossy(&invalid_range.stderr).contains("must not be after"));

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
    let orphan = balance_report(
        &orphan_periods,
        &orphan_states,
        &journal,
        &accounts,
        &april_rates,
        "2024-04",
        Some(("999", "999", "MN")),
        None,
    );
    assert!(!orphan.status.success());
    assert!(String::from_utf8_lossy(&orphan.stderr).contains("pending voucher 01/000003"));
    fs::remove_dir_all(dir).unwrap();
}
