use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctlibr101, ctlibr102, ctlibr1013},
    vouchers::column,
};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 9] = [
    "record_type",
    "year",
    "currency",
    "rubric",
    "name",
    "calculation_type",
    "formula",
    "value",
    "scope",
];

const FILTER_CODES: [&str; 6] = ["01", "02", "03", "041", "042", "043"];
const FORMULAS: [(&str, &str, &str); 3] = [
    ("04", "4. Gastos de Producción Indirectos", "041+042+043"),
    (
        "05",
        "Total Consumo en la Producción",
        "01+02+03+041+042+043",
    ),
    ("08", "Costo de Producción", "05+06-07"),
];
const FIXED_RUBRICS: [(&str, &str); 6] = [
    ("01", "1. Materiales y Suministros Directos"),
    ("02", "2. Mano de Obra Directa"),
    ("03", "3. Otros Costos Directos"),
    ("041", "4.1. Materiales y Suministros Indirectos"),
    ("042", "4.2. Mano de Obra Indirecta"),
    ("043", "4.3. Otros Gastos de Producción Indirectos"),
];

pub fn plantilla_rubros(out: impl Write) -> Result<(), Box<dyn Error>> {
    let rubrics = FIXED_RUBRICS
        .into_iter()
        .map(|(code, name)| ctlibr101::Rubric {
            code: code.to_owned(),
            name: name.to_owned(),
            calculation_type: "FIL".to_owned(),
            formula: String::new(),
            subjournals: "*".to_owned(),
            accounts: "*".to_owned(),
        });
    ctlibr101::write_rubrics(rubrics, out)
}

struct WorkInProcess {
    opening: i128,
    closing: i128,
}

struct ReportRow<'a> {
    code: &'a str,
    name: &'a str,
    calculation_type: &'a str,
    formula: &'a str,
    value: i128,
}

pub fn emitir(
    rubric_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    inventory_path: &Path,
    year: &str,
    currency: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctlibr102::validate_selection(year, currency)?;
    let configured = ctlibr101::load(rubric_path)?;
    let filters = select_filter_rubrics(&configured)?;
    let monthly = ctlibr102::calcular_valores_mensuales(
        &filters,
        journal_path,
        accounts_path,
        year,
        currency,
    )?;
    let work_in_process = load_work_in_process(inventory_path, year, currency)?;
    let mut values = HashMap::<String, i128>::new();
    for code in FILTER_CODES {
        let months = monthly
            .get(code)
            .ok_or_else(|| format!("missing monthly cost rubric {code}"))?;
        let total = months.iter().try_fold(0_i128, |total, month| {
            total
                .checked_add(*month)
                .ok_or("annual cost total overflow")
        })?;
        values.insert(code.to_owned(), total);
    }

    let formula_04 = ctlibr1013::evaluate_formula(FORMULAS[0].2, &values)?;
    values.insert("04".to_owned(), formula_04);
    let formula_05 = ctlibr1013::evaluate_formula(FORMULAS[1].2, &values)?;
    values.insert("05".to_owned(), formula_05);
    values.insert("06".to_owned(), work_in_process.opening);
    values.insert("07".to_owned(), work_in_process.closing);
    let formula_08 = ctlibr1013::evaluate_formula(FORMULAS[2].2, &values)?;
    values.insert("08".to_owned(), formula_08);

    let rows = [
        ReportRow {
            code: "01",
            name: configured_name(&configured, "01", FIXED_RUBRICS[0].1),
            calculation_type: "FIL",
            formula: "",
            value: values["01"],
        },
        ReportRow {
            code: "02",
            name: configured_name(&configured, "02", FIXED_RUBRICS[1].1),
            calculation_type: "FIL",
            formula: "",
            value: values["02"],
        },
        ReportRow {
            code: "03",
            name: configured_name(&configured, "03", FIXED_RUBRICS[2].1),
            calculation_type: "FIL",
            formula: "",
            value: values["03"],
        },
        ReportRow {
            code: "04",
            name: FORMULAS[0].1,
            calculation_type: "FOR",
            formula: FORMULAS[0].2,
            value: values["04"],
        },
        ReportRow {
            code: "041",
            name: configured_name(&configured, "041", FIXED_RUBRICS[3].1),
            calculation_type: "FIL",
            formula: "",
            value: values["041"],
        },
        ReportRow {
            code: "042",
            name: configured_name(&configured, "042", FIXED_RUBRICS[4].1),
            calculation_type: "FIL",
            formula: "",
            value: values["042"],
        },
        ReportRow {
            code: "043",
            name: configured_name(&configured, "043", FIXED_RUBRICS[5].1),
            calculation_type: "FIL",
            formula: "",
            value: values["043"],
        },
        ReportRow {
            code: "05",
            name: FORMULAS[1].1,
            calculation_type: "FOR",
            formula: FORMULAS[1].2,
            value: values["05"],
        },
        ReportRow {
            code: "06",
            name: "Inventario Inicial de Productos en Proceso",
            calculation_type: "IMPORTE",
            formula: "",
            value: values["06"],
        },
        ReportRow {
            code: "07",
            name: "Inventario Final de Productos en Proceso",
            calculation_type: "IMPORTE",
            formula: "",
            value: values["07"],
        },
        ReportRow {
            code: "08",
            name: FORMULAS[2].1,
            calculation_type: "FOR",
            formula: FORMULAS[2].2,
            value: values["08"],
        },
    ];
    write_workpaper(&rows, year, currency, &mut out)
}

fn select_filter_rubrics(
    configured: &[ctlibr101::Rubric],
) -> Result<Vec<ctlibr101::Rubric>, Box<dyn Error>> {
    let mut selected = Vec::with_capacity(FILTER_CODES.len());
    for code in FILTER_CODES {
        let rubric = configured
            .iter()
            .find(|rubric| rubric.code == code)
            .ok_or_else(|| format!("missing Format 10.3 filter rubric {code}"))?;
        if rubric.calculation_type != "FIL" {
            return Err(format!("Format 10.3 rubric {code} must use FIL filters").into());
        }
        selected.push(rubric.clone());
    }
    Ok(selected)
}

fn configured_name<'a>(
    configured: &'a [ctlibr101::Rubric],
    code: &str,
    fallback: &'a str,
) -> &'a str {
    configured
        .iter()
        .find(|rubric| rubric.code == code)
        .map(|rubric| rubric.name.as_str())
        .unwrap_or(fallback)
}

fn load_work_in_process(
    path: &Path,
    year: &str,
    currency: &str,
) -> Result<WorkInProcess, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let row_year = column(&headers, "year")?;
    let row_currency = column(&headers, "currency")?;
    let opening = column(&headers, "initial_wip")?;
    let closing = column(&headers, "final_wip")?;
    let mut selected = None;
    for row in reader.records() {
        let row = row?;
        if &row[row_year] != year || &row[row_currency] != currency {
            continue;
        }
        if selected.is_some() {
            return Err(format!("duplicate work-in-process values for {year} {currency}").into());
        }
        selected = Some(WorkInProcess {
            opening: cents(&row[opening])?,
            closing: cents(&row[closing])?,
        });
    }
    selected.ok_or_else(|| format!("missing work-in-process values for {year} {currency}").into())
}

fn write_workpaper(
    rows: &[ReportRow<'_>],
    year: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(["criteria", year, currency, "", "", "", "", "", "partial"])?;
    for row in rows {
        writer.write_record([
            "detail".to_owned(),
            year.to_owned(),
            currency.to_owned(),
            row.code.to_owned(),
            row.name.to_owned(),
            row.calculation_type.to_owned(),
            row.formula.to_owned(),
            money(row.value),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
