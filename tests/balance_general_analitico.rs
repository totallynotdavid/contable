use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    let root = std::env::temp_dir();
    for _ in 0..100 {
        let id = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!(
            "contable-balance-general-analitico-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique analytic balance test directory");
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
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctbala34"])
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
    command.output().unwrap()
}

fn compile_report(
    data: &Path,
    month: &str,
    currency: &str,
    table: &str,
    company: &str,
    company_extended: &str,
    use_extended_company: &str,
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
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("company={company}"))
        .arg("--input")
        .arg(format!("company_extended={company_extended}"))
        .arg("--input")
        .arg(format!("use_extended_company={use_extended_company}"))
        .arg(format!(
            "{}/reports/balance-general-analitico.typ",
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
fn ctbala34_route_joins_accumulated_balances_and_renders_company_name_option() {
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
            "102,Bancos,A,,9999\n",
            "201,Proveedores,P,2100,2002\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-02,00,000001,MN,101,D,90.00\n",
            "2024-01-02,00,000001,MN,102,D,10.00\n",
            "2024-01-02,00,000001,MN,201,H,100.00\n",
            "2024-01-02,00,000001,US,101,D,90.00\n",
            "2024-01-02,00,000001,US,102,D,10.00\n",
            "2024-01-02,00,000001,US,201,H,100.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        "date,subjournal,voucher,status,finalized_hash\n2024-01-02,00,000001,P,\n",
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n").unwrap();
    fs::write(
        &formats,
        concat!(
            "table,code,name\n",
            "10,1101,Activo corriente\n",
            "10,2100,Pasivo corriente\n",
            "20,2001,Activos\n",
            "20,2002,Obligaciones\n",
        ),
    )
    .unwrap();

    let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["comprobantes", "finalizar"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .args(["00", "000001"])
        .output()
        .unwrap();
    assert!(
        finalized.status.success(),
        "{}",
        String::from_utf8_lossy(&finalized.stderr)
    );
    fs::write(&states, finalized.stdout).unwrap();
    let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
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
        consolidated.status.success(),
        "{}",
        String::from_utf8_lossy(&consolidated.stderr)
    );
    fs::write(&periods, consolidated.stdout).unwrap();

    let source_files = [&periods, &states, &journal, &accounts, &rates, &formats];
    let source_snapshots = source_files
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let standard = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-01",
        "MN",
        Some("10"),
    );
    assert!(
        standard.status.success(),
        "{}",
        String::from_utf8_lossy(&standard.stderr)
    );
    let standard_csv = String::from_utf8(standard.stdout).unwrap();
    assert_eq!(
        standard_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,debit_balance,credit_balance\n",
            "10,1101,Activo corriente,101,Caja,A,MN,90.00,0.00\n",
            "10,2100,Pasivo corriente,201,Proveedores,P,MN,0.00,100.00\n",
        )
    );

    let default_table = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-01", "MN", None,
    );
    assert!(
        default_table.status.success(),
        "{}",
        String::from_utf8_lossy(&default_table.stderr)
    );
    assert_eq!(
        String::from_utf8(default_table.stdout).unwrap(),
        standard_csv
    );

    let alternate = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-01",
        "US",
        Some("20"),
    );
    assert!(
        alternate.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate.stderr)
    );
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert_eq!(
        alternate_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,debit_balance,credit_balance\n",
            "20,2001,Activos,101,Caja,A,US,90.00,0.00\n",
            "20,2002,Obligaciones,201,Proveedores,P,US,0.00,100.00\n",
        )
    );
    assert!(!alternate_csv.contains("Bancos"));

    let standard_csv_path = dir.join("balance-general-10-mn.csv");
    fs::write(&standard_csv_path, &standard_csv).unwrap();
    let standard_pdf = dir.join("balance-general-10-mn.pdf");
    let rendered = compile_report(
        &standard_csv_path,
        "2024-01",
        "MN",
        "10",
        "Empresa Corta SAC",
        "Empresa Legal Extendida Sociedad Anónima Cerrada",
        "N",
        &standard_pdf,
    );
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let standard_text = pdf_text(&standard_pdf);
    for expected in [
        "Balance general analítico",
        "2024-01",
        "Moneda: MN",
        "Tabla 10 (estándar)",
        "Empresa Corta SAC",
        "Activo corriente",
        "Caja",
        "90.00",
        "Proveedores",
        "100.00",
        "Paridad parcial:",
    ] {
        assert!(
            standard_text.contains(expected),
            "missing {expected:?} in {standard_text}"
        );
    }
    assert!(!standard_text.contains("Empresa Legal Extendida"));

    let extended_pdf = dir.join("balance-general-10-mn-extended.pdf");
    let rendered = compile_report(
        &standard_csv_path,
        "2024-01",
        "MN",
        "10",
        "Empresa Corta SAC",
        "Empresa Legal Extendida Sociedad Anónima Cerrada",
        "S",
        &extended_pdf,
    );
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let extended_text = pdf_text(&extended_pdf);
    assert!(extended_text.contains("Empresa Legal Extendida"));
    assert!(!extended_text.contains("Empresa Corta SAC"));
    assert!(extended_text.contains("Paridad parcial:"));

    let alternate_csv_path = dir.join("balance-general-20-us.csv");
    fs::write(&alternate_csv_path, &alternate_csv).unwrap();
    let alternate_pdf = dir.join("balance-general-20-us.pdf");
    let rendered = compile_report(
        &alternate_csv_path,
        "2024-01",
        "US",
        "20",
        "Empresa Corta SAC",
        "Empresa Legal Extendida Sociedad Anónima Cerrada",
        "N",
        &alternate_pdf,
    );
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let alternate_text = pdf_text(&alternate_pdf);
    for expected in [
        "Moneda: US",
        "Tabla 20 (alternativo)",
        "Activos",
        "Obligaciones",
        "Caja",
        "90.00",
        "Proveedores",
        "100.00",
        "Paridad parcial:",
    ] {
        assert!(
            alternate_text.contains(expected),
            "missing {expected:?} in {alternate_text}"
        );
    }
    assert!(alternate_text.find("Activos").unwrap() < alternate_text.find("Obligaciones").unwrap());

    let invalid_journal = dir.join("invalid-journal.csv");
    let mut invalid_data = fs::read(&journal).unwrap();
    invalid_data.extend_from_slice(
        b"2024-02-01,01,000002,MN,101,D,1.00\n2024-02-02,01,000002,MN,101,H,1.00\n",
    );
    fs::write(&invalid_journal, invalid_data).unwrap();
    let rejected = emit(
        &periods,
        &states,
        &invalid_journal,
        &accounts,
        &rates,
        &formats,
        "2024-01",
        "MN",
        Some("10"),
    );
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("voucher has different dates"));

    for (path, expected) in source_files.iter().zip(source_snapshots) {
        assert_eq!(
            fs::read(path).unwrap(),
            expected,
            "{} changed",
            path.display()
        );
    }
    fs::remove_dir_all(&dir).unwrap();
}
