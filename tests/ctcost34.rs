#[allow(dead_code)]
#[path = "../src/vouchers.rs"]
mod vouchers;

#[allow(dead_code)]
#[path = "../src/movements.rs"]
mod movements;

#[allow(dead_code)]
#[path = "../src/contabilidad"]
mod contabilidad {
    pub mod anexos;
    pub mod areas;
    pub mod cabeceras_tablas_generales;
    pub mod centros_costo;
    pub mod comprobantes;
    pub mod consolidacion;
    pub mod ctcopi07;
    pub mod ctcost34;
    pub mod cuentas_bancos;
    pub mod fechas;
    pub mod formatos_cuenta;
    pub mod numeracion_comprobantes;
    pub mod periodos;
    pub mod plan_de_cuentas;
    pub mod subdiarios;
    pub mod tablas_generales;
    pub mod tipo_cambio;
    pub mod tipos_documento;
    pub mod tipos_pago_programa;
    pub mod transferencias;
}

use contabilidad::{
    comprobantes, consolidacion,
    ctcost34::{self, Centers},
};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const HEADER: &str = "through_month,currency,center_start,center_end,center_level,cost_center,cost_center_name,rubric,rubric_name,account,account_name,month,debit,credit\n";
static NEXT_FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    dir: PathBuf,
    periods: PathBuf,
    states: PathBuf,
    journal: PathBuf,
    accounts: PathBuf,
    rates: PathBuf,
    formats: PathBuf,
    centers: PathBuf,
}

