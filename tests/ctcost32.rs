#![allow(dead_code)]

include!("../src/main.rs");

#[path = "../src/contabilidad/ctcost32.rs"]
mod ctcost32;

mod report {
    use super::ctcost32;
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture {
        dir: PathBuf,
    }

    impl Fixture {
        fn path(&self, name: &str) -> PathBuf {
            self.dir.join(name)
        }

        fn run(&self, args: [&str; 7]) -> Result<String, String> {
            let mut out = Vec::new();
            ctcost32::emitir(
                &self.path("periods.csv"),
                &self.path("states.csv"),
                &self.path("journal.csv"),
                &self.path("accounts.csv"),
                &self.path("rates.csv"),
                &self.path("centers.csv"),
                ctcost32::Selection {
                    month: args[0],
                    center_start: args[1],
                    center_end: args[2],
                    account_start: args[3],
                    account_end: args[4],
                    glosa: args[5],
                    opposite_sign: args[6],
                },
                Some(&self.path("annexes.csv")),
                Some(&self.path("document-types.csv")),
                &mut out,
            )
            .map_err(|error| error.to_string())?;
            Ok(String::from_utf8(out).unwrap())
        }
    }

    fn contable(dir: &Path, args: &[&str]) -> Vec<u8> {
        let output = Command::new(env!("CARGO_BIN_EXE_contable"))
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    fn fixture() -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "contable-ctcost32-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let files = [
            ("periods.csv", "month,status\n"),
            (
                "states.csv",
                concat!(
                    "date,subjournal,voucher,status,finalized_hash,description,conversion\n",
                    "2024-01-10,00,000001,P,,Compra de útiles,\n",
                    "2024-01-20,00,000002,P,,Devolución parcial,\n",
                ),
            ),
            (
                "accounts.csv",
                concat!(
                    "code,name,type,requires_cost_center,annex_type,requires_document_reference\n",
                    "101,Caja,A,false,,N\n",
                    "60101,Papelería,G,true,P,S\n",
                    "60201,Servicios,G,true,P,S\n",
                    "65101,Otros gastos,G,true,,N\n",
                ),
            ),
            (
                "annexes.csv",
                concat!(
                    "type,code,name,reference,ruc,currency,status\n",
                    "P,PR1,Proveedor Uno,,20100000001,MN,V\n",
                ),
            ),
            (
                "document-types.csv",
                "table,code,name,side\n06,FA,Factura,\n",
            ),
            (
                "centers.csv",
                "code,name\n010,Administración\n011,Operaciones\n020,Ventas\n",
            ),
            (
                "rates.csv",
                "date,currency,buy,sell\n2024-01-01,US,3.70,3.80\n2024-01-31,US,3.70,3.80\n",
            ),
            (
                "journal.csv",
                concat!(
                    "date,subjournal,voucher,currency,account,side,amount,cost_center,annex,",
                    "document_type,document_number,document_date,memo\n",
                    "2024-01-10,00,000001,MN,60201,D,60.00,011,PR1,FA,F001-1,2024-01-09,Limpieza\n",
                    "2024-01-10,00,000001,MN,60101,D,30.00,010,PR1,FA,F001-2,2024-01-09,Papel\n",
                    "2024-01-10,00,000001,MN,60101,D,20.00,010,PR1,FA,F001-3,2024-01-09,Tóner\n",
                    "2024-01-10,00,000001,MN,65101,D,5.00,010,,,,,Fuera de cuentas\n",
                    "2024-01-10,00,000001,MN,60101,D,7.00,020,PR1,FA,F001-4,2024-01-09,Fuera de centros\n",
                    "2024-01-10,00,000001,MN,101,H,122.00,,,,,,Pago\n",
                    "2024-01-10,00,000001,US,60101,D,8.00,010,PR1,FA,F001-2,2024-01-09,Papel\n",
                    "2024-01-10,00,000001,US,101,H,8.00,,,,,,Pago\n",
                    "2024-01-20,00,000002,MN,60101,H,4.00,010,PR1,FA,F001-5,2024-01-19,Nota de crédito\n",
                    "2024-01-20,00,000002,MN,101,D,4.00,,,,,,Devolución\n",
                ),
            ),
        ];
        for (name, contents) in files {
            fs::write(dir.join(name), contents).unwrap();
        }
        let inputs = ["periods.csv", "states.csv", "journal.csv", "accounts.csv"];
        let references = ["centers.csv", "annexes.csv", "document-types.csv"];
        for voucher in ["000001", "000002"] {
            let mut args = vec!["comprobantes", "finalizar"];
            args.extend(inputs);
            args.extend(["00", voucher]);
            args.extend(references);
            let states = contable(&dir, &args);
            fs::write(dir.join("states.csv"), states).unwrap();
        }
        let mut args = vec!["consolidacion", "previo"];
        args.extend(inputs);
        args.extend(["rates.csv", "2024-01"]);
        args.extend(references);
        let periods = contable(&dir, &args);
        fs::write(dir.join("periods.csv"), periods).unwrap();
        Fixture { dir }
    }

    const HEADER: &str = concat!(
        "record_type,cost_center,cost_center_name,account,account_name,subjournal,voucher,date,",
        "annex,document_type,document_number,document_date,principal_glosa,movement_glosa,",
        "us_debit,us_credit,mn_debit,mn_credit,filter_month,filter_center_start,",
        "filter_center_end,filter_account_start,filter_account_end,filter_glosa,",
        "filter_opposite_sign\n",
    );

    #[test]
    fn reports_monthly_cost_center_movements_for_each_selection() {
        let fixture = fixture();
        let cases = [
            (
                "principal glosa within the center and account ranges",
                ["2024-01", "010", "011", "60101", "60201", "principal", "N"],
                concat!(
                    "criteria,,,,,,,,,,,,,,,,,,2024-01,010,011,60101,60201,principal,N\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-2,2024-01-09,Compra de útiles,,,,30.00,0.00,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-3,2024-01-09,Compra de útiles,,,,20.00,0.00,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-2,2024-01-09,Compra de útiles,,8.00,0.00,,,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000002,2024-01-20,PR1,FA,F001-5,2024-01-19,Devolución parcial,,,,0.00,4.00,,,,,,,\n",
                    "account_total,010,Administración,60101,Papelería,,,,,,,,,,8.00,0.00,50.00,4.00,,,,,,,\n",
                    "center_total,010,Administración,,,,,,,,,,,,8.00,0.00,50.00,4.00,,,,,,,\n",
                    "movement,011,Operaciones,60201,Servicios,00,000001,2024-01-10,PR1,FA,F001-1,2024-01-09,Compra de útiles,,,,60.00,0.00,,,,,,,\n",
                    "account_total,011,Operaciones,60201,Servicios,,,,,,,,,,0.00,0.00,60.00,0.00,,,,,,,\n",
                    "center_total,011,Operaciones,,,,,,,,,,,,0.00,0.00,60.00,0.00,,,,,,,\n",
                    "general_total,,,,,,,,,,,,,,8.00,0.00,110.00,4.00,,,,,,,\n",
                ),
            ),
            (
                "both glosas with opposite sign keep debit and credit apart",
                ["2024-01", "010", "010", "60101", "60101", "ambas", "S"],
                concat!(
                    "criteria,,,,,,,,,,,,,,,,,,2024-01,010,010,60101,60101,ambas,S\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-2,2024-01-09,Compra de útiles,Papel,,,-30.00,0.00,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-3,2024-01-09,Compra de útiles,Tóner,,,-20.00,0.00,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-2,2024-01-09,Compra de útiles,Papel,-8.00,0.00,,,,,,,,,\n",
                    "movement,010,Administración,60101,Papelería,00,000002,2024-01-20,PR1,FA,F001-5,2024-01-19,Devolución parcial,Nota de crédito,,,0.00,-4.00,,,,,,,\n",
                    "account_total,010,Administración,60101,Papelería,,,,,,,,,,-8.00,0.00,-50.00,-4.00,,,,,,,\n",
                    "center_total,010,Administración,,,,,,,,,,,,-8.00,0.00,-50.00,-4.00,,,,,,,\n",
                    "general_total,,,,,,,,,,,,,,-8.00,0.00,-50.00,-4.00,,,,,,,\n",
                ),
            ),
            (
                "movement glosa for one center",
                [
                    "2024-01",
                    "020",
                    "020",
                    "60101",
                    "65101",
                    "movimientos",
                    "N",
                ],
                concat!(
                    "criteria,,,,,,,,,,,,,,,,,,2024-01,020,020,60101,65101,movimientos,N\n",
                    "movement,020,Ventas,60101,Papelería,00,000001,2024-01-10,PR1,FA,F001-4,2024-01-09,,Fuera de centros,,,7.00,0.00,,,,,,,\n",
                    "account_total,020,Ventas,60101,Papelería,,,,,,,,,,0.00,0.00,7.00,0.00,,,,,,,\n",
                    "center_total,020,Ventas,,,,,,,,,,,,0.00,0.00,7.00,0.00,,,,,,,\n",
                    "general_total,,,,,,,,,,,,,,0.00,0.00,7.00,0.00,,,,,,,\n",
                ),
            ),
        ];
        for (name, args, expected) in cases {
            let output = fixture
                .run(args)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(output, format!("{HEADER}{expected}"), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_selections() {
        let fixture = fixture();
        let cases = [
            (
                "reversed center range",
                ["2024-01", "011", "010", "60101", "60201", "principal", "N"],
                "cost center start must not be greater than end",
            ),
            (
                "unknown center endpoint",
                ["2024-01", "010", "099", "60101", "60201", "principal", "N"],
                "cost center range endpoints must exist in the cost-center CSV",
            ),
            (
                "reversed account range",
                ["2024-01", "010", "011", "60201", "60101", "principal", "N"],
                "account start must not be greater than end",
            ),
            (
                "unknown account endpoint",
                ["2024-01", "010", "011", "60101", "70101", "principal", "N"],
                "account range endpoints must exist in the chart of accounts",
            ),
            (
                "unknown glosa option",
                ["2024-01", "010", "011", "60101", "60201", "todas", "N"],
                "glosa must be principal, movimientos, or ambas",
            ),
            (
                "unknown opposite-sign flag",
                ["2024-01", "010", "011", "60101", "60201", "principal", "X"],
                "opposite sign must be S or N",
            ),
            (
                "month not consolidated",
                ["2024-02", "010", "011", "60101", "60201", "principal", "N"],
                "accounting month 2024-02 has not been consolidated",
            ),
        ];
        for (name, args, expected) in cases {
            let error = fixture.run(args).expect_err(name);
            assert_eq!(error, expected, "{name}");
        }
    }

    #[test]
    fn renders_the_report_with_typst() {
        if !Command::new("typst")
            .arg("--version")
            .output()
            .is_ok_and(|result| result.status.success())
        {
            eprintln!("skipping: typst is not installed");
            return;
        }
        let fixture = fixture();
        for (name, args) in [
            (
                "ambas",
                ["2024-01", "010", "011", "60101", "65101", "ambas", "S"],
            ),
            (
                "empty",
                ["2024-01", "011", "011", "60101", "60101", "principal", "N"],
            ),
        ] {
            let data = fixture.path(&format!("{name}.csv"));
            fs::write(&data, fixture.run(args).unwrap()).unwrap();
            let pdf = fixture.path(&format!("{name}.pdf"));
            let output = Command::new("typst")
                .args(["compile", "--root", "/", "--input"])
                .arg(format!("data={}", data.display()))
                .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/reports/ctcost32.typ"))
                .arg(&pdf)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(fs::metadata(pdf).unwrap().len() > 0, "{name}");
        }
    }
}
