use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!("{prefix}-{}-{id}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique temporary directory for {prefix}");
}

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

fn balance_monedas_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    include_exchange_rate: bool,
    account_range: Option<(&str, &str)>,
    centers: Option<&Path>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["balance-comprobacion", "monedas"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month);
    if include_exchange_rate {
        command.arg("--exchange-rate");
    }
    if let Some((start, end)) = account_range {
        command.args([start, end]);
    }
    if let Some(centers) = centers {
        command.arg(centers);
    }
    command.output().unwrap()
}

fn ctbala09_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    include_exchange_rate: bool,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctbala09"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month)
        .arg(account_start)
        .arg(account_end);
    if include_exchange_rate {
        command.arg("--exchange-rate");
    }
    command.output().unwrap()
}

fn balance_ocho_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    centers: Option<&Path>,
    references: Option<(&Path, &Path)>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["balance-comprobacion", "ocho"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month)
        .arg(account_start)
        .arg(account_end)
        .arg(currency);
    if let Some((annexes, document_types)) = references {
        command.arg(centers.unwrap_or_else(|| Path::new("-")));
        command.arg("--references").arg(annexes).arg(document_types);
    } else if let Some(centers) = centers {
        command.arg(centers);
    }
    command.output().unwrap()
}

fn ctbala18_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctbala18"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month)
        .arg(account_start)
        .arg(account_end)
        .arg(currency)
        .output()
        .unwrap()
}

