use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "contable-balance-general-{}-{}",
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
    table: &str,
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["balance-general", "analitico"])
        .arg(periods)
        .arg(states)
        .arg(journal)
        .arg(accounts)
        .arg(rates)
        .arg(formats)
        .args(["2024-01", "MN", table])
        .output()
        .unwrap()
}

fn compile_report(data: &Path, table: &str, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg("--input")
        .arg("month=2024-01")
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg(format!("table={table}"))
        .arg(format!(
            "{}/reports/balance-general-analitico.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn joins_accumulated_balances_to_the_selected_format_table() {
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

    let standard = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "10",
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

    let alternate = emit(
        &periods, &states, &journal, &accounts, &rates, &formats, "20",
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
            "20,2001,Activos,101,Caja,A,MN,90.00,0.00\n",
            "20,2002,Obligaciones,201,Proveedores,P,MN,0.00,100.00\n",
        )
    );
    assert!(!alternate_csv.contains("Bancos"));

    if Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        let can_extract_text = Command::new("pdftotext")
            .arg("-v")
            .output()
            .is_ok_and(|output| output.status.success());
        for (table, csv_data, label, format_name) in [
            ("10", standard_csv.as_str(), "estándar", "Activo corriente"),
            ("20", alternate_csv.as_str(), "alternativo", "Activos"),
        ] {
            let csv = dir.join(format!("balance-general-{table}.csv"));
            fs::write(&csv, csv_data).unwrap();
            let pdf = dir.join(format!("balance-general-{table}.pdf"));
            let rendered = compile_report(&csv, table, &pdf);
            assert!(
                rendered.status.success(),
                "{}",
                String::from_utf8_lossy(&rendered.stderr)
            );
            if can_extract_text {
                let extracted = Command::new("pdftotext")
                    .arg("-layout")
                    .arg(&pdf)
                    .arg("-")
                    .output()
                    .unwrap();
                assert!(extracted.status.success());
                let text = String::from_utf8(extracted.stdout).unwrap();
                for expected in [
                    "Balance general analítico",
                    &format!("Tabla {table} ({label})"),
                    format_name,
                    "Caja",
                    "90.00",
                    "Proveedores",
                    "100.00",
                ] {
                    assert!(text.contains(expected), "missing {expected:?} in {text}");
                }
            }
        }
    }
    fs::remove_dir_all(&dir).unwrap();
}
