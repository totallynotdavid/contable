use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "contable-balance-general-analysis-{}-{counter}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create {}: {error}", path.display()),
        }
    }
}

fn emit(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    table: Option<&str>,
    include_acm: &str,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .arg("ctbala14")
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args([month, currency]);
    if let Some(table) = table {
        command.arg(table);
    }
    command.arg(include_acm).output().unwrap()
}

fn compile_report(
    data: &Path,
    month: &str,
    table: &str,
    include_acm: &str,
    company: &str,
    company_extended: &str,
    use_extended_company: &str,
    pdf: &Path,
) -> String {
    let rendered = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("include-acm={include_acm}"))
        .arg("--input")
        .arg(format!("company={company}"))
        .arg("--input")
        .arg(format!("company_extended={company_extended}"))
        .arg("--input")
        .arg(format!("use_extended_company={use_extended_company}"))
        .arg(format!(
            "{}/reports/balance-general-analisis.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap();
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );

    let extracted = Command::new("pdftotext")
        .arg("-layout")
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(
        extracted.status.success(),
        "{}",
        String::from_utf8_lossy(&extracted.stderr)
    );
    String::from_utf8(extracted.stdout).unwrap()
}

#[test]
fn ctbala14_defaults_to_table_10_and_reports_opening_movement_and_acm() {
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
            "code,name,type,balance_sheet_format,alternate_balance_sheet_format,inflation_adjustment\n",
            "101,Caja,A,1101,2001,N\n",
            "102,Activo ACM,A,1101,2001,S\n",
            "201,Capital,P,2100,2002,N\n",
            "202,Pasivo ACM,P,2100,2002,S\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-01,00,000001,MN,101,D,100.00\n",
            "2024-01-01,00,000001,MN,201,H,100.00\n",
            "2024-01-01,00,000001,US,101,D,10.00\n",
            "2024-01-01,00,000001,US,201,H,10.00\n",
            "2024-01-15,01,000002,MN,101,D,20.00\n",
            "2024-01-15,01,000002,MN,201,H,20.00\n",
            "2024-01-15,01,000002,US,101,D,2.00\n",
            "2024-01-15,01,000002,US,201,H,2.00\n",
            "2024-01-20,01,000003,MN,102,D,50.00\n",
            "2024-01-20,01,000003,MN,202,H,50.00\n",
            "2024-01-20,01,000003,US,102,D,5.00\n",
            "2024-01-20,01,000003,US,202,H,5.00\n",
            "2024-02-10,01,000004,MN,101,H,5.00\n",
            "2024-02-10,01,000004,MN,201,D,5.00\n",
            "2024-02-10,01,000004,US,101,H,0.50\n",
            "2024-02-10,01,000004,US,201,D,0.50\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-01,00,000001,P,\n",
            "2024-01-15,01,000002,P,\n",
            "2024-01-20,01,000003,P,\n",
            "2024-02-10,01,000004,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &rates,
        "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n",
    )
    .unwrap();
    fs::write(
        &formats,
        concat!(
            "table,code,name\n",
            "10,1101,Activo corriente\n",
            "10,2100,Patrimonio\n",
            "20,2001,Activos\n",
            "20,2002,Patrimonio neto\n",
        ),
    )
    .unwrap();

    for (subjournal, voucher) in [
        ("00", "000001"),
        ("01", "000002"),
        ("01", "000003"),
        ("01", "000004"),
    ] {
        let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["comprobantes", "finalizar"])
            .arg(&periods)
            .arg(&states)
            .arg(&journal)
            .arg(&accounts)
            .args([subjournal, voucher])
            .output()
            .unwrap();
        assert!(
            finalized.status.success(),
            "{}",
            String::from_utf8_lossy(&finalized.stderr)
        );
        fs::write(&states, finalized.stdout).unwrap();
    }

    for month in ["2024-01", "2024-02"] {
        let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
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
            consolidated.status.success(),
            "{}",
            String::from_utf8_lossy(&consolidated.stderr)
        );
        fs::write(&periods, consolidated.stdout).unwrap();
    }

    let input_paths = [&periods, &states, &journal, &accounts, &rates, &formats];
    let snapshots: Vec<_> = input_paths
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect();

    let january = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-01", "MN", None, "N",
    );
    assert!(
        january.status.success(),
        "{}",
        String::from_utf8_lossy(&january.stderr)
    );
    let january_csv = String::from_utf8(january.stdout).unwrap();
    assert_eq!(
        january_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,previous_debit_balance,previous_credit_balance,month_debit,month_credit,current_debit_balance,current_credit_balance\n",
            "10,1101,Activo corriente,101,Caja,A,MN,100.00,0.00,20.00,0.00,120.00,0.00\n",
            "10,2100,Patrimonio,201,Capital,P,MN,0.00,100.00,0.00,20.00,0.00,120.00\n",
        )
    );

    let january_acm = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-01", "MN", None, "S",
    );
    assert!(
        january_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&january_acm.stderr)
    );
    let january_acm_csv = String::from_utf8(january_acm.stdout).unwrap();
    assert!(january_acm_csv.contains("102,Activo ACM,A,MN,0.00,0.00,50.00,0.00,50.00,0.00"));
    assert!(january_acm_csv.contains("202,Pasivo ACM,P,MN,0.00,0.00,0.00,50.00,0.00,50.00"));

    let february = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("20"),
        "N",
    );

    let february_us = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "US",
        Some("20"),
        "N",
    );
    assert!(
        february_us.status.success(),
        "{}",
        String::from_utf8_lossy(&february_us.stderr)
    );
    assert_eq!(
        String::from_utf8(february_us.stdout).unwrap(),
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,previous_debit_balance,previous_credit_balance,month_debit,month_credit,current_debit_balance,current_credit_balance\n",
            "20,2001,Activos,101,Caja,A,US,12.00,0.00,0.00,0.50,11.50,0.00\n",
            "20,2002,Patrimonio neto,201,Capital,P,US,0.00,12.00,0.50,0.00,0.00,11.50\n",
        )
    );
    assert!(
        february.status.success(),
        "{}",
        String::from_utf8_lossy(&february.stderr)
    );
    let february_csv = String::from_utf8(february.stdout).unwrap();
    assert_eq!(
        february_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,previous_debit_balance,previous_credit_balance,month_debit,month_credit,current_debit_balance,current_credit_balance\n",
            "20,2001,Activos,101,Caja,A,MN,120.00,0.00,0.00,5.00,115.00,0.00\n",
            "20,2002,Patrimonio neto,201,Capital,P,MN,0.00,120.00,5.00,0.00,0.00,115.00\n",
        )
    );

    let report_csv = dir.join("balance-general-analysis.csv");
    fs::write(&report_csv, &february_csv).unwrap();
    let standard_text = compile_report(
        &report_csv,
        "2024-02",
        "20",
        "N",
        "Empresa Corta S.A.C.",
        "Empresa Completa Sociedad Anónima Cerrada",
        "N",
        &dir.join("standard.pdf"),
    );
    for expected in [
        "Empresa Corta S.A.C.",
        "Análisis del balance general",
        "2024-02",
        "Tabla 20 (alternativo)",
        "Cuentas ACM: excluidas",
        "Caja",
        "120.00",
        "5.00",
        "115.00",
        "Paridad parcial",
    ] {
        assert!(
            standard_text.contains(expected),
            "missing {expected:?} in {standard_text}"
        );
    }
    assert!(
        standard_text.find("Caja").unwrap() < standard_text.find("Capital").unwrap(),
        "rendered account order changed: {standard_text}"
    );

    let extended_text = compile_report(
        &report_csv,
        "2024-02",
        "20",
        "N",
        "Empresa Corta S.A.C.",
        "Empresa Completa Sociedad Anónima Cerrada",
        "S",
        &dir.join("extended.pdf"),
    );
    assert!(extended_text.contains("Empresa Completa Sociedad Anónima Cerrada"));

    let inconsistent_journal = dir.join("inconsistent-journal.csv");
    let mut invalid_data = fs::read_to_string(&journal).unwrap();
    invalid_data.push_str("2024-02-10,01,000002,MN,101,D,1.00\n");
    fs::write(&inconsistent_journal, invalid_data).unwrap();
    let invalid = emit(
        &periods,
        &states,
        &inconsistent_journal,
        &accounts,
        &rates,
        &formats,
        "2024-01",
        "MN",
        None,
        "N",
    );
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());

    for (path, expected) in input_paths.iter().zip(snapshots) {
        assert_eq!(
            fs::read(path).unwrap(),
            expected,
            "{} changed",
            path.display()
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