fn fixture() -> Fixture {
    let dir = std::env::temp_dir().join(format!(
        "contable-ctcost34-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture {
        periods: dir.join("periods.csv"),
        states: dir.join("states.csv"),
        journal: dir.join("journal.csv"),
        accounts: dir.join("accounts.csv"),
        rates: dir.join("rates.csv"),
        formats: dir.join("formats.csv"),
        centers: dir.join("centers.csv"),
        dir,
    };
    fs::write(&fixture.periods, "month,status\n").unwrap();
    fs::write(
        &fixture.states,
        concat!(
            "date,subjournal,voucher,status,finalized_hash\n",
            "2024-01-10,00,000001,P,\n",
            "2024-02-12,00,000002,P,\n",
            "2024-03-05,00,000003,P,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.accounts,
        concat!(
            "code,name,type,cost_format,requires_cost_center\n",
            "101,Caja,A,,false\n",
            "60101,Papelería,G,5100,true\n",
            "60102,Materiales,G,5100,true\n",
            "60201,Servicios,G,5200,true\n",
            "60301,Viajes,G,5300,true\n",
            "65101,Otros gastos,G,,true\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.journal,
        concat!(
            "date,subjournal,voucher,currency,account,side,amount,cost_center\n",
            "2024-01-10,00,000001,MN,60101,D,30.00,010\n",
            "2024-01-10,00,000001,MN,60101,H,5.00,010\n",
            "2024-01-10,00,000001,MN,60102,D,20.00,011\n",
            "2024-01-10,00,000001,MN,60201,D,15.00,020\n",
            "2024-01-10,00,000001,MN,60301,D,40.00,030\n",
            "2024-01-10,00,000001,MN,65101,D,7.00,010\n",
            "2024-01-10,00,000001,MN,101,D,5.00,\n",
            "2024-01-10,00,000001,MN,101,H,112.00,\n",
            "2024-01-10,00,000001,US,60101,D,10.00,010\n",
            "2024-01-10,00,000001,US,101,H,10.00,\n",
            "2024-02-12,00,000002,MN,60101,D,12.00,010\n",
            "2024-02-12,00,000002,MN,60201,D,8.00,020\n",
            "2024-02-12,00,000002,MN,101,H,20.00,\n",
            "2024-03-05,00,000003,MN,60101,D,99.00,010\n",
            "2024-03-05,00,000003,MN,101,H,99.00,\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.rates,
        concat!(
            "date,currency,buy,sell\n",
            "2024-01-01,US,3.70,3.80\n",
            "2024-01-31,US,3.70,3.80\n",
            "2024-02-01,US,3.70,3.80\n",
            "2024-02-29,US,3.70,3.80\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.formats,
        concat!(
            "table,code,name\n",
            "12,5100,Materiales de oficina\n",
            "12,5200,Servicios\n",
            "12,5300,Viajes\n",
            "13,5100,Other table\n",
        ),
    )
    .unwrap();
    fs::write(
        &fixture.centers,
        concat!(
            "code,name\n",
            "010,Administración\n",
            "011,Operaciones\n",
            "020,Ventas\n",
            "030,Proyectos\n",
        ),
    )
    .unwrap();

    for voucher in ["000001", "000002"] {
        let mut states = Vec::new();
        comprobantes::finalizar(
            &fixture.periods,
            &fixture.states,
            &fixture.journal,
            &fixture.accounts,
            "00",
            voucher,
            Some(&fixture.centers),
            None,
            None,
            &mut states,
        )
        .unwrap();
        fs::write(&fixture.states, states).unwrap();
    }
    for month in ["2024-01", "2024-02"] {
        let mut periods = Vec::new();
        consolidacion::previo(
            &fixture.periods,
            &fixture.states,
            &fixture.journal,
            &fixture.accounts,
            &fixture.rates,
            month,
            Some(&fixture.centers),
            None,
            None,
            &mut periods,
        )
        .unwrap();
        fs::write(&fixture.periods, periods).unwrap();
    }
    fixture
}

fn emit(
    fixture: &Fixture,
    month: &str,
    currency: &str,
    centers: Centers,
) -> Result<String, String> {
    let mut out = Vec::new();
    ctcost34::emitir(
        &fixture.periods,
        &fixture.states,
        &fixture.journal,
        &fixture.accounts,
        &fixture.rates,
        &fixture.formats,
        &fixture.centers,
        month,
        currency,
        centers,
        None,
        None,
        &mut out,
    )
    .map_err(|error| error.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

fn compile_report(fixture: &Fixture, name: &str, csv: &str, inputs: &[(&str, &str)]) {
    if !Command::new("typst")
        .arg("--version")
        .output()
        .is_ok_and(|result| result.status.success())
    {
        eprintln!("skipping the ctcost34.typ compile: typst is not installed");
        return;
    }
    let data = fixture.dir.join(format!("{name}.csv"));
    let pdf = fixture.dir.join(format!("{name}.pdf"));
    fs::write(&data, csv).unwrap();
    let mut command = Command::new("typst");
    command
        .args(["compile", "--root", "/", "--input"])
        .arg(format!("data={}", data.display()));
    for (key, value) in inputs {
        command.arg("--input").arg(format!("{key}={value}"));
    }
    let report = command
        .arg(format!(
            "{}/reports/ctcost34.typ",
            env!("CARGO_MANIFEST_DIR")
        ))
        .arg(&pdf)
        .output()
        .unwrap();
    assert!(
        report.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&report.stderr)
    );
    assert!(fs::metadata(pdf).unwrap().len() > 0, "{name}: empty PDF");
}

#[test]
fn consolidates_year_to_month_activity_by_center_level_rubric_and_account() {
    let fixture = fixture();
    let cases: [(&str, &str, Centers, &[(&str, &str)], &str); 3] = [
        (
            "mn_range_level_two",
            "MN",
            Centers {
                start: "010",
                end: "020",
                level: 2,
            },
            &[
                ("center-start", "010"),
                ("center-end", "020"),
                ("center-level", "2"),
            ],
            concat!(
                "2024-02,MN,010,020,2,01,,5100,Materiales de oficina,60101,Papelería,2024-01,30.00,5.00\n",
                "2024-02,MN,010,020,2,01,,5100,Materiales de oficina,60101,Papelería,2024-02,12.00,0.00\n",
                "2024-02,MN,010,020,2,01,,5100,Materiales de oficina,60102,Materiales,2024-01,20.00,0.00\n",
                "2024-02,MN,010,020,2,02,,5200,Servicios,60201,Servicios,2024-01,15.00,0.00\n",
                "2024-02,MN,010,020,2,02,,5200,Servicios,60201,Servicios,2024-02,8.00,0.00\n",
            ),
        ),
        (
            "mn_range_level_three",
            "MN",
            Centers {
                start: "010",
                end: "011",
                level: 3,
            },
            &[
                ("center-start", "010"),
                ("center-end", "011"),
                ("center-level", "3"),
            ],
            concat!(
                "2024-02,MN,010,011,3,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-01,30.00,5.00\n",
                "2024-02,MN,010,011,3,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-02,12.00,0.00\n",
                "2024-02,MN,010,011,3,011,Operaciones,5100,Materiales de oficina,60102,Materiales,2024-01,20.00,0.00\n",
            ),
        ),
        (
            "us_range_level_three",
            "US",
            Centers {
                start: "010",
                end: "030",
                level: 3,
            },
            &[
                ("center-start", "010"),
                ("center-end", "030"),
                ("center-level", "3"),
            ],
            "2024-02,US,010,030,3,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-01,10.00,0.00\n",
        ),
    ];
    for (name, currency, centers, inputs, rows) in cases {
        let csv = emit(&fixture, "2024-02", currency, centers)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(csv, format!("{HEADER}{rows}"), "{name}");
        let mut report_inputs = vec![("month", "2024-02"), ("currency", currency)];
        report_inputs.extend_from_slice(inputs);
        compile_report(&fixture, name, &csv, &report_inputs);
    }
}

#[test]
fn rejects_invalid_selections_and_unconsolidated_months() {
    let fixture = fixture();
    let range = Centers {
        start: "010",
        end: "020",
        level: 2,
    };
    let cases = [
        (
            "reversed_range",
            "2024-02",
            "MN",
            Centers {
                start: "020",
                end: "010",
                level: 2,
            },
            "cost center start must not be greater than end",
        ),
        (
            "unknown_endpoint",
            "2024-02",
            "MN",
            Centers {
                start: "010",
                end: "099",
                level: 2,
            },
            "cost center range endpoints must exist in the cost-center CSV",
        ),
        (
            "invalid_center_level_low",
            "2024-02",
            "MN",
            Centers {
                start: "010",
                end: "020",
                level: 0,
            },
            "cost center level must be between 1 and 5 characters",
        ),
        (
            "unsupported_currency",
            "2024-02",
            "EU",
            range,
            "currency must be MN or US",
        ),
        (
            "unconsolidated_month",
            "2024-03",
            "MN",
            range,
            "accounting month 2024-03 has not been consolidated",
        ),
    ];
    for (name, month, currency, centers, expected) in cases {
        assert_eq!(
            emit(&fixture, month, currency, centers).err().as_deref(),
            Some(expected),
            "{name}"
        );
    }
}
