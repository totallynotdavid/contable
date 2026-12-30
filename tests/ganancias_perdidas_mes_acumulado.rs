use std::{
    fs,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TEMP_DIR: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> std::path::PathBuf {
    loop {
        let path = std::env::temp_dir().join(format!(
            "contable-ganancias-perdidas-{}-{}",
            std::process::id(),
            NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("create fixture directory: {error}"),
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
    table: &str,
    columns: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ganancias-perdidas", "mes-acumulado"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args([month, "MN", table, columns])
        .output()
        .unwrap()
}

fn emit_ctgyp01(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    table: Option<&str>,
    columns: &str,
) -> Output {
    emit_ctgyp01_with_options(
        periods, states, journal, accounts, rates, formats, month, currency, table, columns, None,
        None,
    )
}

fn emit_ctgyp01_with_options(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    table: Option<&str>,
    columns: &str,
    cost_centers: Option<&Path>,
    references: Option<(&Path, &Path)>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_contable"));
    command
        .args(["ctgyp01", "emitir"])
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
    command.arg(columns);
    if let Some(cost_centers) = cost_centers {
        command.arg(cost_centers);
    }
    if let Some((annexes, document_types)) = references {
        command.arg("--references").arg(annexes).arg(document_types);
    }
    command.output().unwrap()
}

fn emit_ctgyp05(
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
        .args(["ctgyp05", "emitir"])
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

fn emit_analysis(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    table: &str,
    include_acm: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ganancias-perdidas", "analisis"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args([month, "MN", table, include_acm])
        .output()
        .unwrap()
}

fn compile_report(data: &Path, month: &str, table: &str, columns: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg(format!("columns={columns}"))
        .arg("--input")
        .arg("language=es")
        .arg(format!(
            "{}/reports/ganancias-perdidas-mes-acumulado.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

fn compile_analysis(
    data: &Path,
    month: &str,
    table: &str,
    include_acm: &str,
    pdf: &Path,
) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg(format!("month={month}"))
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg(format!("table={table}"))
        .arg("--input")
        .arg("columns=mes")
        .arg("--input")
        .arg(format!("include-acm={include_acm}"))
        .arg("--input")
        .arg("language=es")
        .arg(format!(
            "{}/reports/ganancias-perdidas-analisis.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_month_and_year_to_date_activity_for_selected_profit_and_loss_format() {
    let dir = temp_dir();
    let periods = dir.join("periods.csv");
    let states = dir.join("states.csv");
    let journal = dir.join("journal.csv");
    let accounts = dir.join("accounts.csv");
    let rates = dir.join("rates.csv");
    let formats = dir.join("formats.csv");
    let cost_centers = dir.join("cost-centers.csv");
    let annexes = dir.join("annexes.csv");
    let document_types = dir.join("document-types.csv");
    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,income_function_format,income_nature_format,alternate_income_function_format,alternate_income_nature_format,inflation_adjustment\n",
            "4010,Ventas,G,4000,,9000,,N\n",
            "6010,Gastos de oficina,G,6000,8000,10000,13000,S\n",
            "6500,Gastos de venta,G,8500,9000,11000,14000,\n",
            "6020,Gastos por naturaleza,V,,8100,,13100,S\n",
            "7010,Ingresos por naturaleza,V,,7000,,12000,N\n",
            "101,Caja,A,,,,,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-15,01,000001,MN,101,D,100.00\n",
            "2024-01-15,01,000001,MN,101,H,40.00\n",
            "2024-01-15,01,000001,MN,101,D,100.00\n",
            "2024-01-15,01,000001,MN,101,H,15.00\n",
            "2024-01-15,01,000001,MN,4010,H,100.00\n",
            "2024-01-15,01,000001,MN,6010,D,40.00\n",
            "2024-01-15,01,000001,MN,6020,D,15.00\n",
            "2024-01-15,01,000001,MN,7010,H,100.00\n",
            "2024-02-15,01,000002,MN,101,D,200.00\n",
            "2024-02-15,01,000002,MN,101,H,60.00\n",
            "2024-02-15,01,000002,MN,101,H,20.00\n",
            "2024-02-15,01,000002,MN,101,H,10.00\n",
            "2024-02-15,01,000002,MN,101,D,50.00\n",
            "2024-02-15,01,000002,MN,4010,H,200.00\n",
            "2024-02-15,01,000002,MN,6010,D,60.00\n",
            "2024-02-15,01,000002,MN,6500,D,20.00\n",
            "2024-02-15,01,000002,MN,6020,D,10.00\n",
            "2024-02-15,01,000002,MN,7010,H,50.00\n",
        ),
    )
    .unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-15,01,000001,P,\n",
            "2024-02-15,01,000002,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &rates,
        concat!(
            "date,currency,buy,sell\n",
            "2024-01-01,US,3.70,3.80\n",
            "2024-02-01,US,3.70,3.80\n",
        ),
    )
    .unwrap();
    fs::write(
        &formats,
        concat!(
            "table,code,name\n",
            "11,4000,Ventas netas\n",
            "11,6000,Gastos administrativos\n",
            "11,8500,Gastos de venta\n",
            "13,7000,Ingresos\n",
            "13,8000,Gastos\n",
            "13,8100,Gastos por naturaleza\n",
            "13,9000,Gastos varios\n",
            "21,9000,Ventas alternas\n",
            "21,10000,Gastos alternos\n",
            "21,11000,Gastos de venta alternos\n",
            "23,12000,Ingresos alternos\n",
            "23,13000,Gastos alternos\n",
            "23,13100,Gastos por naturaleza alternos\n",
            "23,14000,Gastos varios alternos\n",
        ),
    )
    .unwrap();
    fs::write(&cost_centers, "code,name\n").unwrap();
    fs::write(&annexes, "type,code,name,reference,ruc,currency,status\n").unwrap();
    fs::write(&document_types, "table,code,name,side\n").unwrap();

    for (subjournal, voucher) in [("01", "000001"), ("01", "000002")] {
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

    let both = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "11", "ambos",
    );
    assert!(
        both.status.success(),
        "{}",
        String::from_utf8_lossy(&both.stderr)
    );
    let both_csv = String::from_utf8(both.stdout).unwrap();
    let expected_both = concat!(
        "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit,accumulated_debit,accumulated_credit\n",
        "11,4000,Ventas netas,4010,Ventas,G,MN,0.00,200.00,0.00,300.00\n",
        "11,6000,Gastos administrativos,6010,Gastos de oficina,G,MN,60.00,0.00,100.00,0.00\n",
        "11,8500,Gastos de venta,6500,Gastos de venta,G,MN,20.00,0.00,20.00,0.00\n",
    );
    assert_eq!(both_csv, expected_both);

    let ctgyp01 = emit_ctgyp01(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "ambos",
    );
    assert!(
        ctgyp01.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp01.stderr)
    );
    assert_eq!(String::from_utf8(ctgyp01.stdout).unwrap(), expected_both);

    let ctgyp01_omitted = emit_ctgyp01(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "MN", None, "ambos",
    );
    assert!(
        ctgyp01_omitted.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp01_omitted.stderr)
    );
    assert_eq!(
        String::from_utf8(ctgyp01_omitted.stdout).unwrap(),
        expected_both
    );

    let ctgyp01_with_center = emit_ctgyp01_with_options(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "ambos",
        Some(&cost_centers),
        None,
    );
    assert!(
        ctgyp01_with_center.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp01_with_center.stderr)
    );
    assert_eq!(
        String::from_utf8(ctgyp01_with_center.stdout).unwrap(),
        expected_both
    );

    let ctgyp01_with_center_and_references = emit_ctgyp01_with_options(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "ambos",
        Some(&cost_centers),
        Some((&annexes, &document_types)),
    );
    assert!(
        ctgyp01_with_center_and_references.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp01_with_center_and_references.stderr)
    );
    assert_eq!(
        String::from_utf8(ctgyp01_with_center_and_references.stdout).unwrap(),
        expected_both
    );

    let omitted_with_extra_argument = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ctgyp01", "emitir"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&formats)
        .args(["2024-02", "MN", "ambos"])
        .arg(&cost_centers)
        .arg("unexpected")
        .output()
        .unwrap();
    assert!(!omitted_with_extra_argument.status.success());
    assert!(omitted_with_extra_argument.stdout.is_empty());

    for (table, columns, expected) in [
        (
            "21",
            "mes",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
                "21,10000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
                "21,11000,Gastos de venta alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
                "21,9000,Ventas alternas,4010,Ventas,G,MN,0.00,200.00\n",
            ),
        ),
        (
            "13",
            "acumulado",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,accumulated_debit,accumulated_credit\n",
                "13,7000,Ingresos,7010,Ingresos por naturaleza,V,MN,0.00,150.00\n",
                "13,8000,Gastos,6010,Gastos de oficina,G,MN,100.00,0.00\n",
                "13,8100,Gastos por naturaleza,6020,Gastos por naturaleza,V,MN,25.00,0.00\n",
                "13,9000,Gastos varios,6500,Gastos de venta,G,MN,20.00,0.00\n",
            ),
        ),
        (
            "23",
            "mes",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
                "23,12000,Ingresos alternos,7010,Ingresos por naturaleza,V,MN,0.00,50.00\n",
                "23,13000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
                "23,13100,Gastos por naturaleza alternos,6020,Gastos por naturaleza,V,MN,10.00,0.00\n",
                "23,14000,Gastos varios alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
            ),
        ),
    ] {
        let output = emit_ctgyp01(
            &periods,
            &states,
            &journal,
            &accounts,
            &rates,
            &formats,
            "2024-02",
            "MN",
            Some(table),
            columns,
        );
        assert!(
            output.status.success(),
            "table {table}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }

    let ctgyp05_without_acm = emit_ctgyp05(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "N",
    );
    assert!(
        ctgyp05_without_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp05_without_acm.stderr)
    );
    let expected_without_acm = concat!(
        "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
        "11,4000,Ventas netas,4010,Ventas,G,MN,0.00,200.00\n",
    );
    assert_eq!(
        String::from_utf8(ctgyp05_without_acm.stdout).unwrap(),
        expected_without_acm
    );

    let ctgyp05_with_acm = emit_ctgyp05(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "S",
    );
    assert!(
        ctgyp05_with_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp05_with_acm.stderr)
    );
    assert_eq!(
        String::from_utf8(ctgyp05_with_acm.stdout).unwrap(),
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
            "11,4000,Ventas netas,4010,Ventas,G,MN,0.00,200.00\n",
            "11,6000,Gastos administrativos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
            "11,8500,Gastos de venta,6500,Gastos de venta,G,MN,20.00,0.00\n",
        )
    );

    let ctgyp05_default_table = emit_ctgyp05(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "MN", None, "N",
    );
    assert!(
        ctgyp05_default_table.status.success(),
        "{}",
        String::from_utf8_lossy(&ctgyp05_default_table.stderr)
    );
    assert_eq!(
        String::from_utf8(ctgyp05_default_table.stdout).unwrap(),
        expected_without_acm
    );

    for (table, expected) in [
        (
            "13",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
                "13,7000,Ingresos,7010,Ingresos por naturaleza,V,MN,0.00,50.00\n",
                "13,8000,Gastos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
                "13,8100,Gastos por naturaleza,6020,Gastos por naturaleza,V,MN,10.00,0.00\n",
                "13,9000,Gastos varios,6500,Gastos de venta,G,MN,20.00,0.00\n",
            ),
        ),
        (
            "21",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
                "21,10000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
                "21,11000,Gastos de venta alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
                "21,9000,Ventas alternas,4010,Ventas,G,MN,0.00,200.00\n",
            ),
        ),
        (
            "23",
            concat!(
                "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
                "23,12000,Ingresos alternos,7010,Ingresos por naturaleza,V,MN,0.00,50.00\n",
                "23,13000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
                "23,13100,Gastos por naturaleza alternos,6020,Gastos por naturaleza,V,MN,10.00,0.00\n",
                "23,14000,Gastos varios alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
            ),
        ),
    ] {
        let output = emit_ctgyp05(
            &periods,
            &states,
            &journal,
            &accounts,
            &rates,
            &formats,
            "2024-02",
            "MN",
            Some(table),
            "S",
        );
        assert!(
            output.status.success(),
            "table {table}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }

    let invalid_journal = dir.join("journal-invalid.csv");
    let mut invalid_journal_data = fs::read_to_string(&journal).unwrap();
    invalid_journal_data.push_str("2024-01-15,01,000001,MN,101,D,1.00\n");
    fs::write(&invalid_journal, invalid_journal_data).unwrap();
    let rejected_out_of_period_change = emit_ctgyp05(
        &periods,
        &states,
        &invalid_journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "MN",
        Some("11"),
        "N",
    );
    assert!(!rejected_out_of_period_change.status.success());
    assert!(rejected_out_of_period_change.stdout.is_empty());

    let alternate_function = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "21", "mes",
    );
    assert!(
        alternate_function.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_function.stderr)
    );
    let alternate_function_csv = String::from_utf8(alternate_function.stdout).unwrap();
    assert_eq!(
        alternate_function_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
            "21,10000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
            "21,11000,Gastos de venta alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
            "21,9000,Ventas alternas,4010,Ventas,G,MN,0.00,200.00\n",
        )
    );

    let standard_nature = emit(
        &periods,
        &states,
        &journal,
        &accounts,
        &rates,
        &formats,
        "2024-02",
        "13",
        "acumulado",
    );
    assert!(
        standard_nature.status.success(),
        "{}",
        String::from_utf8_lossy(&standard_nature.stderr)
    );
    let standard_nature_csv = String::from_utf8(standard_nature.stdout).unwrap();
    assert_eq!(
        standard_nature_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,accumulated_debit,accumulated_credit\n",
            "13,7000,Ingresos,7010,Ingresos por naturaleza,V,MN,0.00,150.00\n",
            "13,8000,Gastos,6010,Gastos de oficina,G,MN,100.00,0.00\n",
            "13,8100,Gastos por naturaleza,6020,Gastos por naturaleza,V,MN,25.00,0.00\n",
            "13,9000,Gastos varios,6500,Gastos de venta,G,MN,20.00,0.00\n",
        )
    );

    let alternate_nature = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "23", "mes",
    );
    assert!(
        alternate_nature.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_nature.stderr)
    );
    let alternate_nature_csv = String::from_utf8(alternate_nature.stdout).unwrap();
    assert_eq!(
        alternate_nature_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
            "23,12000,Ingresos alternos,7010,Ingresos por naturaleza,V,MN,0.00,50.00\n",
            "23,13000,Gastos alternos,6010,Gastos de oficina,G,MN,60.00,0.00\n",
            "23,13100,Gastos por naturaleza alternos,6020,Gastos por naturaleza,V,MN,10.00,0.00\n",
            "23,14000,Gastos varios alternos,6500,Gastos de venta,G,MN,20.00,0.00\n",
        )
    );

    let analysis_excluding_acm = emit_analysis(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "11", "N",
    );
    assert!(
        analysis_excluding_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&analysis_excluding_acm.stderr)
    );
    let analysis_excluding_acm_csv = String::from_utf8(analysis_excluding_acm.stdout).unwrap();
    assert_eq!(
        analysis_excluding_acm_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
            "11,4000,Ventas netas,4010,Ventas,G,MN,0.00,200.00\n",
        )
    );

    let analysis_including_acm = emit_analysis(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "11", "S",
    );
    assert!(
        analysis_including_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&analysis_including_acm.stderr)
    );
    let analysis_including_acm_csv = String::from_utf8(analysis_including_acm.stdout).unwrap();
    assert!(analysis_including_acm_csv.contains("6010,Gastos de oficina,G,MN,60.00,0.00"));
    assert!(analysis_including_acm_csv.contains("6500,Gastos de venta,G,MN,20.00,0.00"));

    let trailing_arguments = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ganancias-perdidas", "analisis"])
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&formats)
        .args([
            "2024-02",
            "MN",
            "11",
            "N",
            "-",
            "unexpected",
            "extra",
            "args",
        ])
        .output()
        .unwrap();
    assert!(!trailing_arguments.status.success());
    assert!(
        String::from_utf8_lossy(&trailing_arguments.stderr)
            .contains("extra reference arguments require --references")
    );

    let nature_analysis_excluding_acm = emit_analysis(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "13", "N",
    );
    assert!(
        nature_analysis_excluding_acm.status.success(),
        "{}",
        String::from_utf8_lossy(&nature_analysis_excluding_acm.stderr)
    );
    assert_eq!(
        String::from_utf8(nature_analysis_excluding_acm.stdout).unwrap(),
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit\n",
            "13,7000,Ingresos,7010,Ingresos por naturaleza,V,MN,0.00,50.00\n",
        )
    );

    if Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        let csv = dir.join("ganancias-perdidas.csv");
        fs::write(&csv, both_csv).unwrap();
        let pdf = dir.join("ganancias-perdidas.pdf");
        let rendered = compile_report(&csv, "2024-02", "11", "ambos", &pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if Command::new("pdftotext")
            .arg("-v")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            let extracted = Command::new("pdftotext")
                .arg("-layout")
                .arg(&pdf)
                .arg("-")
                .output()
                .unwrap();
            assert!(extracted.status.success());
            let text = String::from_utf8(extracted.stdout).unwrap();
            for expected in [
                "ESTADO DE GANANCIAS Y PERDIDAS",
                "2024-02",
                "Función",
                "Tabla 11 (estándar)",
                "Ventas netas",
                "Ventas",
                "200.00",
                "300.00",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
        }
        for (csv_data, table, columns) in [
            (alternate_function_csv, "21", "mes"),
            (standard_nature_csv, "13", "acumulado"),
        ] {
            let input = dir.join(format!("ganancias-perdidas-{columns}.csv"));
            fs::write(&input, csv_data).unwrap();
            let pdf = dir.join(format!("ganancias-perdidas-{columns}.pdf"));
            let rendered = compile_report(&input, "2024-02", table, columns, &pdf);
            assert!(
                rendered.status.success(),
                "{}",
                String::from_utf8_lossy(&rendered.stderr)
            );
        }
        let analysis_csv = dir.join("ganancias-perdidas-analysis.csv");
        fs::write(&analysis_csv, analysis_excluding_acm_csv).unwrap();
        let analysis_pdf = dir.join("ganancias-perdidas-analysis.pdf");
        let rendered = compile_analysis(&analysis_csv, "2024-02", "11", "N", &analysis_pdf);
        assert!(
            rendered.status.success(),
            "{}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        if Command::new("pdftotext")
            .arg("-v")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            let extracted = Command::new("pdftotext")
                .arg("-layout")
                .arg(&analysis_pdf)
                .arg("-")
                .output()
                .unwrap();
            assert!(extracted.status.success());
            let text = String::from_utf8(extracted.stdout).unwrap();
            for expected in [
                "Análisis de Ganancias y Pérdidas",
                "Cuentas ACM: excluidas",
                "Ventas",
            ] {
                assert!(text.contains(expected), "missing {expected:?} in {text}");
            }
            assert!(!text.contains("Gastos de oficina"));
            assert!(!text.contains("Gastos de venta"));
        }
    }
    fs::remove_dir_all(&dir).unwrap();
}
