use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-balance-general-doce-meses-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn emit(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    measure: &str,
    form: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["balance-general", "doce-meses"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args(["2024-02", "MN", "10", measure, form])
        .output()
        .unwrap()
}

fn compile_report(data: &Path, month: &str, measure: &str, form: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg("table=10")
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

#[test]
fn reports_opening_monthly_balance_and_movement_through_selected_month() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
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
            "2024-01-15,01,000002,MN,101,D,30.00\n",
            "2024-01-15,01,000002,MN,201,H,30.00\n",
            "2024-02-10,01,000003,MN,101,H,5.00\n",
            "2024-02-10,01,000003,MN,201,D,5.00\n",
            "2024-02-15,01,000004,MN,301,D,20.00\n",
            "2024-02-15,01,000004,MN,101,H,20.00\n",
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

    let balances = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "S", "80",
    );
    assert!(
        balances.status.success(),
        "{}",
        String::from_utf8_lossy(&balances.stderr)
    );
    let balance_text = String::from_utf8(balances.stdout).unwrap();
    assert!(balance_text.contains("101,Caja,A,MN,saldo_del_mes,100.00,130.00,105.00"));
    assert!(balance_text.contains("201,Capital,P,MN,saldo_del_mes,-100.00,-130.00,-125.00"));
    assert!(!balance_text.contains("301,Gastos"));

    let movements = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "M", "132",
    );
    assert!(
        movements.status.success(),
        "{}",
        String::from_utf8_lossy(&movements.stderr)
    );
    let movement_text = String::from_utf8(movements.stdout).unwrap();
    assert!(movement_text.contains("101,Caja,A,MN,movimiento_mensual,100.00,30.00,-25.00"));
    assert!(movement_text.contains("201,Capital,P,MN,movimiento_mensual,-100.00,-30.00,5.00"));

    let report = dir.join("balance-general.pdf");
    fs::write(dir.join("balance-general.csv"), balance_text).unwrap();
    let output = compile_report(
        &dir.join("balance-general.csv"),
        "2024-02",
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
    let movement_csv = dir.join("balance-general-movement.csv");
    let movement_pdf = dir.join("balance-general-movement.pdf");
    fs::write(&movement_csv, movement_text).unwrap();
    let output = compile_report(&movement_csv, "2024-02", "M", "132", &movement_pdf);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(movement_pdf.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn splits_the_80_column_report_after_june() {
    let dir = temp_dir();
    fs::create_dir(&dir).unwrap();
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

    let output = compile_report(&csv, "2024-12", "S", "80", &pdf);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let wide_pdf = dir.join("balance-general-wide.pdf");
    let wide_output = compile_report(&csv, "2024-12", "S", "132", &wide_pdf);
    assert!(
        wide_output.status.success(),
        "{}",
        String::from_utf8_lossy(&wide_output.stderr)
    );
    if let Ok(extracted) = Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf)
        .arg("-")
        .output()
        && extracted.status.success()
    {
        let text = String::from_utf8_lossy(&extracted.stdout);
        assert!(text.contains("Ene"));
        assert!(text.contains("Jul"));
        assert!(text.matches('\u{c}').count() >= 2);
    }
    fs::remove_dir_all(dir).unwrap();
}
