use super::ventas::{Table, formula_value, number, round0};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const WORKPAPER_FIELDS: [&str; 6] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
    "parity",
];

const INPUT_CASILLAS: [u32; 7] = [131, 178, 172, 169, 900, 901, 312];

type Casilla = (u32, &'static str, f64);

pub fn calcular(
    period: &str,
    previous_path: &Path,
    formula_headers_path: &Path,
    formula_details_path: &Path,
    journal_details_path: &Path,
    current_paths: &[&Path],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let previous_period = previous_period(period)?;
    let previous = if let Some(previous_period) = previous_period.as_deref() {
        if previous_path == Path::new("-") {
            return Err(
                format!("CTLQID previous-period export is required for {previous_period}").into(),
            );
        }
        read_casillas(
            &Table::read(previous_path)?,
            previous_period,
            &[184, 164, 165, 304],
        )?
    } else {
        HashMap::new()
    };
    let mut current = HashMap::new();
    for path in current_paths {
        let table = Table::read(path)?;
        let rows = read_casillas(&table, period, &INPUT_CASILLAS)?;
        for (code, value) in rows {
            if current.insert(code, value).is_some() {
                return Err(format!(
                    "CTTRI01 stage workpapers contain duplicate casilla {code} for {period}"
                )
                .into());
            }
        }
    }

    let formula_headers = Table::read(formula_headers_path)?;
    let formula_details = Table::read(formula_details_path)?;
    let journal_details = Table::read(journal_details_path)?;
    let formula = |code| {
        formula_value(
            period,
            code,
            &formula_headers,
            &formula_details,
            &journal_details,
        )
    };
    let casillas = calculate_casillas(&current, &previous, &formula)?;
    write_workpaper(period, &casillas, out)
}

fn calculate_casillas<F>(
    current: &HashMap<u32, f64>,
    previous: &HashMap<u32, f64>,
    formula: &F,
) -> Result<Vec<Casilla>, Box<dyn Error>>
where
    F: Fn(u16) -> Result<f64, Box<dyn Error>>,
{
    let previous_184 = previous.get(&184).copied().unwrap_or(0.0);
    let previous_164 = previous.get(&164).copied().unwrap_or(0.0);
    let previous_165 = previous.get(&165).copied().unwrap_or(0.0);
    let previous_304 = previous.get(&304).copied().unwrap_or(0.0);

    let casilla_145 = if previous_184 < 0.0 {
        previous_184
    } else {
        0.0
    };
    let casilla_168 = if previous_164 > 0.0 {
        previous_164 * -1.0
    } else {
        0.0
    };
    let casilla_176 = if previous_165 > 0.0 {
        previous_165 * -1.0
    } else {
        0.0
    };
    let casilla_185 = formula(185)?;
    let casilla_187 = formula(187)?;
    let casilla_302 = current.get(&312).copied().unwrap_or(0.0);
    let casilla_303 = if previous_304 < 0.0 {
        previous_304
    } else {
        0.0
    };
    let casilla_305 = formula(305)?;
    let casilla_328 = formula(328)?;
    let casilla_306 = formula(306)?;
    let casilla_317 = formula(317)?;
    let casilla_319 = formula(319)?;

    let casilla_140 = round0(
        current.get(&131).copied().unwrap_or(0.0)
            - current.get(&178).copied().unwrap_or(0.0)
            - current.get(&172).copied().unwrap_or(0.0)
            - current.get(&169).copied().unwrap_or(0.0),
    );
    let casilla_184 = round0(casilla_140 + casilla_145);
    let casilla_171 = negative_if_positive(current.get(&900).copied().unwrap_or(0.0));
    let casilla_164 = if casilla_184 > 0.0 {
        let remaining = round0(casilla_184 - (casilla_171.abs() + casilla_168.abs()));
        if remaining >= 0.0 {
            0.0
        } else {
            remaining.abs()
        }
    } else {
        round0(casilla_171 + casilla_168).abs()
    };
    let casilla_179 = negative_if_positive(current.get(&901).copied().unwrap_or(0.0));
    let casilla_165 = if casilla_164 > 0.0 || casilla_184 <= 0.0 {
        (casilla_179 + casilla_176).abs()
    } else {
        let remaining = casilla_184
            - (casilla_171.abs() + casilla_168.abs() + casilla_179.abs() + casilla_176.abs());
        if remaining >= 0.0 {
            0.0
        } else {
            round0(remaining).abs()
        }
    };
    let debt_before_interest = casilla_184
        - (casilla_171.abs()
            + casilla_168.abs()
            + casilla_179.abs()
            + casilla_176.abs()
            + casilla_185.abs());
    let casilla_188 = if casilla_184 <= 0.0 {
        0.0
    } else if round0(casilla_184 - (casilla_171.abs() + casilla_168.abs())) > 0.0 {
        if round0(debt_before_interest) > 0.0 {
            round0(debt_before_interest + casilla_187.abs())
        } else {
            0.0
        }
    } else {
        0.0
    };

    let casilla_304 = casilla_302 - casilla_303.abs();
    let casilla_324 = if casilla_304 <= 0.0 {
        0.0
    } else if round0(casilla_304 - (0.0_f64.abs() + 0.0_f64.abs())) > 0.0 {
        let remaining = round0(
            casilla_304
                - (casilla_305.abs() + casilla_328.abs() + casilla_306.abs() + casilla_317.abs())
                + casilla_319,
        );
        if remaining > 0.0 { remaining } else { 0.0 }
    } else {
        0.0
    };
    let casilla_905 = casilla_188 + casilla_324;

    Ok(vec![
        (
            145,
            "031 D 1 Saldo a Favor del Periodo Anterior",
            casilla_145,
        ),
        (
            168,
            "034 D 1 Percep. declaradas en periodos anteriores",
            casilla_168,
        ),
        (
            176,
            "037 D 1 Retenciones declaradas en periodos anteriores",
            casilla_176,
        ),
        (185, "042 D 1 Pagos previos", casilla_185),
        (187, "043 D 1 Interés Moratorio", casilla_187),
        (302, "030 D 2", casilla_302),
        (303, "031 D 2", casilla_303),
        (326, "036 D 2", 0.0),
        (327, "037 D 2", 0.0),
        (
            305,
            "039 D 2 Compensación saldo a favor del exportador",
            casilla_305,
        ),
        (
            328,
            "040 D 2 Impuesto Temp. Activos Netos (Ley Nro 28424)",
            casilla_328,
        ),
        (
            306,
            "041 D 2 Otros créditos permitidos por ley",
            casilla_306,
        ),
        (317, "042 D 2", casilla_317),
        (319, "043 D 2", casilla_319),
        (
            140,
            "030 D 1 Impuesto Resultante o Saldo a Favor",
            casilla_140,
        ),
        (184, "032 D 1 Tributo a Pagar o Saldo a favor", casilla_184),
        (
            171,
            "033 D 1 Percepciones declaradas en el período",
            casilla_171,
        ),
        (
            164,
            "035 D 1 Saldo de percepciones no aplicados",
            casilla_164,
        ),
        (
            179,
            "036 D 1 Retenciones declaradas en el período",
            casilla_179,
        ),
        (
            165,
            "038 D 1 Saldo de retenciones no aplicados",
            casilla_165,
        ),
        (188, "044 D 1 Total deuda tributaria", casilla_188),
        (304, "032 D 2", casilla_304),
        (324, "044 D 2", casilla_324),
        (905, "045 D 1 IMPORTE A PAGAR", casilla_905),
    ])
}

fn negative_if_positive(value: f64) -> f64 {
    if value > 0.0 { value * -1.0 } else { value }
}

fn previous_period(period: &str) -> Result<Option<String>, Box<dyn Error>> {
    let month = period[4..].parse::<u8>()?;
    if month == 1 {
        Ok(None)
    } else {
        Ok(Some(format!("{}{:02}", &period[..4], month - 1)))
    }
}

fn read_casillas(
    table: &Table,
    period: &str,
    casillas: &[u32],
) -> Result<HashMap<u32, f64>, Box<dyn Error>> {
    let period_column = table.index("LQ_DPERIODO")?;
    let code_column = table.index("LQ_DCODRUB")?;
    let amount_column = table.index("LQ_DIMPMN")?;
    let mut values = HashMap::new();
    for (index, row) in table.rows.iter().enumerate() {
        if row[period_column].trim() != period {
            continue;
        }
        let Ok(code) = row[code_column].trim().parse::<u32>() else {
            continue;
        };
        if !casillas.contains(&code) {
            continue;
        }
        let value = number(row, amount_column, "CTLQID", index + 2, "LQ_DIMPMN", 0.0)?;
        if values.insert(code, value).is_some() {
            return Err(format!("CTLQID has duplicate casilla {code} for {period}").into());
        }
    }
    Ok(values)
}

fn write_workpaper(
    period: &str,
    casillas: &[Casilla],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(WORKPAPER_FIELDS)?;
    for &(code, label, value) in casillas {
        let observation = label.get(..7).unwrap_or(label);
        let description = label.get(8..).unwrap_or("");
        writer.write_record([
            period.to_owned(),
            code.to_string(),
            description.to_owned(),
            format!("{value:.5}"),
            observation.to_owned(),
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
