use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = loop {
            let dir = std::env::temp_dir().join(format!(
                "contable-ctgyp01-rubrics-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create CTGYP01 fixture: {error}"),
            }
        };

        let fixture = Self(dir);
        fixture.write_inputs();
        fixture
    }

    fn write_inputs(&self) {
        // The manual's May 2013 report supplies the displayed amounts.
        // The account assignments and voucher reconstruct only its rubric activity.
        fs::write(
            self.0.join("accounts.csv"),
            concat!(
                "code,name,type,income_function_format\n",
                "101,Caja,A,\n",
                "701,Ventas,G,1101\n",
                "951,Gastos de ventas,G,1409\n",
                "941,Gastos de administración,G,1411\n",
                "771,Ingresos financieros,G,1621\n",
                "674,Pérdida por instrumentos,G,1628\n",
            ),
        )
        .unwrap();
        fs::write(
            self.0.join("journal.csv"),
            concat!(
                "date,subjournal,voucher,currency,account,side,amount\n",
                "2013-05-31,01,000001,MN,101,D,34136.25\n",
                "2013-05-31,01,000001,MN,701,H,63202.60\n",
                "2013-05-31,01,000001,MN,951,D,2430.70\n",
                "2013-05-31,01,000001,MN,941,D,26795.67\n",
                "2013-05-31,01,000001,MN,771,H,381.15\n",
                "2013-05-31,01,000001,MN,674,D,221.13\n",
            ),
        )
        .unwrap();
        fs::write(self.0.join("periods.csv"), "month,status\n").unwrap();
        fs::write(
            self.0.join("states.csv"),
            "date,subjournal,voucher,status,finalized_hash\n2013-05-31,01,000001,P,\n",
        )
        .unwrap();
        fs::write(
            self.0.join("rates.csv"),
            "date,currency,buy,sell\n2013-05-01,US,2.70,2.75\n2013-05-31,US,2.70,2.75\n",
        )
        .unwrap();
        fs::write(
            self.0.join("formats.csv"),
            concat!(
                "table,code,name\n",
                "11,1100,INGRESOS OPERACIONALES:\n",
                "11,1101,Ventas Netas (Ingresos Operacionales)  -\n",
                "11,1103,Otros ingresos operacionales\n",
                "11,1199,Total ingresos brutos\n",
                "11,1200,COSTO DE VENTAS:\n",
                "11,1203,Costo de ventas\n",
                "11,1204,Otros costos operacionales\n",
                "11,1299,Total costos operacionales\n",
                "11,1301,Utilidad bruta\n",
                "11,1301F,\"1199,1299\"\n",
                "11,1409,Gastos de ventas\n",
                "11,1411,Gastos de administración\n",
                "11,1412,Ganancia (Pérdida) por Venta de Activos-\n",
                "11,1413,Otros ingresos\n",
                "11,1414,Otros gastos\n",
                "11,1501,Utilidad operativa\n",
                "11,1501F,\"1301,1409,1411,1412,1413,1414\"\n",
                "11,1621,Ingresos financieros\n",
                "11,1622,Gastos financieros\n",
                "11,1623,Participación en los resultados\n",
                "11,1628,Resultado por instrumentos\n",
                "11,1631,Resultado antes de impuesto\n",
                "11,1631F,\"1501,1621,1622,1623,1628\"\n",
                "11,1651,Participación de los trabajadores\n",
                "11,1652,Impuesto a la renta\n",
                "11,1661,Utilidad neta de operaciones\n",
                "11,1661F,\"1631,1651,1652\"\n",
                "11,1671,Resultado de operaciones discontinuas\n",
                "11,1999,Resultado del ejercicio\n",
                "11,1999F,\"1661,1671\"\n",
            ),
        )
        .unwrap();
    }

    fn contable(&self, args: &[&str]) -> Vec<u8> {
        checked(
            Command::new(env!("CARGO_BIN_EXE_contable"))
                .current_dir(&self.0)
                .args(args)
                .output()
                .unwrap(),
        )
    }

    fn rubrics(&self) -> Vec<u8> {
        let finalized = self.contable(&[
            "comprobantes",
            "finalizar",
            "periods.csv",
            "states.csv",
            "journal.csv",
            "accounts.csv",
            "01",
            "000001",
        ]);
        fs::write(self.0.join("finalized.csv"), finalized).unwrap();

        let consolidated = self.contable(&[
            "consolidacion",
            "previo",
            "periods.csv",
            "finalized.csv",
            "journal.csv",
            "accounts.csv",
            "rates.csv",
            "2013-05",
        ]);
        fs::write(self.0.join("consolidated.csv"), consolidated).unwrap();

        self.contable(&[
            "ganancias-perdidas",
            "rubros",
            "consolidated.csv",
            "finalized.csv",
            "journal.csv",
            "accounts.csv",
            "rates.csv",
            "formats.csv",
            "2013-05",
            "MN",
            "11",
            "mes",
        ])
    }

    fn render(&self, report: &str, use_catalog: bool) -> String {
        let data = self.0.join("rubrics.csv");
        let pdf = self.0.join("report.pdf");
        let template =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("reports/ganancias-perdidas-rubros.typ");
        let mut command = Command::new("typst");
        command
            .args(["compile", "--root", "/", "--input"])
            .arg(format!("data={}", data.display()))
            .args([
                "--input",
                "month=2013-05",
                "--input",
                "currency=MN",
                "--input",
                "table=11",
                "--input",
                "columns=mes",
                "--input",
                &format!("report={report}"),
            ]);
        if use_catalog {
            command
                .arg("--input")
                .arg(format!("formats={}", self.0.join("formats.csv").display()));
        }
        checked(command.arg(template).arg(&pdf).output().unwrap());
        String::from_utf8(checked(
            Command::new("pdftotext")
                .arg("-layout")
                .arg(&pdf)
                .arg("-")
                .output()
                .unwrap(),
        ))
        .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn checked(output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn prints_table_11_amounts_from_the_may_2013_example() {
    let fixture = Fixture::new();
    let workpaper = fixture.rubrics();
    fs::write(fixture.0.join("rubrics.csv"), &workpaper).unwrap();

    let pdf = fixture.render("ctgyp01", true);
    assert!(pdf.contains("Paridad parcial"), "{pdf}");

    let mut remaining_labels = pdf.lines();
    for label in [
        "INGRESOS OPERACIONALES:",
        "Ventas Netas (Ingresos Operacionales)",
        "COSTO DE VENTAS:",
        "Ganancia (Pérdida) por Venta de Activos",
    ] {
        let row = remaining_labels
            .find(|line| line.contains(label))
            .unwrap_or_else(|| panic!("missing or out-of-order label {label}: {pdf}"));
        if label.ends_with(':') {
            assert_eq!(row.trim(), label);
        } else {
            assert!(!row.contains(&format!("{label}-")), "{row}");
        }
    }

    let mut remaining_rows = pdf.lines();
    for (code, amount) in [
        ("1101", "63,202.60"),
        ("1199", "63,202.60"),
        ("1299", "0.00"),
        ("1301", "63,202.60"),
        ("1409", "(2,430.70)"),
        ("1411", "(26,795.67)"),
        ("1501", "33,976.23"),
        ("1621", "381.15"),
        ("1628", "(221.13)"),
        ("1631", "34,136.25"),
        ("1661", "34,136.25"),
        ("1999", "34,136.25"),
    ] {
        let row = remaining_rows
            .find(|line| line.split_whitespace().next() == Some(code))
            .unwrap_or_else(|| panic!("missing or out-of-order rubric {code}: {pdf}"));
        assert_eq!(row.split_whitespace().last(), Some(amount), "{row}");
    }

    let without_catalog = fixture.render("ctgyp01", false);
    assert!(!without_catalog.contains("INGRESOS OPERACIONALES:"));
    assert!(without_catalog.contains("(2,430.70)"));

    let raw = fixture.render("rubros", false);
    assert!(raw.lines().any(|line| {
        line.split_whitespace().next() == Some("1999")
            && line.split_whitespace().last() == Some("-34136.25")
    }));
}
