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
            "contable-balance-general-doce-meses-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
    panic!("could not allocate a unique balance general test directory");
}

fn emit_route(
    module: &str,
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    currency: &str,
    format_table: &str,
    measure: Option<&str>,
    form: &str,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .arg(module)
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args(["2024-02", currency, format_table]);
    if let Some(measure) = measure {
        command.arg(measure);
    }
    command.arg(form).output().unwrap()
}

fn compile_report(
    data: &Path,
    month: &str,
    currency: &str,
    table: &str,
    measure: &str,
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
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("measure={measure}"))
        .arg("--input")
        .arg(format!("form={form}"))
        .arg(format!(
            "{}/reports/balance-general-doce-meses.typ",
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
fn ctbala16_and_ctbala40_routes_report_supported_month_modes() {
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
            "301,Gastos,G,1200,2200\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-01,00,000001,MN,101,D,100.00\n",
            "2024-01-01,00,000001,MN,201,H,100.00\n",
            "2024-01-01,00,000001,US,101,D,100.00\n",
            "2024-01-01,00,000001,US,201,H,100.00\n",
            "2024-01-15,01,000002,MN,101,D,30.00\n",
            "2024-01-15,01,000002,MN,201,H,30.00\n",
            "2024-01-15,01,000002,US,101,D,30.00\n",
            "2024-01-15,01,000002,US,201,H,30.00\n",
            "2024-02-10,01,000003,MN,101,H,5.00\n",
            "2024-02-10,01,000003,MN,201,D,5.00\n",
            "2024-02-10,01,000003,US,101,H,5.00\n",
            "2024-02-10,01,000003,US,201,D,5.00\n",
            "2024-02-15,01,000004,MN,301,D,20.00\n",
            "2024-02-15,01,000004,MN,101,H,20.00\n",
            "2024-02-15,01,000004,US,301,D,20.00\n",
            "2024-02-15,01,000004,US,101,H,20.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-01,00,000001,P,\n",
            "2024-01-15,01,000002,P,\n",
            "2024-02-10,01,000003,P,\n",
            "2024-02-15,01,000004,P,\n",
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
            "20,2001,Activo corriente alternativo\n",
            "20,2002,Patrimonio alternativo\n",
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

    let source_files = [&periods, &states, &journal, &accounts, &rates, &formats];
    let source_snapshots = source_files
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect::<Vec<_>>();

    let balances = emit_route(
        "ctbala16",
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "MN",
        "10",
        Some("S"),
        "80",
    );
    assert!(
        balances.status.success(),
        "{}",
        String::from_utf8_lossy(&balances.stderr)
    );
    let balance_text = String::from_utf8(balances.stdout).unwrap();
    assert_eq!(
        balance_text,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "10,1101,Activo corriente,101,Caja,A,MN,saldo_del_mes,100.00,130.00,105.00\n",
            "10,2100,Patrimonio,201,Capital,P,MN,saldo_del_mes,-100.00,-130.00,-125.00\n",
        )
    );

    let annual_balances = emit_route(
        "ctbala40", &periods, &states, &journal, &accounts, &rates, &formats, "MN", "10", None,
        "80",
    );
    assert!(
        annual_balances.status.success(),
        "{}",
        String::from_utf8_lossy(&annual_balances.stderr)
    );
    let annual_balance_text = String::from_utf8(annual_balances.stdout).unwrap();
    assert_eq!(
        annual_balance_text,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "10,1101,Activo corriente,101,Caja,A,MN,saldo_del_mes,100.00,130.00,105.00\n",
            "10,2100,Patrimonio,201,Capital,P,MN,saldo_del_mes,-100.00,-130.00,-125.00\n",
        )
    );

    let annual_us_balances = emit_route(
        "ctbala40", &periods, &states, &journal, &accounts, &rates, &formats, "US", "10", None,
        "80",
    );
    assert!(
        annual_us_balances.status.success(),
        "{}",
        String::from_utf8_lossy(&annual_us_balances.stderr)
    );
    assert_eq!(
        String::from_utf8(annual_us_balances.stdout).unwrap(),
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "10,1101,Activo corriente,101,Caja,A,US,saldo_del_mes,100.00,130.00,105.00\n",
            "10,2100,Patrimonio,201,Capital,P,US,saldo_del_mes,-100.00,-130.00,-125.00\n",
        )
    );

    let movements = emit_route(
        "ctbala16",
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "US",
        "20",
        Some("M"),
        "132",
    );
    assert!(
        movements.status.success(),
        "{}",
        String::from_utf8_lossy(&movements.stderr)
    );
    let movement_text = String::from_utf8(movements.stdout).unwrap();
    assert_eq!(
        movement_text,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "20,2001,Activo corriente alternativo,101,Caja,A,US,movimiento_mensual,100.00,30.00,-25.00\n",
            "20,2002,Patrimonio alternativo,201,Capital,P,US,movimiento_mensual,-100.00,-30.00,5.00\n",
        )
    );

    let annual_movements = emit_route(
        "ctbala40",
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "US",
        "20",
        Some("M"),
        "132",
    );
    assert!(
        annual_movements.status.success(),
        "{}",
        String::from_utf8_lossy(&annual_movements.stderr)
    );
    let annual_movement_text = String::from_utf8(annual_movements.stdout).unwrap();
    assert_eq!(
        annual_movement_text,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "20,2001,Activo corriente alternativo,101,Caja,A,US,movimiento_mensual,100.00,30.00,-25.00\n",
            "20,2002,Patrimonio alternativo,201,Capital,P,US,movimiento_mensual,-100.00,-30.00,5.00\n",
        )
    );

    let annual_mn_movements = emit_route(
        "ctbala40",
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "MN",
        "20",
        Some("M"),
        "132",
    );
    assert!(
        annual_mn_movements.status.success(),
        "{}",
        String::from_utf8_lossy(&annual_mn_movements.stderr)
    );
    assert_eq!(
        String::from_utf8(annual_mn_movements.stdout).unwrap(),
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance,month_01,month_02\n",
            "20,2001,Activo corriente alternativo,101,Caja,A,MN,movimiento_mensual,100.00,30.00,-25.00\n",
            "20,2002,Patrimonio alternativo,201,Capital,P,MN,movimiento_mensual,-100.00,-30.00,5.00\n",
        )
    );

    let report = dir.join("balance-general.pdf");
    fs::write(dir.join("balance-general.csv"), annual_balance_text).unwrap();
    let output = compile_report(
        &dir.join("balance-general.csv"),
        "2024-02",
        "MN",
        "10",
        "S",
        "80",
        &report,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(report.exists());
    let balance_pdf_text = pdf_text(&report);
    assert!(balance_pdf_text.contains("Balance general hasta doce meses"));
    assert!(balance_pdf_text.contains("Moneda: MN"));
    assert!(balance_pdf_text.contains("Activo corriente"));
    assert!(balance_pdf_text.contains("130.00"));
    assert!(balance_pdf_text.contains("Paridad parcial:"));

    let movement_csv = dir.join("balance-general-movement.csv");
    let movement_pdf = dir.join("balance-general-movement.pdf");
    fs::write(&movement_csv, annual_movement_text).unwrap();
    let output = compile_report(
        &movement_csv,
        "2024-02",
        "US",
        "20",
        "M",
        "132",
        &movement_pdf,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(movement_pdf.exists());
    let movement_pdf_text = pdf_text(&movement_pdf);
    assert!(movement_pdf_text.contains("Moneda: US"));
    assert!(movement_pdf_text.contains("Formato Tabla 20 (alternativo)"));
    assert!(movement_pdf_text.contains("Movimientos netos del mes"));
    assert!(movement_pdf_text.contains("Formulario 132 columnas"));
    assert!(movement_pdf_text.contains("Activo corriente alternativo"));
    assert!(movement_pdf_text.contains("Patrimonio alternativo"));
    assert!(movement_pdf_text.contains("-25.00"));
    assert!(movement_pdf_text.contains("Paridad parcial:"));
    assert!(
        movement_pdf_text
            .find("Activo corriente alternativo")
            .unwrap()
            < movement_pdf_text.find("Patrimonio alternativo").unwrap()
    );

    let invalid_journal = dir.join("invalid-journal.csv");
    let mut invalid_data = fs::read(&journal).unwrap();
    invalid_data.extend_from_slice(
        b"2024-03-02,01,000005,MN,301,D,1.00\n2024-03-03,01,000005,MN,301,H,1.00\n",
    );
    fs::write(&invalid_journal, invalid_data).unwrap();
    let rejected = emit_route(
        "ctbala16",
        &periods,
        &states,
        &invalid_journal,
        &accounts,
        &rates,
        &formats,
        "MN",
        "10",
        Some("S"),
        "80",
    );
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("voucher has different dates"));

    let annual_rejected = emit_route(
        "ctbala40",
        &periods,
        &states,
        &invalid_journal,
        &accounts,
        &rates,
        &formats,
        "MN",
        "10",
        None,
        "80",
    );
    assert!(!annual_rejected.status.success());
    assert!(annual_rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&annual_rejected.stderr).contains("voucher has different dates")
    );

    for (path, expected) in source_files.iter().zip(source_snapshots) {
        assert_eq!(
            fs::read(path).unwrap(),
            expected,
            "{} changed",
            path.display()
        );
    }

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn splits_the_80_column_report_after_june() {
    let dir = temp_dir();
    let csv = dir.join("balance-general.csv");
    let pdf = dir.join("balance-general.pdf");
    let mut header = String::from(
        "format_table,format_code,format_name,account,account_name,type,currency,measure,initial_balance",
    );
    let mut row = String::from("10,1101,Activo corriente,101,Caja,A,MN,saldo_del_mes,100.00");
    for month in 1..=12 {
        header.push_str(&format!(",month_{month:02}"));
        row.push_str(&format!(",{}.00", 100 + month));
    }
    fs::write(&csv, format!("{header}\n{row}\n")).unwrap();

    let output = compile_report(&csv, "2024-12", "MN", "10", "S", "80", &pdf);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let wide_pdf = dir.join("balance-general-wide.pdf");
    let wide_output = compile_report(&csv, "2024-12", "MN", "10", "S", "132", &wide_pdf);
    assert!(
        wide_output.status.success(),
        "{}",
        String::from_utf8_lossy(&wide_output.stderr)
    );
    let text = pdf_text(&pdf);
    assert!(text.contains("Ene"));
    assert!(text.contains("Jul"));
    assert!(text.matches('\u{c}').count() >= 2);
    let wide_text = pdf_text(&wide_pdf);
    assert!(wide_text.contains("Dic"));
    assert_eq!(wide_text.matches('\u{c}').count(), 1);
    fs::remove_dir_all(dir).unwrap();
}
