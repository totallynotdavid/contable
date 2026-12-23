use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEST_DIRECTORY: AtomicU64 = AtomicU64::new(0);

fn test_directory(label: &str) -> PathBuf {
    loop {
        let counter = NEXT_TEST_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("contable-{label}-{}-{counter}", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create test directory {}: {error}", dir.display()),
        }
    }
}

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
        .arg(prior_journal.with_file_name("closing.csv"))
        .arg(date)
        .output()
        .unwrap()
}

fn run_opening_generation(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    prior_annexes: &Path,
    prior_document_types: &Path,
    date: &str,
    currency: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-apertura", "generar"])
        .arg(prior_periods)
        .arg(prior_states)
        .arg(prior_journal)
        .arg(prior_accounts)
        .arg(prior_rates)
        .arg(current_periods)
        .arg(current_accounts)
        .arg(prior_journal.with_file_name("closing.csv"))
        .args([date, currency])
        .args(["-", "--references"])
        .arg(prior_annexes)
        .arg(prior_document_types)
        .output()
        .unwrap()
}

#[test]
fn validates_opening_prerequisites_and_returns_the_reserved_subjournal() {
    let dir = test_directory("apertura");
    let prior_periods = dir.join("prior-periods.csv");
    let prior_states = dir.join("prior-states.csv");
    let prior_journal = dir.join("prior-journal.csv");
    let prior_accounts = dir.join("prior-accounts.csv");
    let prior_rates = dir.join("prior-rates.csv");
    let current_periods = dir.join("current-periods.csv");
    let current_accounts = dir.join("current-accounts.csv");
    let closing_rules = dir.join("closing.csv");
    fs::write(&prior_periods, "month,status\n").unwrap();
    fs::write(
        &prior_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(
        &prior_journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,source_ref\n",
            "2024-12-31,99,120001,MN,101,D,100.00,cash-mn\n",
            "2024-12-31,99,120001,MN,201,H,100.00,equity-mn\n",
            "2024-12-31,99,120001,MN,301,D,10.00,revenue-debit\n",
            "2024-12-31,99,120001,MN,301,H,10.00,revenue-credit\n",
            "2024-12-31,99,120001,US,101,H,5.00,cash-us\n",
            "2024-12-31,99,120001,US,201,D,5.00,equity-us\n",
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
    fs::write(
        &closing_rules,
        "sequence,rule,description,voucher,operation,account,target_account\n017,01,Clear balance,017,S,1X,\n",
    )
    .unwrap();
    let prior_annexes = dir.join("prior-annexes.csv");
    let prior_document_types = dir.join("prior-document-types.csv");
    fs::write(
        &prior_annexes,
        "type,code,name,reference,ruc,currency,status\n",
    )
    .unwrap();
    fs::write(&prior_document_types, "table,code,name,side\n").unwrap();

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

    let opening_mn = run_opening_generation(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "MN",
    );
    assert!(
        opening_mn.status.success(),
        "{}",
        String::from_utf8_lossy(&opening_mn.stderr)
    );
    assert_eq!(
        String::from_utf8(opening_mn.stdout.clone()).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,D,100.00,,cash-mn\n",
            "2025-01-15,00,AUTO,201,H,100.00,,equity-mn\n",
        )
    );

    let opening_us = run_opening_generation(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "US",
    );
    assert!(
        opening_us.status.success(),
        "{}",
        String::from_utf8_lossy(&opening_us.stderr)
    );
    assert_eq!(
        String::from_utf8(opening_us.stdout.clone()).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,H,,5.00,cash-us\n",
            "2025-01-15,00,AUTO,201,D,,5.00,equity-us\n",
        )
    );

    let opening_bimonetary = run_opening_generation(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "AMBAS",
    );
    assert!(
        opening_bimonetary.status.success(),
        "{}",
        String::from_utf8_lossy(&opening_bimonetary.stderr)
    );
    assert_eq!(
        String::from_utf8(opening_bimonetary.stdout.clone()).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,D,100.00,,\n",
            "2025-01-15,00,AUTO,101,H,,5.00,\n",
            "2025-01-15,00,AUTO,201,D,,5.00,\n",
            "2025-01-15,00,AUTO,201,H,100.00,,\n",
        )
    );

    let default_opening = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi25", "generar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_accounts)
        .arg(&closing_rules)
        .arg("2025-01-15")
        .output()
        .unwrap();
    assert!(
        default_opening.status.success(),
        "{}",
        String::from_utf8_lossy(&default_opening.stderr)
    );
    assert_eq!(
        String::from_utf8(default_opening.stdout).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,D,100.00,,\n",
            "2025-01-15,00,AUTO,101,H,,5.00,\n",
            "2025-01-15,00,AUTO,201,D,,5.00,\n",
            "2025-01-15,00,AUTO,201,H,100.00,,\n",
        )
    );

    let invalid_currency = run_opening_generation(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "EUR",
    );
    assert!(!invalid_currency.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_currency.stderr)
            .contains("opening currency must be MN, US, or AMBAS")
    );
    assert!(invalid_currency.stdout.is_empty());

    let current_states = dir.join("current-states.csv");
    let current_journal = dir.join("current-journal.csv");
    let current_numbering = dir.join("current-numbering.csv");
    let subjournals = dir.join("subjournals.csv");
    let mn_template = dir.join("opening-mn.csv");
    let us_template = dir.join("opening-us.csv");
    fs::write(
        &current_states,
        "date,subjournal,voucher,status,finalized_hash\n",
    )
    .unwrap();
    fs::write(
        &current_journal,
        "date,subjournal,voucher,currency,account,side,amount,source_ref\n",
    )
    .unwrap();
    fs::write(&current_numbering, "month,subjournal,last_number\n").unwrap();
    fs::write(
        &subjournals,
        concat!(
            "code,name\n",
            "00,Opening entry\n",
            "01,General\n",
            "11,Purchases\n",
            "55,Exchange adjustment\n",
            "56,Exchange difference\n",
            "92,Other opening entry\n",
            "99,Closing entry\n",
        ),
    )
    .unwrap();

    let mn_template_path = dir.join("opening-per-currency-mn.csv");
    let us_template_path = dir.join("opening-per-currency-us.csv");
    let separate_templates = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi25", "generar-por-moneda"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_accounts)
        .arg(prior_journal.with_file_name("closing.csv"))
        .arg("2025-01-15")
        .arg(&mn_template_path)
        .arg(&us_template_path)
        .args(["-", "-", "-"])
        .output()
        .unwrap();
    assert!(
        separate_templates.status.success(),
        "{}",
        String::from_utf8_lossy(&separate_templates.stderr)
    );
    assert_eq!(
        fs::read_to_string(&mn_template_path).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,D,100.00,,cash-mn\n",
            "2025-01-15,00,AUTO,201,H,100.00,,equity-mn\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&us_template_path).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref\n",
            "2025-01-15,00,AUTO,101,H,,5.00,cash-us\n",
            "2025-01-15,00,AUTO,201,D,,5.00,equity-us\n",
        )
    );

    let equivalences = dir.join("account-equivalences.csv");
    fs::write(
        &equivalences,
        "source_account,target_account\n101,101\n201,201\n301,301\n",
    )
    .unwrap();
    let mapped_mn = dir.join("mapped-opening-mn.csv");
    let mapped_us = dir.join("mapped-opening-us.csv");
    let mapped_templates = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctutil30", "generar-por-moneda"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_accounts)
        .arg(prior_journal.with_file_name("closing.csv"))
        .arg(&equivalences)
        .arg("2025-01-15")
        .arg(&mapped_mn)
        .arg(&mapped_us)
        .args(["-", "-", "-"])
        .output()
        .unwrap();
    assert!(
        mapped_templates.status.success(),
        "{}",
        String::from_utf8_lossy(&mapped_templates.stderr)
    );
    assert_eq!(
        fs::read_to_string(&mapped_mn).unwrap(),
        fs::read_to_string(&mn_template_path).unwrap()
    );
    assert_eq!(
        fs::read_to_string(&mapped_us).unwrap(),
        fs::read_to_string(&us_template_path).unwrap()
    );

    let mapped_registered_journal = dir.join("mapped-current-journal.csv");
    let mapped_registered_states = dir.join("mapped-current-states.csv");
    let mapped_registered_numbering = dir.join("mapped-current-numbering.csv");
    let mapped_registered = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctutil30", "generar-registrar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&current_accounts)
        .arg(&closing_rules)
        .arg(&equivalences)
        .arg(&current_numbering)
        .arg(&subjournals)
        .args(["2025-01-15", "AMBAS", "-", "-", "-", "-", "-", "-"])
        .arg(&mapped_registered_journal)
        .arg(&mapped_registered_states)
        .arg(&mapped_registered_numbering)
        .output()
        .unwrap();
    assert!(
        mapped_registered.status.success(),
        "{}",
        String::from_utf8_lossy(&mapped_registered.stderr)
    );
    assert_eq!(
        String::from_utf8(mapped_registered.stdout).unwrap(),
        "currency,subjournal,voucher\nAMBAS,00,010001\n"
    );
    let mapped_registered_journal_data = fs::read_to_string(&mapped_registered_journal).unwrap();
    assert!(mapped_registered_journal_data.contains("2025-01-15,00,010001,MN,101,D,100.00"));
    assert!(mapped_registered_journal_data.contains("2025-01-15,00,010001,MN,201,H,100.00"));
    assert!(mapped_registered_journal_data.contains("2025-01-15,00,010001,US,101,H,5.00"));
    assert!(mapped_registered_journal_data.contains("2025-01-15,00,010001,US,201,D,5.00"));
    assert_eq!(
        fs::read_to_string(&mapped_registered_states).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n2025-01-15,00,010001,P,\n"
    );
    assert_eq!(
        fs::read_to_string(&mapped_registered_numbering).unwrap(),
        "month,subjournal,last_number\n2025-01,00,0001\n"
    );
    assert_eq!(
        fs::read_to_string(&current_states).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n"
    );
    assert_eq!(
        fs::read_to_string(&current_journal).unwrap(),
        "date,subjournal,voucher,currency,account,side,amount,source_ref\n"
    );
    assert_eq!(
        fs::read_to_string(&current_numbering).unwrap(),
        "month,subjournal,last_number\n"
    );

    let mapped_separate_journal = dir.join("mapped-current-journal-per-currency.csv");
    let mapped_separate_states = dir.join("mapped-current-states-per-currency.csv");
    let mapped_separate_numbering = dir.join("mapped-current-numbering-per-currency.csv");
    let mapped_separate = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctutil30", "generar-registrar-por-moneda"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&current_accounts)
        .arg(&closing_rules)
        .arg(&equivalences)
        .arg(&current_numbering)
        .arg(&subjournals)
        .args(["2025-01-15", "-", "-", "-", "-", "-", "-"])
        .arg(&mapped_separate_journal)
        .arg(&mapped_separate_states)
        .arg(&mapped_separate_numbering)
        .output()
        .unwrap();
    assert!(
        mapped_separate.status.success(),
        "{}",
        String::from_utf8_lossy(&mapped_separate.stderr)
    );
    assert_eq!(
        String::from_utf8(mapped_separate.stdout).unwrap(),
        "currency,subjournal,voucher\nMN,00,010001\nUS,00,010002\n"
    );
    let mapped_separate_journal_data = fs::read_to_string(&mapped_separate_journal).unwrap();
    assert!(mapped_separate_journal_data.contains("2025-01-15,00,010001,MN,101,D,100.00"));
    assert!(mapped_separate_journal_data.contains("2025-01-15,00,010002,US,101,H,5.00"));
    assert_eq!(
        fs::read_to_string(&mapped_separate_states).unwrap(),
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-15,00,010001,P,\n",
            "2025-01-15,00,010002,P,\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&mapped_separate_numbering).unwrap(),
        "month,subjournal,last_number\n2025-01,00,0002\n"
    );
    assert_eq!(
        fs::read_to_string(&current_states).unwrap(),
        "date,subjournal,voucher,status,finalized_hash\n"
    );
    assert_eq!(
        fs::read_to_string(&current_journal).unwrap(),
        "date,subjournal,voucher,currency,account,side,amount,source_ref\n"
    );
    assert_eq!(
        fs::read_to_string(&current_numbering).unwrap(),
        "month,subjournal,last_number\n"
    );

    let separate_journal = dir.join("current-journal-per-currency.csv");
    let separate_states = dir.join("current-states-per-currency.csv");
    let separate_numbering = dir.join("current-numbering-per-currency.csv");
    let separate_registration = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi25", "generar-registrar-por-moneda"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&current_accounts)
        .arg(prior_journal.with_file_name("closing.csv"))
        .arg(&current_numbering)
        .arg(&subjournals)
        .arg("2025-01-15")
        .args(["-", "-", "-", "-", "-", "-"])
        .arg(&separate_journal)
        .arg(&separate_states)
        .arg(&separate_numbering)
        .output()
        .unwrap();
    assert!(
        separate_registration.status.success(),
        "{}",
        String::from_utf8_lossy(&separate_registration.stderr)
    );
    assert_eq!(
        String::from_utf8(separate_registration.stdout).unwrap(),
        concat!(
            "currency,subjournal,voucher\n",
            "MN,00,010001\n",
            "US,00,010002\n",
        )
    );
    let separate_journal_data = fs::read_to_string(&separate_journal).unwrap();
    assert!(separate_journal_data.contains("2025-01-15,00,010001,MN,101,D,100.00"));
    assert!(separate_journal_data.contains("2025-01-15,00,010002,US,101,H,5.00"));
    assert!(separate_journal_data.contains("2025-01-15,00,010002,US,201,D,5.00"));
    assert!(separate_journal_data.contains("2025-01-15,00,010001,MN,101,D,100.00,cash-mn"));
    assert!(separate_journal_data.contains("2025-01-15,00,010002,US,101,H,5.00,cash-us"));
    assert_eq!(
        fs::read_to_string(&separate_states).unwrap(),
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-15,00,010001,P,\n",
            "2025-01-15,00,010002,P,\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&separate_numbering).unwrap(),
        "month,subjournal,last_number\n2025-01,00,0002\n"
    );

    let exhausted_numbering = dir.join("exhausted-numbering.csv");
    fs::write(
        &exhausted_numbering,
        "month,subjournal,last_number\n2025-01,00,9998\n",
    )
    .unwrap();
    let failed_journal = dir.join("failed-journal.csv");
    let failed_states = dir.join("failed-states.csv");
    let failed_numbering = dir.join("failed-numbering.csv");
    let failed_registration = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["asientos-apertura", "generar-registrar-por-moneda"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&current_accounts)
        .arg(prior_journal.with_file_name("closing.csv"))
        .arg(&exhausted_numbering)
        .arg(&subjournals)
        .arg("2025-01-15")
        .args(["-", "-", "-", "-", "-", "-"])
        .arg(&failed_journal)
        .arg(&failed_states)
        .arg(&failed_numbering)
        .output()
        .unwrap();
    assert!(!failed_registration.status.success());
    assert!(String::from_utf8_lossy(&failed_registration.stderr).contains("numbering exhausted"));
    assert!(!failed_journal.exists());
    assert!(!failed_states.exists());
    assert!(!failed_numbering.exists());

    let bimonetary_template = dir.join("opening-bimonetary.csv");
    fs::write(&bimonetary_template, opening_bimonetary.stdout).unwrap();
    let bimonetary_journal = dir.join("current-journal-bimonetary.csv");
    let bimonetary_states = dir.join("current-states-bimonetary.csv");
    let bimonetary_numbering = dir.join("current-numbering-bimonetary.csv");
    let register_bimonetary = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&bimonetary_template)
        .arg(&current_accounts)
        .arg(&current_numbering)
        .arg(&bimonetary_journal)
        .arg(&bimonetary_states)
        .arg(&bimonetary_numbering)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        register_bimonetary.status.success(),
        "{}",
        String::from_utf8_lossy(&register_bimonetary.stderr)
    );
    let registered_bimonetary = fs::read_to_string(&bimonetary_journal).unwrap();
    for expected in [
        "2025-01-15,00,010001,MN,101,D,100.00",
        "2025-01-15,00,010001,US,101,H,5.00",
        "2025-01-15,00,010001,US,201,D,5.00",
        "2025-01-15,00,010001,MN,201,H,100.00",
    ] {
        assert!(registered_bimonetary.contains(expected));
    }
    assert_eq!(
        fs::read_to_string(&bimonetary_states).unwrap(),
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2025-01-15,00,010001,P,\n",
        )
    );
    assert_eq!(
        fs::read_to_string(&bimonetary_numbering).unwrap(),
        "month,subjournal,last_number\n2025-01,00,0001\n"
    );

    fs::write(&mn_template, opening_mn.stdout).unwrap();
    fs::write(&us_template, opening_us.stdout).unwrap();
    let mn_journal = dir.join("current-journal-mn.csv");
    let mn_states = dir.join("current-states-mn.csv");
    let mn_numbering = dir.join("current-numbering-mn.csv");
    let register_mn = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&current_periods)
        .arg(&current_states)
        .arg(&current_journal)
        .arg(&mn_template)
        .arg(&current_accounts)
        .arg(&current_numbering)
        .arg(&mn_journal)
        .arg(&mn_states)
        .arg(&mn_numbering)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        register_mn.status.success(),
        "{}",
        String::from_utf8_lossy(&register_mn.stderr)
    );
    assert!(String::from_utf8_lossy(&register_mn.stdout).contains("010001"));

    let us_journal = dir.join("current-journal-us.csv");
    let us_states = dir.join("current-states-us.csv");
    let us_numbering = dir.join("current-numbering-us.csv");
    let register_us = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "registrar-auto"])
        .arg(&current_periods)
        .arg(&mn_states)
        .arg(&mn_journal)
        .arg(&us_template)
        .arg(&current_accounts)
        .arg(&mn_numbering)
        .arg(&us_journal)
        .arg(&us_states)
        .arg(&us_numbering)
        .arg(&subjournals)
        .output()
        .unwrap();
    assert!(
        register_us.status.success(),
        "{}",
        String::from_utf8_lossy(&register_us.stderr)
    );
    let registered_journal = fs::read_to_string(&us_journal).unwrap();
    assert!(registered_journal.contains("2025-01-15,00,010001,MN,101,D,100.00"));
    assert!(registered_journal.contains("2025-01-15,00,010002,US,101,H,5.00"));
    assert!(registered_journal.contains("2025-01-15,00,010002,US,201,D,5.00"));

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
    fs::write(
        bad_dir.join("closing.csv"),
        "sequence,rule,description,voucher,operation,account,target_account\n017,01,Clear balance,017,S,1X,\n",
    )
    .unwrap();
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
            "{journal}2024-11-30,98,110001,MN,101,D,10.00,cash\n2024-11-30,98,110001,MN,201,H,10.00,equity\n"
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

    let terminal_journal = dir.join("prior-journal-terminal.csv");
    let terminal_states = dir.join("prior-states-terminal.csv");
    let terminal_periods = dir.join("prior-periods-terminal.csv");
    fs::write(
        &terminal_journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,source_ref,te_amount\n",
            "2024-12-31,99,120001,MN,101,D,100.00,cash-mn,\n",
            "2024-12-31,99,120001,MN,201,H,100.00,equity-mn,\n",
            "2024-12-31,99,120001,MN,301,D,10.00,revenue-debit,\n",
            "2024-12-31,99,120001,MN,301,H,10.00,revenue-credit,\n",
            "2024-12-31,99,120001,US,101,H,5.00,cash-us,\n",
            "2024-12-31,99,120001,US,201,D,5.00,equity-us,\n",
            "2024-12-31,99,120001,MN,101,D,0.00,terminal-only,1.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &terminal_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(&terminal_periods, "month,status\n").unwrap();
    let terminal_finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&terminal_periods)
        .arg(&terminal_states)
        .arg(&terminal_journal)
        .arg(&prior_accounts)
        .args(["99", "120001"])
        .output()
        .unwrap();
    assert!(
        terminal_finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&terminal_finalized.stderr)
    );
    fs::write(&terminal_states, terminal_finalized.stdout).unwrap();
    let terminal_consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&terminal_periods)
        .arg(&terminal_states)
        .arg(&terminal_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg("2024-12")
        .output()
        .unwrap();
    assert!(
        terminal_consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&terminal_consolidated.stderr)
    );
    fs::write(&terminal_periods, terminal_consolidated.stdout).unwrap();
    let unsupported_terminal_balance = run_opening_generation(
        &terminal_periods,
        &terminal_states,
        &terminal_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "AMBAS",
    );
    assert!(!unsupported_terminal_balance.status.success());
    assert!(
        String::from_utf8_lossy(&unsupported_terminal_balance.stderr)
            .contains("opening entry cannot carry net te_amount 1.00 for balance account 101")
    );
    assert!(unsupported_terminal_balance.stdout.is_empty());

    let zero_terminal_journal = dir.join("prior-journal-zero-terminal.csv");
    let zero_terminal_journal_data = fs::read_to_string(&terminal_journal)
        .unwrap()
        .replace("0.00,terminal-only,1.00\n", "0.00,terminal-only,0.00\n");
    fs::write(&zero_terminal_journal, zero_terminal_journal_data).unwrap();
    let zero_terminal_states = dir.join("prior-states-zero-terminal.csv");
    fs::write(
        &zero_terminal_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    let zero_terminal_periods = dir.join("prior-periods-zero-terminal.csv");
    fs::write(&zero_terminal_periods, "month,status\n").unwrap();
    let zero_terminal_finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&zero_terminal_periods)
        .arg(&zero_terminal_states)
        .arg(&zero_terminal_journal)
        .arg(&prior_accounts)
        .args(["99", "120001"])
        .output()
        .unwrap();
    assert!(
        zero_terminal_finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&zero_terminal_finalized.stderr)
    );
    fs::write(&zero_terminal_states, zero_terminal_finalized.stdout).unwrap();
    let zero_terminal_consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "definitivo"])
        .arg(&zero_terminal_periods)
        .arg(&zero_terminal_states)
        .arg(&zero_terminal_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg("2024-12")
        .output()
        .unwrap();
    assert!(
        zero_terminal_consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&zero_terminal_consolidated.stderr)
    );
    fs::write(&zero_terminal_periods, zero_terminal_consolidated.stdout).unwrap();
    let zero_terminal_opening = run_opening_generation(
        &zero_terminal_periods,
        &zero_terminal_states,
        &zero_terminal_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "AMBAS",
    );
    assert!(
        zero_terminal_opening.status.success(),
        "{}",
        String::from_utf8_lossy(&zero_terminal_opening.stderr)
    );
    assert_eq!(
        String::from_utf8(zero_terminal_opening.stdout).unwrap(),
        concat!(
            "date,subjournal,voucher,account,side,mn_amount,us_amount,source_ref,te_amount\n",
            "2025-01-15,00,AUTO,101,D,100.00,,,\n",
            "2025-01-15,00,AUTO,101,H,,5.00,,\n",
            "2025-01-15,00,AUTO,201,D,,5.00,,\n",
            "2025-01-15,00,AUTO,201,H,100.00,,,\n",
        )
    );

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn opening_uses_dfeccom2_for_prior_balance_cutoff_and_falls_back_to_voucher_date() {
    let dir = test_directory("apertura-dfeccom2");
    let prior_periods = dir.join("prior-periods.csv");
    let prior_states = dir.join("prior-states.csv");
    let prior_journal = dir.join("prior-journal.csv");
    let prior_accounts = dir.join("prior-accounts.csv");
    let prior_rates = dir.join("prior-rates.csv");
    let current_periods = dir.join("current-periods.csv");
    let current_accounts = dir.join("current-accounts.csv");
    let prior_annexes = dir.join("prior-annexes.csv");
    let prior_document_types = dir.join("prior-document-types.csv");

    fs::write(&prior_periods, "month,status\n").unwrap();
    fs::write(
        &prior_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(
        &prior_journal,
        concat!(
            "date,dfeccom2,subjournal,voucher,currency,account,side,amount\n",
            "2024-12-31,,99,120001,MN,101,D,100.00\n",
            "2024-12-31,,99,120001,MN,201,H,100.00\n",
            "2024-12-31,2025-01-01,99,120001,MN,301,D,25.00\n",
            "2024-12-31,2025-01-01,99,120001,MN,201,H,25.00\n",
            "2024-12-31,2025-01-01,99,120001,MN,401,D,40.00\n",
            "2024-12-31,2025-01-01,99,120001,MN,201,H,40.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &prior_accounts,
        "code,name,type\n101,Cash,A\n201,Equity,P\n301,Deferred cash,A\n401,Later revenue,G\n",
    )
    .unwrap();
    fs::write(
        &prior_rates,
        "date,currency,buy,sell\n2024-12-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(&current_periods, "month,status\n").unwrap();
    fs::write(&current_accounts, fs::read(&prior_accounts).unwrap()).unwrap();
    fs::write(
        dir.join("closing.csv"),
        "sequence,rule,description,voucher,operation,account,target_account\n017,01,Clear balance,017,S,1X,\n",
    )
    .unwrap();
    fs::write(
        &prior_annexes,
        "type,code,name,reference,ruc,currency,status\n",
    )
    .unwrap();
    fs::write(&prior_document_types, "table,code,name,side\n").unwrap();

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

    let generated = run_opening_generation(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        &prior_annexes,
        &prior_document_types,
        "2025-01-15",
        "MN",
    );
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let mut reader = csv::Reader::from_reader(generated.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let side = headers.iter().position(|header| header == "side").unwrap();
    let amount = headers
        .iter()
        .position(|header| header == "mn_amount")
        .unwrap();
    let rows: Vec<_> = reader
        .records()
        .map(|row| {
            let row = row.unwrap();
            (
                row[account].to_owned(),
                row[side].to_owned(),
                row[amount].to_owned(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("101".to_owned(), "D".to_owned(), "100.00".to_owned()),
            ("201".to_owned(), "H".to_owned(), "100.00".to_owned()),
        ]
    );

    let mapped_current_accounts = dir.join("mapped-current-accounts.csv");
    let equivalences = dir.join("account-equivalences.csv");
    fs::write(
        &mapped_current_accounts,
        "code,name,type\n101,Cash,A\n201,Equity,P\n",
    )
    .unwrap();
    fs::write(
        &equivalences,
        "source_account,target_account\n101,101\n201,201\n",
    )
    .unwrap();
    let mapped = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctutil30", "generar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&mapped_current_accounts)
        .arg(dir.join("closing.csv"))
        .arg(&equivalences)
        .args(["2025-01-15", "MN", "-"])
        .arg(&prior_annexes)
        .arg(&prior_document_types)
        .output()
        .unwrap();
    assert!(
        mapped.status.success(),
        "{}",
        String::from_utf8_lossy(&mapped.stderr)
    );

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn document_opening_uses_snapshot_document_and_due_dates() {
    let dir = test_directory("apertura-due-date");
    let prior_periods = dir.join("prior-periods.csv");
    let prior_states = dir.join("prior-states.csv");
    let prior_journal = dir.join("prior-journal.csv");
    let prior_accounts = dir.join("prior-accounts.csv");
    let prior_rates = dir.join("prior-rates.csv");
    let current_periods = dir.join("current-periods.csv");
    let current_accounts = dir.join("current-accounts.csv");
    let prior_annexes = dir.join("prior-annexes.csv");
    let prior_document_types = dir.join("prior-document-types.csv");
    let closing_rules = dir.join("closing.csv");

    fs::write(&prior_periods, "month,status\n").unwrap();
    fs::write(
        &prior_states,
        "date,subjournal,voucher,status,finalized_hash\n2024-12-31,99,120001,P,\n",
    )
    .unwrap();
    fs::write(
        &prior_journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,annex,document_type,document_number,document_date,due_date,legacy_dfecdoc2,legacy_dfecven2\n",
            "2024-12-31,99,120001,MN,101,D,60.00,H001,FA,INV-1,2024-12-01,,2024-12-01,\n",
            "2024-12-31,99,120001,MN,101,D,40.00,H001,FA,INV-1,2024-12-02,2024-12-15,2024-12-02,2024-12-15\n",
            "2024-12-31,99,120001,MN,201,H,100.00,,,,,,,\n",
        ),
    )
    .unwrap();
    let accounts = concat!(
        "code,name,type,balance_level,annex_type\n",
        "101,Receivable,A,3,H\n",
        "201,Offset,P,,\n",
    );
    fs::write(&prior_accounts, accounts).unwrap();
    fs::write(&current_accounts, accounts).unwrap();
    fs::write(
        &prior_rates,
        "date,currency,buy,sell\n2024-12-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(&current_periods, "month,status\n").unwrap();
    fs::write(
        &closing_rules,
        "sequence,rule,description,voucher,operation,account,target_account\n017,01,Clear balance,017,S,1X,\n",
    )
    .unwrap();
    fs::write(
        &prior_annexes,
        "type,code,name,reference,ruc,currency,status\nH,H001,Customer,,20100000001,MN,V\n",
    )
    .unwrap();
    fs::write(
        &prior_document_types,
        "table,code,name,side\n06,FA,Invoice,\n",
    )
    .unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .args(["99", "120001"])
        .arg("-")
        .arg(&prior_annexes)
        .arg(&prior_document_types)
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
        .args(["2024-12", "-"])
        .arg(&prior_annexes)
        .arg(&prior_document_types)
        .output()
        .unwrap();
    assert!(
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    fs::write(&prior_periods, consolidated.stdout).unwrap();

    let generated = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctmovi25", "generar"])
        .arg(&prior_periods)
        .arg(&prior_states)
        .arg(&prior_journal)
        .arg(&prior_accounts)
        .arg(&prior_rates)
        .arg(&current_periods)
        .arg(&current_accounts)
        .arg(&closing_rules)
        .args(["2025-01-15", "MN", "-", "--references"])
        .arg(&prior_annexes)
        .arg(&prior_document_types)
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let mut reader = csv::Reader::from_reader(generated.stdout.as_slice());
    let headers = reader.headers().unwrap().clone();
    let account = headers
        .iter()
        .position(|header| header == "account")
        .unwrap();
    let side = headers.iter().position(|header| header == "side").unwrap();
    let due_date = headers
        .iter()
        .position(|header| header == "due_date")
        .unwrap();
    let document_date = headers
        .iter()
        .position(|header| header == "document_date")
        .unwrap();
    let legacy_document_date = headers
        .iter()
        .position(|header| header == "legacy_dfecdoc2")
        .unwrap();
    let legacy_due_date = headers
        .iter()
        .position(|header| header == "legacy_dfecven2")
        .unwrap();
    let opening_line = reader
        .records()
        .map(Result::unwrap)
        .find(|row| row.get(account) == Some("101") && row.get(side) == Some("D"))
        .unwrap();
    assert_eq!(opening_line.get(due_date), Some(""));
    assert_eq!(opening_line.get(document_date), Some("2024-12-01"));
    assert_eq!(opening_line.get(legacy_document_date), Some("2024-12-01"));
    assert_eq!(opening_line.get(legacy_due_date), Some("2024-12-01"));

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_opening_when_the_prior_year_has_no_journal_entries() {
    let dir = test_directory("apertura-empty-prior");
    let prior_periods = dir.join("prior-periods.csv");
    let prior_states = dir.join("prior-states.csv");
    let prior_journal = dir.join("prior-journal.csv");
    let prior_accounts = dir.join("prior-accounts.csv");
    let prior_rates = dir.join("prior-rates.csv");
    let current_periods = dir.join("current-periods.csv");
    let current_accounts = dir.join("current-accounts.csv");
    let closing_rules = dir.join("closing.csv");
    fs::write(&prior_periods, "month,status\n2024-12,D\n").unwrap();
    fs::write(
        &prior_states,
        "date,subjournal,voucher,status,finalized_hash\n",
    )
    .unwrap();
    fs::write(
        &prior_journal,
        "date,subjournal,voucher,currency,account,side,amount\n",
    )
    .unwrap();
    fs::write(&prior_accounts, "code,name,type\n101,Cash,A\n").unwrap();
    fs::write(&prior_rates, "date,currency,buy,sell\n").unwrap();
    fs::write(&current_periods, "month,status\n").unwrap();
    fs::write(&current_accounts, "code,name,type\n101,Cash,A\n").unwrap();
    fs::write(
        &closing_rules,
        "sequence,rule,description,voucher,operation,account,target_account\n017,01,Clear balance,017,S,1X,\n",
    )
    .unwrap();

    let result = run_opening(
        &prior_periods,
        &prior_states,
        &prior_journal,
        &prior_accounts,
        &prior_rates,
        &current_periods,
        &current_accounts,
        "2025-01-01",
    );
    assert!(!result.status.success());
    assert_eq!(
        String::from_utf8_lossy(&result.stderr).trim(),
        "contable: prior year 2024 has no journal entries"
    );
    assert!(result.stdout.is_empty());

    fs::remove_dir_all(dir).unwrap();
}
