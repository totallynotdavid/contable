use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture {
    dir: std::path::PathBuf,
    periods: std::path::PathBuf,
    states: std::path::PathBuf,
    journal: std::path::PathBuf,
    accounts: std::path::PathBuf,
    rates: std::path::PathBuf,
    formats: std::path::PathBuf,
    general_tables: std::path::PathBuf,
    centers: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctgyp13-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let fixture = Self {
            periods: dir.join("periods.csv"),
            states: dir.join("states.csv"),
            journal: dir.join("journal.csv"),
            accounts: dir.join("accounts.csv"),
            rates: dir.join("rates.csv"),
            formats: dir.join("formats.csv"),
            general_tables: dir.join("general-tables.csv"),
            centers: dir.join("cost-centers.csv"),
            dir,
        };
        fs::write(&fixture.periods, "month,status\n").unwrap();
        fs::write(
            &fixture.states,
            concat!(
                "date,subjournal,voucher,status,finalized_hash\n",
                "2024-01-15,01,000001,P,\n",
                "2024-02-15,01,000002,P,\n",
                "2024-02-20,01,000003,P,\n",
                "2024-02-21,01,000004,P,\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.accounts,
            concat!(
                "code,name,type,income_function_format,income_nature_format,alternate_income_function_format,alternate_income_nature_format,requires_cost_center\n",
                "1000,Caja,A,,,,,false\n",
                "4010,Ventas,G,4000,4000,4100,4100,true\n",
                "6010,Gastos,G,6000,8000,6100,8100,true\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.journal,
            concat!(
                "date,subjournal,voucher,currency,account,side,amount,cost_center\n",
                "2024-01-15,01,000001,MN,1000,D,100.00,\n",
                "2024-01-15,01,000001,MN,4010,H,100.00,101\n",
                "2024-02-15,01,000002,MN,1000,D,40.00,\n",
                "2024-02-15,01,000002,MN,4010,H,40.00,101\n",
                "2024-02-20,01,000003,MN,6010,D,10.00,102\n",
                "2024-02-20,01,000003,MN,1000,H,10.00,\n",
                "2024-02-21,01,000004,MN,1000,D,50.00,\n",
                "2024-02-21,01,000004,MN,4010,H,50.00,201\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.rates,
            "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-02-01,US,3.70,3.80\n",
        )
        .unwrap();
        fs::write(
            &fixture.formats,
            concat!(
                "table,code,name\n",
                "11,4000,Ventas\n",
                "11,6000,Gastos\n",
                "13,8000,Gastos por naturaleza\n",
                "21,4100,Ventas alternas\n",
                "21,6100,Gastos alternos\n",
                "23,8100,Gastos alternos por naturaleza\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.general_tables,
            concat!(
                "table,code,name\n",
                "04,GYP11-10,10 Producción\n",
                "04,GYP13-10,10 Producción\n",
            ),
        )
        .unwrap();
        fs::write(
            &fixture.centers,
            "code,name\n101,Prensado\n102,Mezclado\n201,Oficina\n",
        )
        .unwrap();
        fixture.consolidate();
        fixture
    }

    fn consolidate(&self) {
        for voucher in ["000001", "000002", "000003", "000004"] {
            let finalized = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["comprobantes", "finalizar"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .args(["01", voucher])
                .arg(&self.centers)
                .output()
                .unwrap();
            assert_success(&finalized);
            fs::write(&self.states, finalized.stdout).unwrap();
        }
        for month in ["2024-01", "2024-02"] {
            let consolidated = Command::new(env!("CARGO_BIN_EXE_contable"))
                .args(["consolidacion", "previo"])
                .arg(&self.periods)
                .arg(&self.states)
                .arg(&self.journal)
                .arg(&self.accounts)
                .arg(&self.rates)
                .arg(month)
                .arg(&self.centers)
                .output()
                .unwrap();
            assert_success(&consolidated);
            fs::write(&self.periods, consolidated.stdout).unwrap();
        }
    }

    fn emit(&self, statement: &str, variant: &str, line: &str, columns: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(["ctgyp13"])
            .arg(&self.periods)
            .arg(&self.states)
            .arg(&self.journal)
            .arg(&self.accounts)
            .arg(&self.rates)
            .arg(&self.formats)
            .arg(&self.general_tables)
            .arg(&self.centers)
            .args(["2024-02", "MN", statement, variant, line, columns])
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn compile_report(data: &Path, pdf: &Path) -> Output {
    Command::new("typst")
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()))
        .arg(format!(
            "{}/reports/ctgyp13.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(pdf)
        .output()
        .unwrap()
}

#[test]
fn emits_line_filtered_function_and_nature_reports_and_renders_typst() {
    let fixture = Fixture::new();
    let function = fixture.emit("funcion", "estandar", "10", "ambos");
    assert_success(&function);
    let function_csv = String::from_utf8(function.stdout).unwrap();
    let mut reader = csv::Reader::from_reader(function_csv.as_bytes());
    let headers = reader.headers().unwrap().clone();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    let column = |name: &str| headers.iter().position(|header| header == name).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(&rows[0][column("record_type")], "meta");
    assert_eq!(&rows[0][column("line_name")], "10 Producción");
    assert_eq!(&rows[1][column("cost_center")], "101");
    assert_eq!(&rows[1][column("month_credit")], "40.00");
    assert_eq!(&rows[1][column("accumulated_credit")], "140.00");
    assert_eq!(&rows[2][column("cost_center")], "102");
    assert_eq!(&rows[2][column("month_debit")], "10.00");
    assert_eq!(&rows[2][column("account")], "6010");
    let csv_path = fixture.dir.join("ctgyp13.csv");
    fs::write(&csv_path, function_csv).unwrap();
    let pdf = fixture.dir.join("ctgyp13.pdf");
    let rendered = compile_report(&csv_path, &pdf);
    assert_success(&rendered);
    assert!(pdf.exists());

    let nature = fixture.emit("naturaleza", "estandar", "10", "mes");
    assert_success(&nature);
    let nature_csv = String::from_utf8(nature.stdout).unwrap();
    assert!(
        nature_csv.contains("meta,partial,2024-02,MN,naturaleza,estandar,mes,10,10 Producción,13,")
    );
    assert!(
        nature_csv.contains(
            "102,Mezclado,8000,Gastos por naturaleza,6010,Gastos,G,10.00,0.00,10.00,0.00"
        )
    );
    assert!(!nature_csv.contains("201,"));

    let alternate = fixture.emit("funcion", "alternativo", "10", "acumulado");
    assert_success(&alternate);
    let alternate_csv = String::from_utf8(alternate.stdout).unwrap();
    assert!(
        alternate_csv
            .contains("meta,partial,2024-02,MN,funcion,alternativo,acumulado,10,10 Producción,21,")
    );
    assert!(
        alternate_csv
            .contains("102,Mezclado,6100,Gastos alternos,6010,Gastos,G,10.00,0.00,10.00,0.00")
    );
}

#[test]
fn rejects_unconfigured_lines_and_invalid_column_modes() {
    let fixture = Fixture::new();
    let missing_line = fixture.emit("funcion", "estandar", "11", "mes");
    assert!(!missing_line.status.success());
    assert!(
        String::from_utf8_lossy(&missing_line.stderr).contains("Table 04 is missing line GYP11-11")
    );

    let invalid_columns = fixture.emit("funcion", "estandar", "10", "todo");
    assert!(!invalid_columns.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_columns.stderr)
            .contains("columns must be mes, acumulado, or ambos")
    );
}
