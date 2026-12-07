use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn workdir() -> PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "contable-ratios-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn command(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn write_config_item(config: &Path, sequence: &str, formula: &str, description: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ratios", "agregar"])
        .arg(config)
        .args([
            "liquidez",
            "Liquidez corriente",
            sequence,
            formula,
            description,
        ])
        .output()
        .unwrap();
    fs::write(config, assert_success(output)).unwrap();
}

#[test]
fn maintains_calculates_and_renders_ratios_through_the_cli() {
    let directory = workdir();
    let periods = directory.join("periods.csv");
    let states = directory.join("states.csv");
    let journal = directory.join("journal.csv");
    let accounts = directory.join("accounts.csv");
    let rates = directory.join("rates.csv");
    let formats = directory.join("formats.csv");
    let config = directory.join("ratios.csv");
    let report = directory.join("ratios-report.csv");
    let pdf = directory.join("ratios-report.pdf");

    fs::write(&periods, "month,status\n").unwrap();
    fs::write(
        &states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-15,00,000001,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &accounts,
        concat!(
            "code,name,type,balance_sheet_format,income_function_format,income_nature_format,inflation_adjustment\n",
            "101,Caja,A,100,,,N\n",
            "201,Proveedores,P,200,,,N\n",
        ),
    )
    .unwrap();
    fs::write(
        &journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount\n",
            "2024-01-15,00,000001,MN,101,D,100.00\n",
            "2024-01-15,00,000001,MN,201,H,100.00\n",
        ),
    )
    .unwrap();
    fs::write(&rates, "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n").unwrap();
    fs::write(
        &formats,
        concat!(
            "table,code,name\n",
            "10,100,Efectivo\n",
            "10,200,Proveedores\n",
        ),
    )
    .unwrap();

    fs::write(
        &states,
        assert_success(
            Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&periods)
                .arg(&states)
                .arg(&journal)
                .arg(&accounts)
                .args(["00", "000001"])
                .output()
                .unwrap(),
        ),
    )
    .unwrap();
    fs::write(
        &periods,
        assert_success(
            Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&periods)
                .arg(&states)
                .arg(&journal)
                .arg(&accounts)
                .arg(&rates)
                .arg("2024-01")
                .output()
                .unwrap(),
        ),
    )
    .unwrap();

    fs::write(&config, assert_success(command(&["ratios", "crear"]))).unwrap();
    write_config_item(&config, "01", "B100", "Activos corrientes");
    write_config_item(&config, "02", "I01/V2.00", "Liquidez calculada");
    write_config_item(&config, "03", "C201", "Pasivos corrientes");

    let output = Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(["ratios", "emitir"])
        .arg(&config)
        .arg(&periods)
        .arg(&states)
        .arg(&journal)
        .arg(&accounts)
        .arg(&rates)
        .arg(&formats)
        .args(["2024-01", "MN"])
        .output()
        .unwrap();
    let csv = assert_success(output);
    fs::write(&report, &csv).unwrap();

    let mut reader = csv::Reader::from_reader(csv.as_slice());
    let headers = reader.headers().unwrap().clone();
    let kind = headers
        .iter()
        .position(|value| value == "record_type")
        .unwrap();
    let sequence = headers
        .iter()
        .position(|value| value == "item_sequence")
        .unwrap();
    let formula = headers.iter().position(|value| value == "formula").unwrap();
    let value = headers.iter().position(|value| value == "value").unwrap();
    let rows = reader.records().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1].get(sequence), Some("01"));
    assert_eq!(rows[1].get(formula), Some("B100"));
    assert_eq!(rows[1].get(value), Some("100.000000"));
    assert_eq!(rows[2].get(sequence), Some("02"));
    assert_eq!(rows[2].get(value), Some("50.000000"));
    assert_eq!(rows[3].get(sequence), Some("03"));
    assert_eq!(rows[3].get(value), Some("-100.000000"));
    assert_eq!(rows[0].get(kind), Some("criteria"));

    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping Typst/PDF text check: typst or pdftotext is not installed");
        fs::remove_dir_all(directory).unwrap();
        return;
    }
    let compiled = Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", report.display()))
        .arg("--input")
        .arg("month=2024-01")
        .arg("--input")
        .arg("currency=MN")
        .arg("--input")
        .arg("company=Example Company")
        .arg(format!("{}/reports/ratios.typ", env!("CARGO_MANIFEST_DIR")))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let text = Command::new("pdftotext")
        .args(["-layout"])
        .arg(&pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for expected in [
        "Ratios financieros",
        "Paridad parcial",
        "Liquidez corriente",
        "I01/V2.00",
        "50.000000",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    fs::remove_dir_all(directory).unwrap();
}
