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
    pub mod ctcost30;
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
    ctcost30::{self, Subtotals},
};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const HEADER: &str = "through_month,currency,center_start,center_end,subtotals,paginate,cost_center,cost_center_name,rubric,rubric_name,account,account_name,month,debit,credit\n";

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
        "contable-ctcost30-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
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
            "60001,Uniformes,G,5300,true\n",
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
            "2024-01-10,00,000001,MN,60102,D,20.00,010\n",
            "2024-01-10,00,000001,MN,60001,D,9.00,010\n",
            "2024-01-10,00,000001,MN,60102,D,25.00,011\n",
            "2024-01-10,00,000001,MN,60201,D,15.00,011\n",
            "2024-01-10,00,000001,MN,60301,D,40.00,030\n",
            "2024-01-10,00,000001,MN,65101,D,7.00,010\n",
            "2024-01-10,00,000001,MN,101,D,5.00,\n",
            "2024-01-10,00,000001,MN,101,H,146.00,\n",
            "2024-01-10,00,000001,US,60101,D,10.00,010\n",
            "2024-01-10,00,000001,US,101,H,10.00,\n",
            "2024-02-12,00,000002,MN,60101,D,12.00,010\n",
            "2024-02-12,00,000002,MN,60201,D,8.00,020\n",
            "2024-02-12,00,000002,MN,60201,H,3.00,020\n",
            "2024-02-12,00,000002,MN,101,H,17.00,\n",
            "2024-02-12,00,000002,US,60201,D,5.00,011\n",
            "2024-02-12,00,000002,US,101,H,5.00,\n",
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
    start: &str,
    end: &str,
    subtotals: Subtotals,
    paginate: &str,
) -> Result<String, String> {
    let mut out = Vec::new();
    ctcost30::emitir(
        &fixture.periods,
        &fixture.states,
        &fixture.journal,
        &fixture.accounts,
        &fixture.rates,
        &fixture.formats,
        &fixture.centers,
        month,
        currency,
        start,
        end,
        subtotals,
        paginate,
        None,
        None,
        &mut out,
    )
    .map_err(|error| error.to_string())?;
    Ok(String::from_utf8(out).unwrap())
}

fn available(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .output()
        .is_ok_and(|result| result.status.success())
}

