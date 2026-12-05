use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-ganancias-perdidas-{}-{}",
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

#[test]
fn emits_month_and_year_to_date_activity_for_selected_profit_and_loss_format() {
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
            "code,name,type,income_function_format,income_nature_format,alternate_income_function_format,alternate_income_nature_format\n",
            "4010,Ventas,G,4000,7000,9000,12000\n",
            "6010,Gastos de oficina,G,6000,8000,10000,13000\n",
            "101,Caja,A,,,,\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-15,01,000001,MN,101,D,100.00\n",
            "2024-01-15,01,000001,MN,101,H,40.00\n",
            "2024-01-15,01,000001,MN,4010,H,100.00\n",
            "2024-01-15,01,000001,MN,6010,D,40.00\n",
            "2024-02-15,01,000002,MN,101,D,200.00\n",
            "2024-02-15,01,000002,MN,101,H,60.00\n",
            "2024-02-15,01,000002,MN,4010,H,200.00\n",
            "2024-02-15,01,000002,MN,6010,D,60.00\n",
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
            "13,7000,Ingresos\n",
            "13,8000,Gastos\n",
            "21,9000,Ventas alternas\n",
            "21,10000,Gastos alternos\n",
            "23,12000,Ingresos alternos\n",
            "23,13000,Gastos alternos\n",
        ),
    )
    .unwrap();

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
    assert_eq!(
        both_csv,
        concat!(
            "format_table,format_code,format_name,account,account_name,type,currency,month_debit,month_credit,accumulated_debit,accumulated_credit\n",
            "11,4000,Ventas netas,4010,Ventas,G,MN,0.00,200.00,0.00,300.00\n",
            "11,6000,Gastos administrativos,6010,Gastos de oficina,G,MN,60.00,0.00,100.00,0.00\n",
        )
    );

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
    assert!(standard_nature_csv.contains("13,7000,Ingresos,4010,Ventas,G,MN,0.00,300.00"));

    let alternate_nature = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "2024-02", "23", "mes",
    );
    assert!(
        alternate_nature.status.success(),
        "{}",
        String::from_utf8_lossy(&alternate_nature.stderr)
    );
    let alternate_nature_csv = String::from_utf8(alternate_nature.stdout).unwrap();
    assert!(
        alternate_nature_csv.contains("23,12000,Ingresos alternos,4010,Ventas,G,MN,0.00,200.00")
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
                "Estado de Ganancias y Pérdidas",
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
    }
    fs::remove_dir_all(&dir).unwrap();
}