fn sumas_saldos_report(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    currency: &str,
    include_order: &str,
    level: &str,
    centers: Option<&Path>,
    references: Option<(&Path, &Path)>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["sumas-saldos"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month)
        .arg(currency)
        .arg(include_order)
        .arg(level);
    if let Some((annexes, document_types)) = references {
        command.arg(centers.unwrap_or_else(|| Path::new("-")));
        command.arg("--references").arg(annexes).arg(document_types);
    } else if let Some(centers) = centers {
        command.arg(centers);
    }
    command.output().unwrap()
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn compile_monedas_report(data: &Path, month: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg(format!(
            "{}/reports/balance-comprobacion-monedas.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn compile_monedas_report_with_spacing(
    data: &Path,
    month: &str,
    spacing: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg(format!("spacing={spacing}"))
        .arg(format!(
            "{}/reports/balance-comprobacion-monedas.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn compile_ocho_report(data: &Path, month: &str, currency: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg(format!("currency={currency}"))
        .arg(format!(
            "{}/reports/balance-comprobacion-ocho.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn compile_ctbala08_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctbala08.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn compile_sumas_saldos_report(
    data: &Path,
    month: &str,
    currency: &str,
    include_order: &str,
    level: &str,
    form: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg(format!("currency={currency}"))
        .arg("--input")
        .arg(format!("include-order={include_order}"))
        .arg("--input")
        .arg(format!("level={level}"))
        .arg("--input")
        .arg(format!("form={form}"))
        .arg(format!(
            "{}/reports/sumas-saldos.typ",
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

fn pdf_word_y(pdf: &Path, word: &str) -> f64 {
    let output = Command::new("pdftotext")
        .args(["-bbox"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bbox = String::from_utf8(output.stdout).unwrap();
    let marker = format!(">{word}</word>");
    let line = bbox
        .lines()
        .find(|line| line.contains(&marker))
        .unwrap_or_else(|| panic!("missing {word:?} in PDF bounding boxes"));
    line.split_once("yMin=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .and_then(|(value, _)| value.parse().ok())
        .unwrap_or_else(|| panic!("missing yMin for {word:?} in {line}"))
}

#[test]
fn trial_balance_reports_require_consolidation_and_preserve_sources() {
    let dir = temp_dir("contable-balance");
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
        concat!(
            "code,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format\n",
            "101,Cash,A,10,,,\n",
            "201,Liability,P,20,,,\n",
            "301,Sales,G,,11,13,12\n",
            "10,Current assets,X,BS10,,,\n",
            "20,Liabilities,X,BS20,,,\n",
            "30,Results,X,,FN30,NA30,C30\n",
            "40,Order accounts,X,,,,\n",
            "401,Order debit,O,,,,\n",
            "402,Order credit,O,,,,\n",
        ),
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
            "2024-03-02,01,000002,MN,401,D,5.00\n",
            "2024-03-02,01,000002,MN,402,H,5.00\n",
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
    let module_report = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .arg(command)
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .arg(&rates)
            .args(["2024-02", "-", "-", "MN", "none", "1"])
            .output()
            .unwrap()
    };
    let ctbala08 = module_report("ctbala08");
    let ctdocu11 = module_report("ctdocu11");
    assert!(
        ctbala08.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala08.stderr)
    );
    assert!(
        ctdocu11.status.success(),
        "{}",
        String::from_utf8_lossy(&ctdocu11.stderr)
    );
    assert_eq!(ctdocu11.stdout, ctbala08.stdout);
    let ctbala08_csv = String::from_utf8(ctbala08.stdout).unwrap();
    assert_eq!(
        ctbala08_csv,
        concat!(
            "record_type,parity,month,account_start,account_end,currency,subtotal_option,spacing,account,name,account_type,level,debit,credit,debit_balance,credit_balance,extended_company_name\n",
            "criteria,partial,2024-02,-,-,MN,none,1,,,,,0.00,0.00,0.00,0.00,-\n",
            "detail,partial,2024-02,-,-,MN,none,1,101,Cash,A,detail,140.00,0.00,140.00,0.00,-\n",
            "detail,partial,2024-02,-,-,MN,none,1,201,Liability,P,detail,0.00,100.00,0.00,100.00,-\n",
            "detail,partial,2024-02,-,-,MN,none,1,301,Sales,G,detail,0.00,40.00,0.00,40.00,-\n",
            "grand_total,partial,2024-02,-,-,MN,none,1,,TOTAL GENERAL,,,140.00,140.00,0.00,0.00,-\n",
        )
    );
    let ctbala08_csv_path = dir.join("ctbala08.csv");
    let ctbala08_pdf_path = dir.join("ctbala08.pdf");
    fs::write(&ctbala08_csv_path, &ctbala08_csv).unwrap();
    let rendered = compile_ctbala08_report(&ctbala08_csv_path, &ctbala08_pdf_path);
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let rendered_text = pdf_text(&ctbala08_pdf_path);
    for expected in [
        "Balance de comprobación",
        "CTBALA08",
        "Mes 2024-02",
        "Cash",
        "Liability",
        "Sales",
        "TOTAL GENERAL",
        "140.00",
        "100.00",
        "la paridad de cálculos y presentación con CONCAR no está verificada",
    ] {
        assert!(
            rendered_text.contains(expected),
            "missing {expected:?} in {rendered_text}"
        );
    }
    let rendered_order = ["Cash", "Liability", "Sales", "TOTAL GENERAL"].map(|label| {
        rendered_text
            .find(label)
            .unwrap_or_else(|| panic!("missing {label}"))
    });
    assert!(
        rendered_order.windows(2).all(|pair| pair[0] < pair[1]),
        "CTBALA08 PDF rows are out of order: {rendered_text}"
    );
    assert_eq!(fs::read(&periods).unwrap(), period_input);
    assert_eq!(fs::read(&states).unwrap(), state_input);
    assert_eq!(fs::read(&journal).unwrap(), journal_input);
    assert_eq!(fs::read(&accounts).unwrap(), account_input);
    assert_eq!(fs::read(&rates).unwrap(), rate_input);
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
    let eight = balance_ocho_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", "MN", None, None,
    );
    assert!(
        eight.status.success(),
        "{}",
        String::from_utf8_lossy(&eight.stderr)
    );
    let eight_csv = String::from_utf8(eight.stdout).unwrap();
    let expected_eight = balance_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        Some(("101", "201", "MN")),
        None,
    );
    assert!(expected_eight.status.success());
    assert_eq!(eight_csv, String::from_utf8(expected_eight.stdout).unwrap());
    let ctbala18_mn = ctbala18_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", "MN",
    );
    assert!(
        ctbala18_mn.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala18_mn.stderr)
    );
    let ctbala18_mn_csv = String::from_utf8(ctbala18_mn.stdout).unwrap();
    assert_eq!(
        ctbala18_mn_csv,
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,MN,140.00,0.00,140.00,0.00\n",
            "201,Liability,P,MN,0.00,100.00,0.00,100.00\n",
        )
    );
    let ctbala18_us = ctbala18_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", "US",
    );
    assert!(
        ctbala18_us.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala18_us.stderr)
    );
    assert_eq!(
        String::from_utf8(ctbala18_us.stdout).unwrap(),
        concat!(
            "account,name,type,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,US,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,US,0.00,10.00,0.00,10.00\n",
        )
    );
    let ctbala18_invalid_currency = ctbala18_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", "-",
    );
    assert!(!ctbala18_invalid_currency.status.success());
    assert!(
        String::from_utf8_lossy(&ctbala18_invalid_currency.stderr)
            .contains("currency must be MN or US")
    );
    let unselected_journal = dir.join("ctbala18-unselected-pending.csv");
    let mut unselected_journal_data = String::from_utf8(journal_input.clone()).unwrap();
    unselected_journal_data.push_str("2024-02-03,01,000099,MN,301,D,1.00\n");
    fs::write(&unselected_journal, unselected_journal_data).unwrap();
    let unselected_pending = ctbala18_report(
        &periods,
        &states,
        &unselected_journal,
        &accounts,
        &rates,
        "2024-02",
        "101",
        "201",
        "MN",
    );
    assert!(!unselected_pending.status.success());
    assert!(unselected_pending.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&unselected_pending.stderr)
            .contains("missing status for voucher 01/000099")
    );
    let ctbala18_data = dir.join("ctbala18.csv");
    let ctbala18_pdf = dir.join("ctbala18.pdf");
    fs::write(&ctbala18_data, &ctbala18_mn_csv).unwrap();
    let ctbala18_render = compile_ocho_report(&ctbala18_data, "2024-02", "MN", &ctbala18_pdf);
    assert!(
        ctbala18_render.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala18_render.stderr)
    );
    let ctbala18_text = pdf_text(&ctbala18_pdf);
    for expected in [
        "Balance de comprobación a 8 dígitos",
        "Período consolidado: 2024-02 · Moneda: MN",
        "Cuenta principal: 10",
        "Cuenta principal: 20",
        "140.00",
        "100.00",
        "la paridad de cálculos y presentación con CONCAR no está verificada",
    ] {
        assert!(
            ctbala18_text.contains(expected),
            "missing {expected:?} in {ctbala18_text}"
        );
    }
    let group_10 = ctbala18_text.find("Cuenta principal: 10").unwrap();
    let account_101 = ctbala18_text.find("101").unwrap();
    let cash = ctbala18_text.find("Cash").unwrap();
    let group_20 = ctbala18_text.find("Cuenta principal: 20").unwrap();
    let account_201 = ctbala18_text.find("201").unwrap();
    let liability = ctbala18_text.find("Liability").unwrap();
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
    let eight_with_centers = balance_ocho_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        "101",
        "201",
        "MN",
        Some(&centers),
        None,
    );
    assert!(eight_with_centers.status.success());
    assert_eq!(
        String::from_utf8(eight_with_centers.stdout).unwrap(),
        eight_csv
    );
    let annexes = dir.join("annexes.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&annexes, "type,code,name,reference,ruc,currency,status\n").unwrap();
    fs::write(&document_types, "table,code,name,side\n").unwrap();
    let eight_with_references = balance_ocho_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        "101",
        "201",
        "MN",
        None,
        Some((&annexes, &document_types)),
    );
    assert!(
        eight_with_references.status.success(),
        "{}",
        String::from_utf8_lossy(&eight_with_references.stderr)
    );
    assert_eq!(
        String::from_utf8(eight_with_references.stdout).unwrap(),
        eight_csv
    );
    let unsupported_eight_currency = balance_ocho_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", "-", None, None,
    );
    assert!(!unsupported_eight_currency.status.success());
    assert!(
        String::from_utf8_lossy(&unsupported_eight_currency.stderr)
            .contains("currency must be MN or US")
    );
    let sumas_without_order = sumas_saldos_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-03",
        "MN",
        "N",
        "registral",
        None,
        None,
    );
    assert!(
        sumas_without_order.status.success(),
        "{}",
        String::from_utf8_lossy(&sumas_without_order.stderr)
    );
    let sumas_without_order_csv = String::from_utf8(sumas_without_order.stdout).unwrap();
    assert_eq!(
        sumas_without_order_csv,
        concat!(
            "account,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format,currency,debit,credit,debit_balance,credit_balance\n",
            "101,Cash,A,10,,,,MN,140.00,25.00,115.00,0.00\n",
            "201,Liability,P,20,,,,MN,0.00,100.00,0.00,100.00\n",
            "301,Sales,G,,11,13,12,MN,25.00,40.00,0.00,15.00\n",
        )
    );
    let sumas_with_order = sumas_saldos_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-03",
        "MN",
        "S",
        "registral",
        None,
        None,
    );
    assert!(
        sumas_with_order.status.success(),
        "{}",
        String::from_utf8_lossy(&sumas_with_order.stderr)
    );
    let sumas_with_order_csv = String::from_utf8(sumas_with_order.stdout).unwrap();
    assert!(sumas_with_order_csv.starts_with(&sumas_without_order_csv));
    assert!(sumas_with_order_csv.contains("401,Order debit,O,,,,,MN,5.00,0.00,5.00,0.00\n"));
    assert!(sumas_with_order_csv.contains("402,Order credit,O,,,,,MN,0.00,5.00,0.00,5.00\n"));
    let sumas_summary = sumas_saldos_report(
        &periods, &states, &journal, &accounts, &rates, "2024-03", "MN", "S", "2", None, None,
    );
    assert!(
        sumas_summary.status.success(),
        "{}",
        String::from_utf8_lossy(&sumas_summary.stderr)
    );
    let sumas_summary_csv = String::from_utf8(sumas_summary.stdout).unwrap();
    assert_eq!(
        sumas_summary_csv,
        concat!(
            "account,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format,currency,debit,credit,debit_balance,credit_balance\n",
            "10,Current assets,X,BS10,,,,MN,140.00,25.00,115.00,0.00\n",
            "20,Liabilities,X,BS20,,,,MN,0.00,100.00,0.00,100.00\n",
            "30,Results,X,,FN30,NA30,C30,MN,25.00,40.00,0.00,15.00\n",
            "40,Order accounts,X,,,,,MN,5.00,5.00,0.00,0.00\n",
        )
    );
    let sumas_summary_without_order = sumas_saldos_report(
        &periods, &states, &journal, &accounts, &rates, "2024-03", "MN", "N", "2", None, None,
    );
    assert!(
        sumas_summary_without_order.status.success(),
        "{}",
        String::from_utf8_lossy(&sumas_summary_without_order.stderr)
    );
    let sumas_summary_without_order_csv =
        String::from_utf8(sumas_summary_without_order.stdout).unwrap();
    assert!(sumas_summary_without_order_csv.starts_with(
        "account,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format,currency,debit,credit,debit_balance,credit_balance\n10,Current assets,X,BS10,,,,MN,140.00,25.00,115.00,0.00\n20,Liabilities,X,BS20,,,,MN,0.00,100.00,0.00,100.00\n30,Results,X,,FN30,NA30,C30,MN,25.00,40.00,0.00,15.00\n"
    ));
    assert!(!sumas_summary_without_order_csv.contains("40,Order accounts"));
    let sumas_with_centers = sumas_saldos_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-03",
        "MN",
        "N",
        "registral",
        Some(&centers),
        None,
    );
    assert!(sumas_with_centers.status.success());
    assert_eq!(
        String::from_utf8(sumas_with_centers.stdout).unwrap(),
        sumas_without_order_csv
    );
    let invalid_order_option = sumas_saldos_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-03",
        "MN",
        "X",
        "registral",
        None,
        None,
    );
    assert!(!invalid_order_option.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_order_option.stderr)
            .contains("include-order must be S or N")
    );
    let invalid_summary_level = sumas_saldos_report(
        &periods, &states, &journal, &accounts, &rates, "2024-03", "MN", "N", "5", None, None,
    );
    assert!(!invalid_summary_level.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_summary_level.stderr)
            .contains("level must be registral, 2, 3, or 4")
    );
    let currencies = balance_monedas_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", false, None, None,
    );
    assert!(
        currencies.status.success(),
        "{}",
        String::from_utf8_lossy(&currencies.stderr)
    );
    let currencies_csv = String::from_utf8(currencies.stdout).unwrap();
    assert_eq!(
        currencies_csv,
        concat!(
            "account,name,type,mn_debit,mn_credit,mn_debit_balance,mn_credit_balance,us_debit,us_credit,us_debit_balance,us_credit_balance\n",
            "101,Cash,A,140.00,0.00,140.00,0.00,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,0.00,100.00,0.00,100.00,0.00,10.00,0.00,10.00\n",
            "301,Sales,G,0.00,40.00,0.00,40.00,0.00,0.00,0.00,0.00\n",
        )
    );
    let currencies_with_exchange_rate = balance_monedas_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", true, None, None,
    );
    assert!(
        currencies_with_exchange_rate.status.success(),
        "{}",
        String::from_utf8_lossy(&currencies_with_exchange_rate.stderr)
    );
    let currencies_with_exchange_rate_csv =
        String::from_utf8(currencies_with_exchange_rate.stdout).unwrap();
    let expected_currencies_with_exchange_rate = concat!(
        "account,name,type,mn_debit,mn_credit,mn_debit_balance,mn_credit_balance,us_debit,us_credit,us_debit_balance,us_credit_balance,exchange_rate\n",
        "101,Cash,A,140.00,0.00,140.00,0.00,10.00,0.00,10.00,0.00,14.0000\n",
        "201,Liability,P,0.00,100.00,0.00,100.00,0.00,10.00,0.00,10.00,10.0000\n",
        "301,Sales,G,0.00,40.00,0.00,40.00,0.00,0.00,0.00,0.00,\n",
    );
    assert_eq!(
        currencies_with_exchange_rate_csv,
        expected_currencies_with_exchange_rate
    );
    let ctbala09_range = ctbala09_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "201", false,
    );
    assert!(
        ctbala09_range.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala09_range.stderr)
    );
    assert_eq!(
        String::from_utf8(ctbala09_range.stdout).unwrap(),
        concat!(
            "account,name,type,mn_debit,mn_credit,mn_debit_balance,mn_credit_balance,us_debit,us_credit,us_debit_balance,us_credit_balance\n",
            "101,Cash,A,140.00,0.00,140.00,0.00,10.00,0.00,10.00,0.00\n",
            "201,Liability,P,0.00,100.00,0.00,100.00,0.00,10.00,0.00,10.00\n",
        )
    );
    let ctbala09_with_rate = ctbala09_report(
        &periods, &states, &journal, &accounts, &rates, "2024-02", "101", "301", true,
    );
    assert!(
        ctbala09_with_rate.status.success(),
        "{}",
        String::from_utf8_lossy(&ctbala09_with_rate.stderr)
    );
    let ctbala09_csv = String::from_utf8(ctbala09_with_rate.stdout).unwrap();
    assert_eq!(ctbala09_csv, expected_currencies_with_exchange_rate);
    assert_eq!(fs::read(&periods).unwrap(), period_input);
    assert_eq!(fs::read(&states).unwrap(), state_input);
    assert_eq!(fs::read(&journal).unwrap(), journal_input);
    assert_eq!(fs::read(&accounts).unwrap(), account_input);
    assert_eq!(fs::read(&rates).unwrap(), rate_input);
    let ctbala09_data = dir.join("ctbala09.csv");
    let one_line_pdf = dir.join("ctbala09-one-line.pdf");
    let two_line_pdf = dir.join("ctbala09-two-line.pdf");
    fs::write(&ctbala09_data, &ctbala09_csv).unwrap();
    for (spacing, pdf) in [("1", &one_line_pdf), ("2", &two_line_pdf)] {
        let rendered = compile_monedas_report_with_spacing(&ctbala09_data, "2024-02", spacing, pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        let text = pdf_text(pdf);
        for expected in [
            "Saldos en dólares y moneda nacional",
            "Período consolidado: 2024-02",
            &format!("Espaciado: {spacing}"),
            "Cash",
            "Liability",
            "Sales",
            "14.0000",
            "la paridad de cálculos y presentación con CONCAR no está verificada",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }
        assert!(text.find("Cash").unwrap() < text.find("Liability").unwrap());
        assert!(text.find("Liability").unwrap() < text.find("Sales").unwrap());
    }
    assert!(
        pdf_word_y(&two_line_pdf, "Liability") > pdf_word_y(&one_line_pdf, "Liability"),
        "two-line spacing did not increase the rendered row position"
    );
    let invalid_spacing = compile_monedas_report_with_spacing(
        &ctbala09_data,
        "2024-02",
        "3",
        &dir.join("ctbala09-invalid-spacing.pdf"),
    );
    assert!(!invalid_spacing.status.success());
    assert!(String::from_utf8_lossy(&invalid_spacing.stderr).contains("expected 1 or 2 lines"));
    let currencies_with_centers = balance_monedas_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        false,
        None,
        Some(&centers),
    );
    assert!(currencies_with_centers.status.success());
    assert_eq!(
        String::from_utf8(currencies_with_centers.stdout).unwrap(),
        currencies_csv
    );
    let filtered_currencies = balance_monedas_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        false,
        Some(("101", "101")),
        None,
    );
    assert!(filtered_currencies.status.success());
    assert_eq!(
        String::from_utf8(filtered_currencies.stdout).unwrap(),
        concat!(
            "account,name,type,mn_debit,mn_credit,mn_debit_balance,mn_credit_balance,us_debit,us_credit,us_debit_balance,us_credit_balance\n",
            "101,Cash,A,140.00,0.00,140.00,0.00,10.00,0.00,10.00,0.00\n",
        )
    );
    let empty_currencies = balance_monedas_report(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        "2024-02",
        false,
        Some(("999", "999")),
        None,
    );
    assert!(empty_currencies.status.success());
    let empty_currencies_csv = String::from_utf8(empty_currencies.stdout).unwrap();
    assert_eq!(
        empty_currencies_csv,
        "account,name,type,mn_debit,mn_credit,mn_debit_balance,mn_credit_balance,us_debit,us_credit,us_debit_balance,us_credit_balance\n"
    );
    let extra_arguments = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["balance-comprobacion", "monedas"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg("2024-02")
        .args(["101", "201", "-", "extra"])
        .output()
        .unwrap();
    assert!(!extra_arguments.status.success());
    assert!(
        String::from_utf8_lossy(&extra_arguments.stderr)
            .contains("balance reference catalogs require --references")
    );
    if available("typst", &["--version"]) {
        let data = dir.join("balance-monedas.csv");
        let pdf = dir.join("balance-monedas.pdf");
        fs::write(&data, currencies_csv.as_bytes()).unwrap();
        let rendered = compile_monedas_report(&data, "2024-02", &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&pdf);
            for expected in [
                "Saldos en dólares y moneda nacional",
                "Período consolidado: 2024-02",
                "Saldo MN debe",
                "Saldo US haber",
                "Cash",
                "Liability",
                "140.00",
                "100.00",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
            let empty_data = dir.join("balance-monedas-empty.csv");
            let header = empty_currencies_csv.lines().next().unwrap();
            fs::write(&empty_data, header).unwrap();
            let empty_pdf = dir.join("balance-monedas-empty.pdf");
            let empty_render = compile_monedas_report(&empty_data, "2024-02", &empty_pdf);
            assert!(
                empty_render.status.success(),
                "{}",
                String::from_utf8_lossy(&empty_render.stderr)
            );
            assert!(pdf_text(&empty_pdf).contains("No hay movimientos"));
        }
        let rate_data = dir.join("balance-monedas-rate.csv");
        let rate_pdf = dir.join("balance-monedas-rate.pdf");
        fs::write(&rate_data, currencies_with_exchange_rate_csv.as_bytes()).unwrap();
        let rate_render = compile_monedas_report(&rate_data, "2024-02", &rate_pdf);
        assert!(
            rate_render.status.success(),
            "{}",
            String::from_utf8_lossy(&rate_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&rate_pdf)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            assert!(text.contains("Tipo de cambio"));
            assert!(text.contains("14.0000"));
        }
        let eight_data = dir.join("balance-ocho.csv");
        fs::write(&eight_data, eight_csv.as_bytes()).unwrap();
        let eight_pdf = dir.join("balance-ocho.pdf");
        let eight_render = compile_ocho_report(&eight_data, "2024-02", "MN", &eight_pdf);
        assert!(
            eight_render.status.success(),
            "{}",
            String::from_utf8_lossy(&eight_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&eight_pdf);
            for expected in [
                "Balance de comprobación a 8 dígitos",
                "Período consolidado: 2024-02",
                "Moneda: MN",
                "Cuenta principal: 10",
                "Cuenta principal: 20",
                "101",
                "201",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
        let sumas_data = dir.join("sumas-saldos.csv");
        fs::write(&sumas_data, sumas_with_order_csv.as_bytes()).unwrap();
        let sumas_pdf = dir.join("sumas-saldos.pdf");
        let sumas_render = compile_sumas_saldos_report(
            &sumas_data,
            "2024-03",
            "MN",
            "S",
            "registral",
            "132",
            &sumas_pdf,
        );
        assert!(
            sumas_render.status.success(),
            "{}",
            String::from_utf8_lossy(&sumas_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&sumas_pdf);
            for expected in [
                "Sumas y saldos",
                "Cuenta registral",
                "Cuentas de orden: incluidas",
                "Formato: 132 columnas",
                "Balance",
                "Función",
                "Naturaleza",
                "Order debit",
                "401",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
        let summary_data = dir.join("sumas-saldos-summary.csv");
        fs::write(&summary_data, sumas_summary_csv.as_bytes()).unwrap();
        let summary_pdf = dir.join("sumas-saldos-summary.pdf");
        let summary_render = compile_sumas_saldos_report(
            &summary_data,
            "2024-03",
            "MN",
            "S",
            "2",
            "132",
            &summary_pdf,
        );
        assert!(
            summary_render.status.success(),
            "{}",
            String::from_utf8_lossy(&summary_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&summary_pdf);
            for expected in [
                "Nivel 2 dígitos",
                "Current assets",
                "Order accounts",
                "140.00",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
        let narrow_pdf = dir.join("sumas-saldos-80.pdf");
        let narrow_render = compile_sumas_saldos_report(
            &sumas_data,
            "2024-03",
            "MN",
            "S",
            "registral",
            "80",
            &narrow_pdf,
        );
        assert!(
            narrow_render.status.success(),
            "{}",
            String::from_utf8_lossy(&narrow_render.stderr)
        );
        if available("pdftotext", &["-v"]) {
            let text = pdf_text(&narrow_pdf);
            for expected in [
                "Formato: 80 columnas",
                "Movimiento y saldos",
                "Asignación de formatos",
                "Order debit",
                "401",
                "Balance",
                "Función",
                "Naturaleza",
                "Costo",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
        let invalid_form_pdf = dir.join("sumas-saldos-invalid-form.pdf");
        let invalid_form = compile_sumas_saldos_report(
            &sumas_data,
            "2024-03",
            "MN",
            "S",
            "registral",
            "100",
            &invalid_form_pdf,
        );
        assert!(!invalid_form.status.success());
    }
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
    let orphan_period_data = format!(
        "{}2024-04,P,,,,,\n",
        String::from_utf8(period_input).unwrap()
    );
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
    assert!(
        String::from_utf8_lossy(&orphan.stderr).contains("pending voucher 01/000003"),
        "{}",
        String::from_utf8_lossy(&orphan.stderr)
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sumas_saldos_aggregates_three_and_four_digit_titles() {
    let root = temp_dir("contable-sumas-levels");

    for (level, debit_title, debit_detail, credit_title, credit_detail) in [
        ("3", "123", "1234", "456", "4567"),
        ("4", "1234", "12341", "4567", "45671"),
    ] {
        let dir = root.join(level);
        fs::create_dir(&dir).unwrap();
        let periods = dir.join("periods.csv");
        let states = dir.join("states.csv");
        let journal = dir.join("journal.csv");
        let accounts = dir.join("accounts.csv");
        let rates = dir.join("rates.csv");
        fs::write(&periods, "month,status\n").unwrap();
        fs::write(
            &states,
            "date,subjournal,voucher,status,finalized_hash\n2024-01-02,01,000001,P,\n",
        )
        .unwrap();
        fs::write(
            &journal,
            format!(
                "date,subjournal,voucher,currency,account,side,amount\n2024-01-02,01,000001,MN,{debit_detail},D,50.00\n2024-01-02,01,000001,MN,{credit_detail},H,50.00\n"
            ),
        )
        .unwrap();
        fs::write(
            &accounts,
            format!(
                "code,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format\n{debit_title},Assets,X,BS,,,\n{debit_detail},Cash,A,,,,\n{credit_title},Revenue,X,,FN,,\n{credit_detail},Sales,G,,,,\n"
            ),
        )
        .unwrap();
        fs::write(&rates, "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n").unwrap();

        let finalized = finalize(&periods, &states, &journal, &accounts, "01", "000001");
        assert!(
            finalized.status.success(),
            "level {level}: {}",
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
            .arg("2024-01")
            .output()
            .unwrap();
        assert!(
            preview.status.success(),
            "level {level}: {}",
            String::from_utf8_lossy(&preview.stderr)
        );
        fs::write(&periods, preview.stdout).unwrap();

        let report = sumas_saldos_report(
            &periods, &states, &journal, &accounts, &rates, "2024-01", "MN", "N", level, None, None,
        );
        assert!(
            report.status.success(),
            "level {level}: {}",
            String::from_utf8_lossy(&report.stderr)
        );
        let expected = format!(
            "account,name,type,balance_sheet_format,income_function_format,income_nature_format,cost_format,currency,debit,credit,debit_balance,credit_balance\n{debit_title},Assets,X,BS,,,,MN,50.00,0.00,50.00,0.00\n{credit_title},Revenue,X,,FN,,,MN,0.00,50.00,0.00,50.00\n"
        );
        assert_eq!(String::from_utf8(report.stdout).unwrap(), expected);
    }

    fs::remove_dir_all(root).unwrap();
}