fn pdf_text(pdf: &std::path::Path) -> String {
    let output = Command::new("pdftotext")
        .args(["-layout"])
        .arg(pdf)
        .arg("-")
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn compile_report(fixture: &Fixture, name: &str, csv: &str, inputs: &[(&str, &str)]) {
    if !available("typst", &["--version"]) {
        eprintln!("skipping the ctcost30.typ compile: typst is not installed");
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
            "{}/reports/ctcost30.typ",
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
fn compares_year_to_month_activity_by_center_rubric_and_account() {
    let fixture = fixture();
    let cases: [(&str, &str, Subtotals, &str, &str); 3] = [
        (
            "mn_rubric_paginated",
            "MN",
            Subtotals::Rubric,
            "S",
            concat!(
                "2024-02,MN,010,020,rubric,S,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-01,30.00,5.00\n",
                "2024-02,MN,010,020,rubric,S,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-02,12.00,0.00\n",
                "2024-02,MN,010,020,rubric,S,010,Administración,5100,Materiales de oficina,60102,Materiales,2024-01,20.00,0.00\n",
                "2024-02,MN,010,020,rubric,S,010,Administración,5300,Viajes,60001,Uniformes,2024-01,9.00,0.00\n",
                "2024-02,MN,010,020,rubric,S,011,Operaciones,5100,Materiales de oficina,60102,Materiales,2024-01,25.00,0.00\n",
                "2024-02,MN,010,020,rubric,S,011,Operaciones,5200,Servicios,60201,Servicios,2024-01,15.00,0.00\n",
                "2024-02,MN,010,020,rubric,S,020,Ventas,5200,Servicios,60201,Servicios,2024-02,8.00,3.00\n",
            ),
        ),
        (
            "mn_account_unpaginated",
            "MN",
            Subtotals::Account,
            "N",
            concat!(
                "2024-02,MN,010,020,account,N,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-01,30.00,5.00\n",
                "2024-02,MN,010,020,account,N,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-02,12.00,0.00\n",
                "2024-02,MN,010,020,account,N,010,Administración,5100,Materiales de oficina,60102,Materiales,2024-01,20.00,0.00\n",
                "2024-02,MN,010,020,account,N,010,Administración,5300,Viajes,60001,Uniformes,2024-01,9.00,0.00\n",
                "2024-02,MN,010,020,account,N,011,Operaciones,5100,Materiales de oficina,60102,Materiales,2024-01,25.00,0.00\n",
                "2024-02,MN,010,020,account,N,011,Operaciones,5200,Servicios,60201,Servicios,2024-01,15.00,0.00\n",
                "2024-02,MN,010,020,account,N,020,Ventas,5200,Servicios,60201,Servicios,2024-02,8.00,3.00\n",
            ),
        ),
        (
            "us_rubric",
            "US",
            Subtotals::Rubric,
            "N",
            concat!(
                "2024-02,US,010,030,rubric,N,010,Administración,5100,Materiales de oficina,60101,Papelería,2024-01,10.00,0.00\n",
                "2024-02,US,010,030,rubric,N,011,Operaciones,5200,Servicios,60201,Servicios,2024-02,5.00,0.00\n",
            ),
        ),
    ];
    for (name, currency, subtotals, paginate, rows) in cases {
        let end = if name == "us_rubric" { "030" } else { "020" };
        let csv = emit(
            &fixture, "2024-02", currency, "010", end, subtotals, paginate,
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(csv, format!("{HEADER}{rows}"), "{name}");
        let subtotals_name = match subtotals {
            Subtotals::Rubric => "rubric",
            Subtotals::Account => "account",
        };
        let report_inputs = [
            ("month", "2024-02"),
            ("currency", currency),
            ("center-start", "010"),
            ("center-end", end),
            ("subtotals", subtotals_name),
            ("paginate", paginate),
        ];
        compile_report(&fixture, name, &csv, &report_inputs);
    }

    if !available("typst", &["--version"]) || !available("pdftotext", &["-v"]) {
        eprintln!("skipping PDF text checks: typst and pdftotext are required");
        return;
    }
    let rubric_text = pdf_text(&fixture.dir.join("mn_rubric_paginated.pdf"));
    let rubric_total = rubric_text
        .lines()
        .find(|line| line.contains("Total rubro 5100"))
        .expect("Total rubro 5100 line");
    for amount in ["50.00", "12.00", "62.00"] {
        assert!(rubric_total.contains(amount), "{rubric_total}");
    }
    let center_total = rubric_text
        .lines()
        .find(|line| line.contains("Total centro 010"))
        .expect("Total centro 010 line");
    for amount in ["59.00", "71.00"] {
        assert!(center_total.contains(amount), "{center_total}");
    }
    let general_total = rubric_text
        .lines()
        .find(|line| line.contains("Total general"))
        .expect("Total general line");
    for amount in ["99.00", "20.00", "119.00"] {
        assert!(general_total.contains(amount), "{general_total}");
    }
    let account_text = pdf_text(&fixture.dir.join("mn_account_unpaginated.pdf"));
    let lower = account_text.find("60001").expect("account 60001");
    let higher = account_text.find("60101").expect("account 60101");
    assert!(
        lower < higher,
        "account subtotals must order accounts by code, not by rubric:\n{account_text}"
    );
}

#[test]
fn rejects_invalid_selections_and_unconsolidated_months() {
    let fixture = fixture();
    let cases = [
        (
            "reversed_range",
            "2024-02",
            "MN",
            "020",
            "010",
            "S",
            "cost center start must not be greater than end",
        ),
        (
            "unknown_endpoint",
            "2024-02",
            "MN",
            "010",
            "099",
            "S",
            "cost center range endpoints must exist in the cost-center CSV",
        ),
        (
            "unsupported_currency",
            "2024-02",
            "EU",
            "010",
            "020",
            "S",
            "currency must be MN or US",
        ),
        (
            "invalid_paginate",
            "2024-02",
            "MN",
            "010",
            "020",
            "yes",
            "paginate-by-center must be S or N",
        ),
        (
            "unconsolidated_month",
            "2024-03",
            "MN",
            "010",
            "020",
            "S",
            "accounting month 2024-03 has not been consolidated",
        ),
    ];
    for (name, month, currency, start, end, paginate, expected) in cases {
        assert_eq!(
            emit(
                &fixture,
                month,
                currency,
                start,
                end,
                Subtotals::Rubric,
                paginate,
            )
            .err()
            .as_deref(),
            Some(expected),
            "{name}"
        );
    }

    fs::write(
        &fixture.formats,
        concat!(
            "table,code,name\n",
            "12,5100,Materiales de oficina\n",
            "12,5200,Servicios\n",
        ),
    )
    .unwrap();
    assert_eq!(
        emit(
            &fixture,
            "2024-02",
            "MN",
            "010",
            "020",
            Subtotals::Rubric,
            "S",
        )
        .err()
        .as_deref(),
        Some("Table 12 has no cost format 5300"),
        "rubric_missing_from_table_12"
    );
}
