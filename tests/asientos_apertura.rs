use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn run_opening(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    date: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-apertura", "validar"])
        .arg(prior_periods)
        .arg(prior_states)
        .arg(prior_journal)
        .arg(prior_accounts)
        .arg(prior_rates)
        .arg(current_periods)
        .arg(current_accounts)
        .arg(date)
        .output()
        .unwrap()
}

#[test]
fn validates_opening_prerequisites_and_returns_the_reserved_subjournal() {
    let dir = std::env::temp_dir().join(format!(
        "contable-apertura-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let prior_periods = dir.join("prior-periods.csv");
    let prior_states = dir.join("prior-states.csv");
    let prior_journal = dir.join("prior-journal.csv");
    let prior_accounts = dir.join("prior-accounts.csv");
    let prior_rates = dir.join("prior-rates.csv");
    let current_periods = dir.join("current-periods.csv");
    let current_accounts = dir.join("current-accounts.csv");
    fs::write(&prior_periods, "month,status\n").unwrap();
    fs::write(
        &prior_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(
        &prior_journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,99,120001,MN,101,D,100.00\n",
            "2024-12-31,99,120001,MN,201,H,100.00\n",
            "2024-12-31,99,120001,MN,301,D,10.00\n",
            "2024-12-31,99,120001,MN,301,H,10.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &prior_accounts,
        "code,name,type\n101,Cash,A\n201,Equity,P\n301,Revenue,G\n",
    )
    .unwrap();
    fs::write(
        &prior_rates,
        "date,currency,buy,sell\n2024-12-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(&current_periods, "month,status\n").unwrap();
    fs::write(&current_accounts, fs::read(&prior_accounts).unwrap()).unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .args(["99", "120001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&prior_states, finalized.stdout).unwrap();

    let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg("2024-12")
        .output()
        .unwrap();
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    fs::write(&prior_periods, consolidated.stdout).unwrap();

    let january = run_opening(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        "2025-01-15",
    );
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    assert_eq!(
        String::from_utf8(january.stdout).unwrap(),
        "opening_date,prior_month,current_month,subjournal\n2025-01-15,2024-12,2025-01,00\n"
    );

    fs::write(&current_periods, "month,status\n2025-01,P\n").unwrap();
    let february = run_opening(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        "2025-02-01",
    );
    assert!(february.status.success());
    assert_eq!(
        String::from_utf8(february.stdout).unwrap(),
        "opening_date,prior_month,current_month,subjournal\n2025-02-01,2024-12,2025-02,92\n"
    );

    let changed_accounts = dir.join("changed-accounts.csv");
    fs::write(
        &changed_accounts,
        "code,name,type\n101,Cash,A\n201,Equity,P\n301,Revenue,G\n401,New account,A\n",
    )
    .unwrap();
    let changed_chart = run_opening(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &changed_accounts,
        "2025-02-01",
    );
    assert!(!changed_chart.status.success());
    assert!(
        String::from_utf8_lossy(&changed_chart.stderr)
            .contains("prior and current charts have different account codes")
    );
    assert!(changed_chart.stdout.is_empty());

    let unclosed_prior = dir.join("unclosed-prior.csv");
    fs::write(&unclosed_prior, "month,status\n2024-12,P\n").unwrap();
    let not_definitive = run_opening(
        &unclosed_prior,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        "2025-02-01",
    );
    assert!(!not_definitive.status.success());
    assert!(
        String::from_utf8_lossy(&not_definitive.stderr)
            .contains("2024-12 is not definitively consolidated")
    );
    assert!(not_definitive.stdout.is_empty());

    fs::write(&current_periods, "month,status\n2025-02,D\n").unwrap();
    let closed_current = run_opening(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        "2025-02-01",
    );
    assert!(!closed_current.status.success());
    assert!(
        String::from_utf8_lossy(&closed_current.stderr)
            .contains("accounting month 2025-02 is closed")
    );
    assert!(closed_current.stdout.is_empty());

    let bad_dir = dir.join("bad-annual-close");
    fs::create_dir(&bad_dir).unwrap();
    let bad_periods = bad_dir.join("prior-periods.csv");
    let bad_states = bad_dir.join("prior-states.csv");
    let bad_journal = bad_dir.join("prior-journal.csv");
    let bad_rates = bad_dir.join("prior-rates.csv");
    let bad_current_periods = bad_dir.join("current-periods.csv");
    fs::write(&bad_periods, "month,status\n").unwrap();
    fs::write(
        &bad_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(
        &bad_journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,99,120001,MN,101,D,100.00\n",
            "2024-12-31,99,120001,MN,201,H,90.00\n",
            "2024-12-31,99,120001,MN,301,H,10.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &bad_rates,
        "date,currency,buy,sell\n2024-12-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(&bad_current_periods, "month,status\n").unwrap();
    let bad_finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&bad_periods)
        .arg(&bad_states)
        .arg(&bad_journal)
        .arg(&prior_accounts)
        .args(["99", "120001"])
        .output()
        .unwrap();
    assert!(
        bad_finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&bad_finalized.stderr)
    );
    fs::write(&bad_states, bad_finalized.stdout).unwrap();
    let bad_consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&bad_periods)
        .arg(&bad_states)
        .arg(&bad_journal)
        .arg(&prior_accounts)
        .arg(&bad_rates)
        .arg("2024-12")
        .output()
        .unwrap();
    assert!(
        bad_consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&bad_consolidated.stderr)
    );
    fs::write(&bad_periods, bad_consolidated.stdout).unwrap();
    let unclosed_results = run_opening(
        &bad_periods,
        &bad_states,
        &bad_journal,
        &prior_accounts,
        &bad_rates,
        &bad_current_periods,
        &current_accounts,
        "2025-01-15",
    );
    assert!(!unclosed_results.status.success());
    assert!(
        String::from_utf8_lossy(&unclosed_results.stderr)
            .contains("account 301 of type G has a nonzero closing balance")
    );

    fs::write(&current_periods, "month,status\n").unwrap();
    let earlier_states = dir.join("earlier-states.csv");
    let earlier_journal = dir.join("earlier-journal.csv");
    let earlier_rates = dir.join("earlier-rates.csv");
    let states = fs::read_to_string(&prior_states).unwrap();
    fs::write(
        &earlier_states,
        format!("{states}2024-11-30,98,110001,P,\n"),
    )
    .unwrap();
    let journal = fs::read_to_string(&prior_journal).unwrap();
    fs::write(
        &earlier_journal,
        format!(
            "{journal}2024-11-30,98,110001,MN,101,D,10.00\n2024-11-30,98,110001,MN,201,H,10.00\n"
        ),
    )
    .unwrap();
    let rates = fs::read_to_string(&prior_rates).unwrap();
    fs::write(&earlier_rates, format!("{rates}2024-11-01,US,3.70,3.80\n")).unwrap();
    let earlier_pending = run_opening(
        &prior_periods,
        &earlier_states,
        &earlier_journal,
        &prior_accounts,
        &earlier_rates,
        &current_periods,
        &current_accounts,
        "2025-01-15",
    );
    assert!(!earlier_pending.status.success());
    assert!(String::from_utf8_lossy(&earlier_pending.stderr).contains("pending voucher 98/110001"));
    assert!(earlier_pending.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}
