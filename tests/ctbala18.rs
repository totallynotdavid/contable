use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("contable-ctbala18-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique temporary directory for CTBALA18");
}

fn finalize(periods: &Path, states: &Path, journal: &Path, accounts: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .args(["01", "000001"])
        .output()
        .unwrap()
}

fn report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    currency: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbala18"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .args(["2024-02", "10100000", "20199999", currency])
        .output()
        .unwrap()
}

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args(["--input", "month=2024-02", "--input", "currency=MN"])
        .arg(format!(
            "{}/reports/balance-comprobacion-ocho.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn pdf_text(pdf: &Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn ctbala18_reports_eight_digit_accounts_through_the_public_route() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-02-02,01,000001,P,\n",
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format\n",
            "10100001,Cash,A,10,,,\n",
            "20100001,Liability,P,20,,,\n",
            "30100001,Outside range,A,30,,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-02-02,01,000001,MN,10100001,D,40.00\n",
            "2024-02-02,01,000001,MN,20100001,H,40.00\n",
            "2024-02-02,01,000001,MN,30100001,D,5.00\n",
            "2024-02-02,01,000001,MN,20100001,H,5.00\n",
            "2024-02-02,01,000001,US,10100001,D,10.00\n",
            "2024-02-02,01,000001,US,20100001,H,10.00\n",
        ),
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-02-01,US,3.70,3.80\n").unwrap();

    let finalized = finalize(&periods, &states, &journal, &accounts);
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();
    let preview = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "previo"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg("2024-02")
        .output()
        .unwrap();
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    fs::write(&periods, preview.stdout).unwrap();

    let period_input = fs::read(&periods).unwrap();
    let state_input = fs::read(&states).unwrap();
    let journal_input = fs::read(&journal).unwrap();
    let account_input = fs::read(&accounts).unwrap();
    let rate_input = fs::read(&rates).unwrap();
    let mn = report(&periods, &states, &journal, &accounts, &rates, "MN");
    assert!(
        mn.status.success(),
        "{}",
        String::from_utf8_lossy(&mn.stderr)
    );
    let mn_csv = String::from_utf8(mn.stdout).unwrap();
    assert_eq!(
        mn_csv,
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "10100001,Cash,A,MN,40.00,0.00,40.00,0.00\n",
            "20100001,Liability,P,MN,0.00,45.00,0.00,45.00\n",
        )
    );
    let us = report(&periods, &states, &journal, &accounts, &rates, "US");
    assert!(
        us.status.success(),
        "{}",
        String::from_utf8_lossy(&us.stderr)
    );
    assert_eq!(
        String::from_utf8(us.stdout).unwrap(),
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "10100001,Cash,A,US,10.00,0.00,10.00,0.00\n",
            "20100001,Liability,P,US,0.00,10.00,0.00,10.00\n",
        )
    );

    let unselected_journal = dir.join("journal-unselected-pending.csv");
    let unselected_states = dir.join("states-unselected-pending.csv");
    let mut unselected_journal_data = String::from_utf8(journal_input.clone()).unwrap();
    unselected_journal_data.push_str("2024-02-03,01,000009,MN,30100001,D,1.00\n");
    fs::write(&unselected_journal, unselected_journal_data).unwrap();
    let mut unselected_state_data = String::from_utf8(state_input.clone()).unwrap();
    unselected_state_data.push_str("2024-02-03,01,000009,P,\n");
    fs::write(&unselected_states, unselected_state_data).unwrap();
    let pending = report(
        &periods,
        &unselected_states,
        &unselected_journal,
        &accounts,
        &rates,
        "MN",
    );
    assert!(!pending.status.success());
    assert!(pending.stdout.is_empty());
    assert!(String::from_utf8_lossy(&pending.stderr).contains("pending voucher 01/000009"));

    let data = dir.join("ctbala18.csv");
    let pdf = dir.join("ctbala18.pdf");
    fs::write(&data, &mn_csv).unwrap();
    let rendered = compile_report(&data, &pdf);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let text = pdf_text(&pdf);
    for expected in [
        "Balance de comprobación a 8 dígitos",
        "Período consolidado: 2024-02 · Moneda: MN",
        "Cuenta principal: 10",
        "Cuenta principal: 20",
        "10100001",
        "20100001",
        "40.00",
        "45.00",
        "la paridad de cálculos y presentación con CONCAR no está verificada",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    let group_10 = text.find("Cuenta principal: 10").unwrap();
    let account_101 = text.find("10100001").unwrap();
    let cash = text.find("Cash").unwrap();
    let group_20 = text.find("Cuenta principal: 20").unwrap();
    let account_201 = text.find("20100001").unwrap();
    let liability = text.find("Liability").unwrap();
    assert!(
        group_10 < account_101
            && account_101 < cash
            && cash < group_20
            && group_20 < account_201
            && account_201 < liability
    );
    assert_eq!(fs::read(&periods).unwrap(), period_input);
    assert_eq!(fs::read(&states).unwrap(), state_input);
    assert_eq!(fs::read(&journal).unwrap(), journal_input);
    assert_eq!(fs::read(&accounts).unwrap(), account_input);
    assert_eq!(fs::read(&rates).unwrap(), rate_input);
}
