use super::ventas::{Table, number, round0};
use csv::StringRecord;
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const WORKPAPER_FIELDS: [&str; 6] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
    "parity",
];

const SALES_BASES: [u32; 9] = [100, 102, 160, 162, 106, 127, 105, 109, 112];

type Casilla = (u32, &'static str, f64);

pub fn calcular(
    period: &str,
    regime: &str,
    company: &str,
    general_tables_path: &Path,
    sales_workpaper_path: &Path,
    factors_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let company = validate_company(company)?;
    let month = period[4..].parse::<u8>()?;
    let general_tables = Table::read(general_tables_path)?;
    let sales_workpaper = Table::read(sales_workpaper_path)?;
    let factors = Table::read(factors_path)?;

    let table_values = read_table_values(&general_tables, regime)?;
    let prior_factors = load_factors(&factors, company, month)?;
    let workpaper = Workpaper::read(&sales_workpaper, period)?;
    let casillas = calculate_casillas(&workpaper, table_values, prior_factors);
    write_workpaper(period, &casillas, out)
}

pub fn guardar(
    period: &str,
    company: &str,
    workpaper_path: &Path,
    factors_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let company = validate_company(company)?;
    let month = period[4..].parse::<u8>()?;
    let workpaper = Table::read(workpaper_path)?;
    let factors = Table::read(factors_path)?;
    let values = Workpaper::read(&workpaper, period)?;
    let fields = FactorFields::new(&factors)?;
    let saved = [
        values.require(3801, period)?,
        values.require(3802, period)?,
        values.require(3803, period)?,
        values.require(380, period)?,
        values.require(315, period)?,
    ];

    let target_period = month.to_string();
    let matching_rows = factors
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            row[fields.company].trim() == company && row[fields.period].trim() == target_period
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if matching_rows.len() > 1 {
        return Err(format!(
            "CTFACR contains duplicate CODCIA={company} PERIODO={target_period} rows"
        )
        .into());
    }

    let replacement = factor_row(&factors.headers, company, &target_period, saved, &fields)?;
    let mut rows = factors.rows;
    if let Some(index) = matching_rows.first().copied() {
        rows[index] = replacement;
    } else {
        rows.push(replacement);
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&factors.headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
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

fn calculate_casillas(
    workpaper: &Workpaper,
    table_values: TableValues,
    prior_factors: PriorFactors,
) -> Vec<Casilla> {
    let base = round0(
        SALES_BASES
            .iter()
            .map(|code| workpaper.value(*code).unwrap_or(0.0))
            .sum(),
    )
    .max(0.0);
    let rate = table_values.rate;
    let expense_factor = table_values.factor;
    let deductible_amount = workpaper
        .value(3801)
        .unwrap_or(prior_factors.deductible_amount);
    let net_income = workpaper.value(3802).unwrap_or(prior_factors.net_income);
    let coefficient = if net_income > 0.0 {
        let factor = if expense_factor > 0.0 {
            expense_factor
        } else {
            1.0
        };
        round4(deductible_amount / net_income * factor)
    } else {
        0.0
    };
    let rate_fraction = rate / 100.0;
    let payment_coefficient = if coefficient > rate_fraction {
        coefficient
    } else {
        round4(rate_fraction)
    };

    vec![
        (301, "028 R 1 INGRESO NETO - Base", base),
        (3801, "", deductible_amount),
        (3802, "", net_income),
        (3803, "", expense_factor),
        (315, "027 R 1 Porcentaje - Art. 85º inc. b)", rate),
        (380, "026 R 1 Coeficiente - Art. 85º inc. a)", coefficient),
        (902, "", payment_coefficient),
        (312, "028 R 2", round0(base * payment_coefficient)),
        (904, "", 0.0),
    ]
}

fn read_table_values(tables: &Table, regime: &str) -> Result<TableValues, Box<dyn Error>> {
    let code = tables.index("TCOD")?;
    let key = tables.index("TCLAVE")?;
    let description = tables.index("TDESCRI")?;
    let factor = table_value(tables, code, key, description, "FCT")?;
    let mut rate = table_value(tables, code, key, description, &format!("R{regime}"))?;
    if rate == 0.0 {
        rate = 1.5;
    }
    Ok(TableValues { factor, rate })
}

fn table_value(
    tables: &Table,
    code_index: usize,
    key_index: usize,
    description_index: usize,
    key: &str,
) -> Result<f64, Box<dyn Error>> {
    let matching = tables
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row[code_index].trim() == "LI" && row[key_index].trim() == key)
        .collect::<Vec<_>>();
    if matching.len() > 1 {
        return Err(format!("CTTABL contains duplicate LI/{key} rows").into());
    }
    let Some((_, row)) = matching.first() else {
        return Ok(0.0);
    };
    Ok(legacy_val(&fixed_text(
        &row[description_index],
        29,
        if key == "FCT" { 8 } else { 6 },
    )))
}

fn fixed_text(value: &str, skip: usize, take: usize) -> String {
    value.chars().skip(skip).take(take).collect::<String>()
}

fn legacy_val(value: &str) -> f64 {
    let mut parsed = String::new();
    let mut has_digit = false;
    let mut has_decimal = false;
    for ch in value.trim_start().chars() {
        if (ch == '+' || ch == '-') && parsed.is_empty() {
            parsed.push(ch);
        } else if ch.is_ascii_digit() {
            parsed.push(ch);
            has_digit = true;
        } else if ch == '.' && !has_decimal {
            parsed.push(ch);
            has_decimal = true;
        } else {
            break;
        }
    }
    if has_digit {
        parsed.parse::<f64>().unwrap_or(0.0)
    } else {
        0.0
    }
}

fn load_factors(factors: &Table, company: &str, month: u8) -> Result<PriorFactors, Box<dyn Error>> {
    let fields = FactorFields::new(factors)?;
    let mut company_periods = HashMap::<u8, PriorFactors>::new();
    let mut any_company_row = false;
    let mut latest_prior_period = None;
    for (index, row) in factors.rows.iter().enumerate() {
        let row_month = row[fields.period].trim().parse::<u8>().map_err(|error| {
            format!(
                "CTFACR row {} field PERIODO is not an integer: {error}",
                index + 2
            )
        })?;
        if !(1..=12).contains(&row_month) {
            return Err(format!("CTFACR row {} has PERIODO outside 1..12", index + 2).into());
        }
        if row_month < month {
            latest_prior_period = Some(latest_prior_period.unwrap_or(0).max(row_month));
        }
        if row[fields.company].trim() == company {
            any_company_row = true;
            let value = PriorFactors {
                deductible_amount: number(
                    row,
                    fields.deductible_amount,
                    "CTFACR",
                    index + 2,
                    "IMPDET",
                    0.0,
                )?,
                net_income: number(row, fields.net_income, "CTFACR", index + 2, "INGNET", 0.0)?,
            };
            if company_periods.insert(row_month, value).is_some() {
                return Err(format!(
                    "CTFACR contains duplicate CODCIA={company} PERIODO={row_month} rows"
                )
                .into());
            }
        }
    }
    if let Some(current) = company_periods.get(&month) {
        return Ok(*current);
    }
    if !any_company_row {
        return Ok(PriorFactors::default());
    }
    Ok(latest_prior_period
        .and_then(|candidate| company_periods.get(&candidate).copied())
        .unwrap_or_default())
}

fn factor_row(
    headers: &StringRecord,
    company: &str,
    period: &str,
    values: [f64; 5],
    fields: &FactorFields,
) -> Result<StringRecord, Box<dyn Error>> {
    let mut row = vec![String::new(); headers.len()];
    row[fields.company] = format!("{company:<4}");
    row[fields.period] = period.to_owned();
    for (index, value) in values.iter().enumerate() {
        let column = [
            fields.deductible_amount,
            fields.net_income,
            fields.factor,
            fields.coefficient,
            fields.rate,
        ][index];
        if !value.is_finite() || value.abs() >= 100_000_000_000_000.0 {
            return Err(format!("CTFACR value {} exceeds numeric(18,4)", value).into());
        }
        row[column] = format!("{value:.4}");
    }
    Ok(StringRecord::from(row))
}

fn validate_company(company: &str) -> Result<&str, Box<dyn Error>> {
    let company = company.trim();
    if company.is_empty() || company.chars().count() > 4 || company.contains(['\n', '\r']) {
        return Err("CODCIA must contain 1 to 4 characters".into());
    }
    Ok(company)
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round_ties_even() / 10_000.0
}

#[derive(Clone, Copy, Default)]
struct PriorFactors {
    deductible_amount: f64,
    net_income: f64,
}

struct TableValues {
    factor: f64,
    rate: f64,
}

struct Workpaper {
    values: HashMap<u32, f64>,
}

impl Workpaper {
    fn read(table: &Table, period: &str) -> Result<Self, Box<dyn Error>> {
        let period_index = table.index("LQ_DPERIODO")?;
        let code_index = table.index("LQ_DCODRUB")?;
        let amount_index = table.index("LQ_DIMPMN")?;
        let mut values = HashMap::new();
        for (index, row) in table.rows.iter().enumerate() {
            if row[period_index].trim() != period {
                continue;
            }
            let Ok(code) = row[code_index].trim().parse::<u32>() else {
                continue;
            };
            if !SALES_BASES.contains(&code) && ![3801, 3802, 3803, 380, 315].contains(&code) {
                continue;
            }
            let value = number(row, amount_index, "CTLQID", index + 2, "LQ_DIMPMN", 0.0)?;
            if values.insert(code, value).is_some() {
                return Err(format!("CTLQID has duplicate casilla {code} for {period}").into());
            }
        }
        Ok(Self { values })
    }

    fn value(&self, code: u32) -> Option<f64> {
        self.values.get(&code).copied()
    }

    fn require(&self, code: u32, period: &str) -> Result<f64, Box<dyn Error>> {
        self.value(code)
            .ok_or_else(|| format!("CTLQID is missing casilla {code} for {period}").into())
    }
}

struct FactorFields {
    company: usize,
    period: usize,
    deductible_amount: usize,
    net_income: usize,
    factor: usize,
    coefficient: usize,
    rate: usize,
}

impl FactorFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            company: table.index("CODCIA")?,
            period: table.index("PERIODO")?,
            deductible_amount: table.index("IMPDET")?,
            net_income: table.index("INGNET")?,
            factor: table.index("FACTOR")?,
            coefficient: table.index("COEFIC")?,
            rate: table.index("PORCEN")?,
        })
    }
}
