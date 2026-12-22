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
        let path = root.join(format!(
            "contable-balance-general-comparativo-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique comparative balance test directory");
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
        .args([subjournal, voucher])
        .output()
        .unwrap()
}

fn consolidate(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["consolidacion", "previo"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(month)
        .output()
        .unwrap()
}

#[allow(clippy::too_many_arguments)]
fn emit(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    current: &str,
    previous: &str,
    currency: &str,
    table: &str,
    percentage_mode: Option<&str>,
    third: Option<&str>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctbala27"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args([current, previous, currency, table]);
    if let Some(mode) = percentage_mode {
        command.arg(mode);
    }
    if let Some(third) = third {
        command.args(["--third-period", third]);
    }
    command.output().unwrap()
}

fn compile_report(
    data: &Path,
    pdf: &Path,
    currency: &str,
    table: &str,
    third_month: Option<&str>,
) -> Output {
    let mut command = Command::new("typst");
    command
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .args([
            "--input",
            "current_month=2024-03",
            "--input",
            "previous_month=2024-02",
        ]);
    if let Some(month) = third_month {
        command.arg("--input").arg(format!("third_month={month}"));
    }
    command
        .arg("--input")
        .arg(format!("currency={currency}"))
        .arg("--input")
        .arg(format!("table={table}"))
        .args(["--input", "company=Contable S.A.C."])
        .arg(format!(
            "{}/reports/ctbala27.typ",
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
fn ctbala27_compares_two_or_three_periods_with_explicit_no_percent_mode() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let formats = dir.join("formats.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_sheet_format,alternate_balance_sheet_format\n",
            "101,Caja,A,1101,2001\n",
            "201,Capital,P,2100,2002\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-02,00,000001,MN,101,D,100.00\n",
            "2024-01-02,00,000001,MN,201,H,100.00\n",
            "2024-01-02,00,000001,US,101,D,25.00\n",
            "2024-01-02,00,000001,US,201,H,25.00\n",
            "2024-02-02,01,000002,MN,101,D,30.00\n",
            "2024-02-02,01,000002,MN,201,H,30.00\n",
            "2024-02-02,01,000002,US,101,D,10.00\n",
            "2024-02-02,01,000002,US,201,H,10.00\n",
            "2024-03-02,01,000003,MN,101,H,5.00\n",
            "2024-03-02,01,000003,MN,201,D,5.00\n",
            "2024-03-02,01,000003,US,101,H,2.00\n",
            "2024-03-02,01,000003,US,201,D,2.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-02,00,000001,P,\n",
            "2024-02-02,01,000002,P,\n",
            "2024-03-02,01,000003,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n2024-03-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(
        &formats,
        concat!(
            "table,code,name\n",
            "10,1101,Activo corriente\n",
            "10,2100,Patrimonio\n",
            "20,2001,Activo corriente alternativo\n",
            "20,2002,Patrimonio alternativo\n",
        ),
    )
    .unwrap();

    for (subjournal, voucher) in [("00", "000001"), ("01", "000002"), ("01", "000003")] {
        let output = finalize(&periods, &states, &journal, &accounts, subjournal, voucher);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&states, output.stdout).unwrap();
    }
    for month in ["2024-01", "2024-02", "2024-03"] {
        let output = consolidate(&periods, &states, &journal, &accounts, &rates, month);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(&periods, output.stdout).unwrap();
    }

    let sources = [&periods, &states, &journal, &accounts, &rates, &formats];
    let snapshots = sources
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let two_period = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-03",
        "2024-02",
        "MN",
        "10",
        Some("none"),
        None,
    );
    assert!(
        two_period.status.success(),
        "{}",
        String::from_utf8_lossy(&two_period.stderr)
    );
    let two_period_csv_text = String::from_utf8(two_period.stdout).unwrap();
    assert_eq!(
        two_period_csv_text,
        concat!(
            "parity,format_table,format_code,format_name,account,account_name,type,currency,current_debit_balance,current_credit_balance,previous_debit_balance,previous_credit_balance\n",
            "partial,10,1101,Activo corriente,101,Caja,A,MN,125.00,0.00,130.00,0.00\n",
            "partial,10,2100,Patrimonio,201,Capital,P,MN,0.00,125.00,0.00,130.00\n",
        )
    );

    let three_period = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-03",
        "2024-02",
        "US",
        "20",
        Some("none"),
        Some("2024-01"),
    );
    assert!(
        three_period.status.success(),
        "{}",
        String::from_utf8_lossy(&three_period.stderr)
    );
    let three_period_csv = String::from_utf8(three_period.stdout).unwrap();
    assert_eq!(
        three_period_csv,
        concat!(
            "parity,format_table,format_code,format_name,account,account_name,type,currency,current_debit_balance,current_credit_balance,previous_debit_balance,previous_credit_balance,third_debit_balance,third_credit_balance\n",
            "partial,20,2001,Activo corriente alternativo,101,Caja,A,US,33.00,0.00,35.00,0.00,25.00,0.00\n",
            "partial,20,2002,Patrimonio alternativo,201,Capital,P,US,0.00,33.00,0.00,35.00,0.00,25.00\n",
        )
    );

    let two_period_csv = dir.join("balance-comparativo-dos-periodos.csv");
    let two_period_pdf = dir.join("balance-comparativo-dos-periodos.pdf");
    fs::write(&two_period_csv, two_period_csv_text).unwrap();
    let report = compile_report(&two_period_csv, &two_period_pdf, "MN", "10", None);
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let two_period_rendered = pdf_text(&two_period_pdf);
    for expected in ["Moneda: MN", "Paridad parcial:", "125.00", "130.00"] {
        assert!(
            two_period_rendered.contains(expected),
            "missing {expected:?} in {two_period_rendered}"
        );
    }
    assert!(!two_period_rendered.contains("2024-01"));

    let report_csv = dir.join("balance-comparativo-tres-periodos.csv");
    let report_pdf = dir.join("balance-comparativo-tres-periodos.pdf");
    fs::write(&report_csv, &three_period_csv).unwrap();
    let report = compile_report(&report_csv, &report_pdf, "US", "20", Some("2024-01"));
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let rendered = pdf_text(&report_pdf);
    for expected in [
        "Contable S.A.C.",
        "General anual comparativo",
        "Paridad parcial:",
        "Activo corriente alternativo",
        "Patrimonio alternativo",
        "33.00",
        "35.00",
        "25.00",
    ] {
        assert!(
            rendered.contains(expected),
            "missing {expected:?} in {rendered}"
        );
    }
    assert!(
        rendered.find("Activo corriente alternativo").unwrap()
            < rendered.find("Patrimonio alternativo").unwrap()
    );

    let missing_mode = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-03", "2024-02", "MN", "10",
        None, None,
    );
    assert!(!missing_mode.status.success());
    assert!(String::from_utf8_lossy(&missing_mode.stderr).contains("usage: contable ctbala27"));

    for unsupported in ["base100", "absolute-relative"] {
        let output = emit(
            &periods,
            &states,
            &journal,
            &accounts,
            &rates,
            &formats,
            "2024-03",
            "2024-02",
            "MN",
            "10",
            Some(unsupported),
            None,
        );
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("only the no-percentage comparison is implemented")
        );
    }

    let invalid_journal = dir.join("invalid-journal.csv");
    let mut invalid_data = fs::read(&journal).unwrap();
    invalid_data.extend_from_slice(
        b"2024-04-02,01,000004,MN,101,D,1.00\n2024-04-03,01,000004,MN,101,H,1.00\n",
    );
    fs::write(&invalid_journal, invalid_data).unwrap();
    let rejected = emit(
        &periods,
        &states,
        &invalid_journal,
        &accounts,
        &rates,
        &formats,
        "2024-03",
        "2024-02",
        "MN",
        "10",
        Some("none"),
        None,
    );
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("voucher has different dates"));

    for (path, expected) in sources.iter().zip(snapshots) {
        assert_eq!(
            fs::read(path).unwrap(),
            expected,
            "{} changed",
            path.display()
        );
    }
}
