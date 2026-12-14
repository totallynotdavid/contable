use super::ventas::{Table, formula_value, number, round0};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

type Casilla = (u32, &'static str, f64);

const OUTPUT_FIELDS: [&str; 5] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
];

const COEFFICIENT_TOTAL_CODES: [u32; 18] = [
    107, 401, 403, 108, 411, 413, 110, 421, 423, 114, 115, 431, 433, 116, 173, 111, 117, 178,
];

pub fn calcular(
    period: &str,
    purchases_path: &Path,
    general_tables_path: &Path,
    formula_headers_path: &Path,
    formula_details_path: &Path,
    journal_details_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let purchases = Table::read(purchases_path)?;
    let general_tables = Table::read(general_tables_path)?;
    let formula_headers = Table::read(formula_headers_path)?;
    let formula_details = Table::read(formula_details_path)?;
    let journal_details = Table::read(journal_details_path)?;

    let casillas = calcular_bases(
        &purchases,
        &general_tables,
        period,
        &formula_headers,
        &formula_details,
        &journal_details,
    )?;

    escribir_workpaper(period, &casillas, out)
}

pub fn liquidar(
    period: &str,
    purchases_path: &Path,
    general_tables_path: &Path,
    formula_headers_path: &Path,
    formula_details_path: &Path,
    journal_details_path: &Path,
    sales_workpaper_path: &Path,
    historical_sales_directory: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    if !historical_sales_directory.is_dir() {
        return Err("CTVENT_DIR must be an existing directory".into());
    }
    let purchases = Table::read(purchases_path)?;
    let general_tables = Table::read(general_tables_path)?;
    let formula_headers = Table::read(formula_headers_path)?;
    let formula_details = Table::read(formula_details_path)?;
    let journal_details = Table::read(journal_details_path)?;
    let mut casillas = calcular_bases(
        &purchases,
        &general_tables,
        period,
        &formula_headers,
        &formula_details,
        &journal_details,
    )?;

    let sales = Table::read(sales_workpaper_path)?;
    let current_sales = leer_casillas_venta(&sales, period)?;
    let history = calcular_coeficiente(period, current_sales, historical_sales_directory)?;
    casillas.extend(history.rows);
    agregar_totales_compras(&mut casillas, &general_tables, history.value)?;

    escribir_workpaper(period, &casillas, out)
}

pub fn coeficiente_plantilla(
    period: &str,
    purchases_workpaper_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let purchases = read_workpaper(purchases_workpaper_path, period)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["period", "casilla", "source_period", "amount"])?;

    for month_slot in 1..=11 {
        let source_period = period_before(period, 12 - month_slot)?;
        for family in 1..=3 {
            let code = 173_000 + family * 100 + month_slot;
            let amount = purchases
                .values
                .get(&code)
                .ok_or_else(|| format!("purchase workpaper is missing casilla {code}"))?;
            writer.write_record([
                period.to_owned(),
                code.to_string(),
                source_period.clone(),
                format!("{:.0}", round0(*amount)),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn coeficiente_aplicar(
    period: &str,
    purchases_workpaper_path: &Path,
    edits_path: &Path,
    general_tables_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let workpaper = read_workpaper(purchases_workpaper_path, period)?;
    let edits = Table::read(edits_path)?;
    let edit_period = edits.index("period")?;
    let edit_code = edits.index("casilla")?;
    let source_period = edits.index("source_period")?;
    let edit_amount = edits.index("amount")?;
    let mut edited = HashMap::new();

    for (index, row) in edits.rows.iter().enumerate() {
        let code_text = row[edit_code].trim();
        let code = code_text.parse::<u32>().map_err(|error| {
            format!(
                "{} row {} has invalid casilla {code_text:?}: {error}",
                edits_path.display(),
                index + 2
            )
        })?;
        let slot = editable_coefficient_slot(code).ok_or_else(|| {
            format!(
                "{} row {} casilla {code} is not an editable CTTRI02 prior-month value",
                edits_path.display(),
                index + 2
            )
        })?;
        if row[edit_period].trim() != period {
            return Err(format!(
                "{} row {} period must be {period}",
                edits_path.display(),
                index + 2
            )
            .into());
        }
        let expected_source_period = period_before(period, 12 - slot)?;
        if row[source_period].trim() != expected_source_period {
            return Err(format!(
                "{} row {} casilla {code} must refer to source period {expected_source_period}",
                edits_path.display(),
                index + 2
            )
            .into());
        }
        let value = number(
            row,
            edit_amount,
            &edits_path.display().to_string(),
            index + 2,
            "amount",
            0.0,
        )?;
        if row[edit_amount].trim().is_empty() {
            return Err(format!("{} row {} has no amount", edits_path.display(), index + 2).into());
        }
        if edited.insert(code, round0(value)).is_some() {
            return Err(format!(
                "{} has duplicate override for casilla {code}",
                edits_path.display()
            )
            .into());
        }
    }

    for slot in 1..=11 {
        for family in 1..=3 {
            let code = 173_000 + family * 100 + slot;
            if !edited.contains_key(&code) {
                return Err(format!(
                    "{} is missing editable casilla {code}",
                    edits_path.display()
                )
                .into());
            }
        }
    }

    let mut monthly_values = workpaper.values.clone();
    monthly_values.extend(edited);
    let coefficient = coefficient_value(&monthly_values)?;
    let mut casillas = monthly_values
        .iter()
        .filter(|(code, _)| !COEFFICIENT_TOTAL_CODES.contains(code))
        .map(|(code, amount)| (*code, "", *amount))
        .collect::<Vec<_>>();
    let general_tables = Table::read(general_tables_path)?;
    agregar_totales_compras(&mut casillas, &general_tables, coefficient)?;

    let recalculated = casillas
        .into_iter()
        .filter(|(code, _, _)| COEFFICIENT_TOTAL_CODES.contains(code))
        .map(|(code, label, amount)| (code, (label, amount)))
        .collect::<HashMap<_, _>>();
    write_adjusted_workpaper(period, &workpaper.rows, &monthly_values, &recalculated, out)
}

struct WorkpaperRow {
    code: u32,
    description: String,
    observation: String,
}

struct PurchaseWorkpaper {
    rows: Vec<WorkpaperRow>,
    values: HashMap<u32, f64>,
}

fn read_workpaper(path: &Path, period: &str) -> Result<PurchaseWorkpaper, Box<dyn Error>> {
    let table = Table::read(path)?;
    let period_column = table.index("LQ_DPERIODO")?;
    let code_column = table.index("LQ_DCODRUB")?;
    let amount_column = table.index("LQ_DIMPMN")?;
    let description_column = table.index("LQ_DESCRIP")?;
    let observation_column = table.index("LQ_DCOBSER")?;
    let mut values = HashMap::new();
    let mut rows = Vec::with_capacity(table.rows.len());
    for (index, row) in table.rows.iter().enumerate() {
        if row[period_column].trim() != period {
            return Err(format!(
                "{} row {} period must be {period}",
                path.display(),
                index + 2
            )
            .into());
        }
        let raw_code = row[code_column].trim();
        let code = raw_code.parse::<u32>().map_err(|error| {
            format!(
                "{} row {} has invalid casilla {raw_code:?}: {error}",
                path.display(),
                index + 2
            )
        })?;
        let amount = number(
            row,
            amount_column,
            &path.display().to_string(),
            index + 2,
            "LQ_DIMPMN",
            0.0,
        )?;
        if values.insert(code, amount).is_some() {
            return Err(format!("{} has duplicate casilla {code}", path.display()).into());
        }
        rows.push(WorkpaperRow {
            code,
            description: row[description_column].to_owned(),
            observation: row[observation_column].to_owned(),
        });
    }
    for slot in 1..=12 {
        for family in 1..=3 {
            let code = 173_000 + family * 100 + slot;
            if !values.contains_key(&code) {
                return Err(format!("{} is missing casilla {code}", path.display()).into());
            }
        }
    }
    Ok(PurchaseWorkpaper { rows, values })
}

fn editable_coefficient_slot(code: u32) -> Option<u32> {
    let family = code / 100;
    let slot = code % 100;
    (1_731..=1_733)
        .contains(&family)
        .then_some(slot)
        .filter(|slot| (1..=11).contains(slot))
}

fn coefficient_value(values: &HashMap<u32, f64>) -> Result<f64, Box<dyn Error>> {
    let mut taxable_and_exported = 0.0;
    let mut non_taxed = 0.0;
    for slot in 1..=12 {
        taxable_and_exported += values
            .get(&(173_100 + slot))
            .ok_or_else(|| format!("purchase workpaper is missing casilla {}", 173_100 + slot))?;
        taxable_and_exported += values
            .get(&(173_200 + slot))
            .ok_or_else(|| format!("purchase workpaper is missing casilla {}", 173_200 + slot))?;
        non_taxed += values
            .get(&(173_300 + slot))
            .ok_or_else(|| format!("purchase workpaper is missing casilla {}", 173_300 + slot))?;
    }
    let denominator = taxable_and_exported + non_taxed;
    Ok(if denominator > 0.0 {
        (taxable_and_exported / denominator * 10_000.0).round_ties_even() / 10_000.0
    } else {
        1.0
    })
}

fn write_adjusted_workpaper(
    period: &str,
    rows: &[WorkpaperRow],
    values: &HashMap<u32, f64>,
    recalculated: &HashMap<u32, (&'static str, f64)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    let mut seen_totals = HashSet::new();
    for row in rows {
        let code = row.code;
        if COEFFICIENT_TOTAL_CODES.contains(&code) {
            let (label, amount) = recalculated
                .get(&code)
                .copied()
                .ok_or_else(|| format!("recalculation did not produce casilla {code}"))?;
            write_workpaper_row(&mut writer, period, code, label, amount)?;
            seen_totals.insert(code);
        } else {
            writer.write_record([
                period.to_owned(),
                format!("{code:03}"),
                row.description.clone(),
                format!("{:.5}", values[&code]),
                row.observation.clone(),
            ])?;
        }
    }
    for code in COEFFICIENT_TOTAL_CODES {
        if seen_totals.contains(&code) {
            continue;
        }
        let (label, amount) = recalculated
            .get(&code)
            .copied()
            .ok_or_else(|| format!("recalculation did not produce casilla {code}"))?;
        write_workpaper_row(&mut writer, period, code, label, amount)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_workpaper_row(
    writer: &mut csv::Writer<impl Write>,
    period: &str,
    code: u32,
    label: &str,
    amount: f64,
) -> Result<(), Box<dyn Error>> {
    let observation = label.get(..7).unwrap_or(label);
    let description = label.get(8..).unwrap_or("");
    writer.write_record([
        period.to_owned(),
        format!("{code:03}"),
        description.to_owned(),
        format!("{amount:.5}"),
        observation.to_owned(),
    ])?;
    Ok(())
}

fn escribir_workpaper(
    period: &str,
    casillas: &[Casilla],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    for &(code, label, amount) in casillas {
        let observation = label.get(..7).unwrap_or(label);
        let description = label.get(8..).unwrap_or("");
        let amount = if amount == 0.0 { 0.0 } else { amount };
        writer.write_record([
            period.to_owned(),
            format!("{code:03}"),
            description.to_owned(),
            format!("{amount:.5}"),
            observation.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn calcular_bases(
    purchases: &Table,
    general_tables: &Table,
    period: &str,
    formula_headers: &Table,
    formula_details: &Table,
    journal_details: &Table,
) -> Result<Vec<Casilla>, Box<dyn Error>> {
    let fields = PurchaseFields::new(purchases)?;
    let column_code = general_tables.index("TCOD")?;
    let table_key = general_tables.index("TCLAVE")?;
    let description = general_tables.index("TDESCRI")?;
    let mut subjournal_classes = HashMap::<String, Vec<bool>>::new();
    for row in &general_tables.rows {
        if row[column_code].trim() != "53" || !row[table_key].trim_end().starts_with("SUB") {
            continue;
        }
        let subjournal = row[table_key]
            .chars()
            .take(4)
            .collect::<String>()
            .trim_end()
            .to_owned();
        let is_exempt = row[description].chars().nth(14) == Some('E');
        subjournal_classes
            .entry(subjournal)
            .or_default()
            .push(is_exempt);
    }

    let mut amounts = PurchaseAmounts::default();
    let mut ordered_rows = purchases.rows.iter().enumerate().collect::<Vec<_>>();
    ordered_rows.sort_by(|(_, left), (_, right)| {
        left[fields.document_type]
            .trim_end()
            .cmp(right[fields.document_type].trim_end())
            .then_with(|| {
                left[fields.serial]
                    .trim_end()
                    .cmp(right[fields.serial].trim_end())
            })
            .then_with(|| {
                left[fields.document_number]
                    .trim_end()
                    .cmp(right[fields.document_number].trim_end())
            })
    });

    for (index, row) in ordered_rows {
        let row_number = index + 2;
        let column_type = row[fields.column_type].trim();
        let igv_rate = number(row, fields.igv_rate, "CTCOMP", row_number, "VT_IGVPOR", 1.0)?;
        let igv = number(row, fields.igv, "CTCOMP", row_number, "VT_MNIGV", 0.0)?;
        let affected = number(row, fields.affected, "CTCOMP", row_number, "VT_MNAFEC", 0.0)?;
        let non_affected = number(
            row,
            fields.non_affected,
            "CTCOMP",
            row_number,
            "VT_MNINAF",
            0.0,
        )?;
        let subjournal = row[fields.subjournal].trim_end();
        let classes = subjournal_classes
            .get(subjournal)
            .map(Vec::as_slice)
            .unwrap_or(&[false]);

        for &is_exempt in classes {
            if igv_rate == 19.0 {
                if is_exempt {
                    if igv != 0.0 {
                        match column_type {
                            "1" => amounts.imported_exclusive_19 += affected,
                            "2" => amounts.imported_mixed_19 += affected,
                            _ => {}
                        }
                        if non_affected > 0.0 {
                            amounts.imported_non_taxed += non_affected;
                        }
                    } else {
                        amounts.imported_non_taxed += non_affected;
                    }
                } else if igv != 0.0 {
                    match column_type {
                        "1" => {
                            amounts.domestic_exclusive_19 += affected;
                        }
                        "2" => {
                            amounts.domestic_mixed_19 += affected;
                        }
                        _ => amounts.domestic_for_non_taxable_19 += affected,
                    }
                    if non_affected > 0.0 {
                        amounts.domestic_non_taxed += non_affected;
                    }
                } else {
                    amounts.domestic_non_taxed += non_affected;
                }
            } else if is_exempt {
                if igv != 0.0 {
                    match column_type {
                        "1" => amounts.imported_exclusive += affected,
                        "2" => amounts.imported_mixed += affected,
                        _ => amounts.imported_for_non_taxable += affected,
                    }
                    if non_affected > 0.0 {
                        amounts.imported_non_taxed += non_affected;
                    }
                } else {
                    amounts.imported_non_taxed += non_affected;
                }
            } else if igv != 0.0 {
                match column_type {
                    "1" => {
                        amounts.domestic_exclusive += affected;
                    }
                    "2" => {
                        amounts.domestic_mixed += affected;
                    }
                    _ => amounts.domestic_for_non_taxable += affected,
                }
                if non_affected > 0.0 {
                    amounts.domestic_non_taxed += non_affected;
                }
            } else {
                amounts.domestic_non_taxed += non_affected;
            }
        }
    }

    let mut casillas = vec![
        (400, "", round0(amounts.domestic_exclusive)),
        (402, "", round0(amounts.domestic_exclusive_19)),
        (152, "", 0.0),
        (153, "", 0.0),
        (410, "", round0(amounts.domestic_mixed)),
        (412, "", round0(amounts.domestic_mixed_19)),
        (174, "", 0.0),
        (175, "", 0.0),
        (
            113,
            "015 C 1 Nacionales - Destinadas a ventas no gravadas exclusivamente, Compras Netas",
            round0(amounts.domestic_for_non_taxable + amounts.domestic_for_non_taxable_19),
        ),
        (420, "", round0(amounts.imported_exclusive)),
        (422, "", round0(amounts.imported_exclusive_19)),
        (430, "", round0(amounts.imported_mixed)),
        (432, "", round0(amounts.imported_mixed_19)),
        (
            119,
            "018 C 1 Importaciones - Destinadas a ventas no gravadas exclusivamente, Compras Netas",
            round0(amounts.imported_for_non_taxable),
        ),
        (
            120,
            "019 C 1 No Gravadas - Internas, Compras Netas",
            round0(amounts.domestic_non_taxed),
        ),
        (
            122,
            "020 C 1 No Gravadas - Importadas, Compras Netas",
            round0(amounts.imported_non_taxed),
        ),
    ];

    for (code, label) in [
        (172_u16, "022 C 1 CREDITO FISCAL ESPECIAL"),
        (169, "023 C 1 OTROS CREDITOS"),
        (182, "024 C 1 OTROS CREDITOS IVAP"),
    ] {
        let value = formula_value(
            period,
            code as u16,
            formula_headers,
            formula_details,
            journal_details,
        )?;
        casillas.push((u32::from(code), label, value));
    }
    Ok(casillas)
}

struct CurrentSales {
    taxable: f64,
    exported: f64,
    non_taxed: f64,
}

fn leer_casillas_venta(table: &Table, period: &str) -> Result<CurrentSales, Box<dyn Error>> {
    let period_column = table.index("LQ_DPERIODO")?;
    let code_column = table.index("LQ_DCODRUB")?;
    let amount_column = table.index("LQ_DIMPMN")?;
    let wanted = HashSet::from([100_u32, 102, 105, 106]);
    let mut values = HashMap::new();
    for (index, row) in table.rows.iter().enumerate() {
        if row[period_column].trim() != period {
            continue;
        }
        let code = row[code_column].trim().parse::<u32>().map_err(|error| {
            format!(
                "sales workpaper row {} has an invalid casilla: {error}",
                index + 2
            )
        })?;
        if !wanted.contains(&code) {
            continue;
        }
        let value = number(
            row,
            amount_column,
            "CTTRI01-sales",
            index + 2,
            "LQ_DIMPMN",
            0.0,
        )?;
        if values.insert(code, value).is_some() {
            return Err(
                format!("sales workpaper has duplicate casilla {code} for {period}").into(),
            );
        }
    }
    let required = |code| {
        values
            .get(&code)
            .copied()
            .ok_or_else(|| format!("sales workpaper is missing casilla {code} for {period}"))
    };
    Ok(CurrentSales {
        taxable: round0(required(100)? + required(102)?),
        exported: required(106)?,
        non_taxed: required(105)?,
    })
}

struct Coefficient {
    rows: Vec<Casilla>,
    value: f64,
}

fn calcular_coeficiente(
    period: &str,
    current: CurrentSales,
    historical_directory: &Path,
) -> Result<Coefficient, Box<dyn Error>> {
    let mut rows = Vec::with_capacity(36);
    push_coefficient_month(
        &mut rows,
        12,
        current.taxable,
        current.exported,
        current.non_taxed,
    );

    for month_index in (1..=11).rev() {
        let period_offset = 12 - month_index;
        let month_period = period_before(period, period_offset)?;
        let path = historical_directory.join(format!("CTVENT-{month_period}.csv"));
        let table = Table::read(&path).map_err(|error| {
            format!("cannot read required CTVENT history {month_period}: {error}")
        })?;
        let values = calculate_historical_sales(&table)?;
        push_coefficient_month(&mut rows, month_index, values[0], values[1], values[2]);
    }

    let mut taxable_and_exported = 0.0;
    let mut non_taxed = 0.0;
    for (code, _, value) in &rows {
        match code / 100 {
            1731 | 1732 => taxable_and_exported += value,
            1733 => non_taxed += value,
            _ => {}
        }
    }
    let denominator = taxable_and_exported + non_taxed;
    let value = if denominator > 0.0 {
        (taxable_and_exported / denominator * 10_000.0).round_ties_even() / 10_000.0
    } else {
        1.0
    };
    Ok(Coefficient { rows, value })
}

fn push_coefficient_month(
    rows: &mut Vec<Casilla>,
    month: u32,
    taxable: f64,
    exported: f64,
    non_taxed: f64,
) {
    rows.push((173_100 + month, "", taxable));
    rows.push((173_200 + month, "", exported));
    rows.push((173_300 + month, "", non_taxed));
}

fn period_before(period: &str, months: u32) -> Result<String, Box<dyn Error>> {
    let year = period[..4].parse::<i64>()?;
    let month = period[4..].parse::<i64>()?;
    let absolute_month = year * 12 + month - 1 - i64::from(months);
    if absolute_month < 0 {
        return Err("CTTRI01 coefficient history extends before year 0000".into());
    }
    Ok(format!(
        "{:04}{:02}",
        absolute_month / 12,
        absolute_month % 12 + 1
    ))
}

struct HistoricalSalesFields {
    document_type: usize,
    serial: usize,
    document_number: usize,
    column_type: usize,
    igv_rate: usize,
    export_amount: usize,
    affected: usize,
    non_affected: usize,
    exempt_current: Option<usize>,
    ley27037_current: Option<usize>,
}

impl HistoricalSalesFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        let extended = ["VT_MNEXPO", "VT_MNINA2", "VT_MNEXO"]
            .iter()
            .all(|field| table.headers.iter().any(|header| header == *field));
        Ok(Self {
            document_type: table.index("VT_TIPDOC")?,
            serial: table.index("VT_SERDOC")?,
            document_number: table.index("VT_NUMDOC")?,
            column_type: table.index("VT_COLUM")?,
            igv_rate: table.index("VT_IGVPOR")?,
            export_amount: table.index("VT_MNEXPO")?,
            affected: table.index("VT_MNAFEC")?,
            non_affected: table.index("VT_MNINAF")?,
            exempt_current: if extended {
                Some(table.index("VT_MNEXO")?)
            } else {
                None
            },
            ley27037_current: if extended {
                Some(table.index("VT_MNINA2")?)
            } else {
                None
            },
        })
    }
}

fn calculate_historical_sales(table: &Table) -> Result<[f64; 3], Box<dyn Error>> {
    let fields = HistoricalSalesFields::new(table)?;
    let mut rows = table.rows.iter().enumerate().collect::<Vec<_>>();
    rows.sort_by(|(_, left), (_, right)| {
        left[fields.document_type]
            .trim_end()
            .cmp(right[fields.document_type].trim_end())
            .then_with(|| {
                left[fields.serial]
                    .trim_end()
                    .cmp(right[fields.serial].trim_end())
            })
            .then_with(|| {
                left[fields.document_number]
                    .trim_end()
                    .cmp(right[fields.document_number].trim_end())
            })
    });

    let mut ordinary_affected = 0.0;
    let mut credit_notes_other_rate = 0.0;
    let mut credit_notes_rate19 = 0.0;
    let mut exported = 0.0;
    let mut exempt_current = 0.0;
    let mut ley27037_current = 0.0;

    for (index, row) in rows {
        let row_number = index + 2;
        let document_type = row[fields.document_type].trim();
        let column_type = row[fields.column_type].trim();
        let igv_rate = number(row, fields.igv_rate, "CTVENT", row_number, "VT_IGVPOR", 1.0)?;
        let export_amount = number(
            row,
            fields.export_amount,
            "CTVENT",
            row_number,
            "VT_MNEXPO",
            0.0,
        )?;
        let affected = number(row, fields.affected, "CTVENT", row_number, "VT_MNAFEC", 0.0)?;
        let non_affected = number(
            row,
            fields.non_affected,
            "CTVENT",
            row_number,
            "VT_MNINAF",
            0.0,
        )?;

        if matches!(document_type, "NA" | "NC") {
            if igv_rate == 19.0 {
                credit_notes_rate19 += affected;
            } else {
                credit_notes_other_rate += affected;
            }
        } else {
            ordinary_affected += affected;
        }

        if export_amount == 0.0 && column_type == "E" {
            exported += non_affected;
        } else if let (Some(exempt_index), Some(ley27037_index)) =
            (fields.exempt_current, fields.ley27037_current)
        {
            if export_amount != 0.0 {
                exported += export_amount;
            }
            exempt_current += number(row, exempt_index, "CTVENT", row_number, "VT_MNEXO", 0.0)?;
            ley27037_current +=
                number(row, ley27037_index, "CTVENT", row_number, "VT_MNINA2", 0.0)?;
        } else {
            if export_amount != 0.0 {
                exported += export_amount;
            }
            ley27037_current += non_affected;
        }
    }

    Ok([
        round0(ordinary_affected - (credit_notes_other_rate.abs() + credit_notes_rate19.abs())),
        round0(exported),
        round0(exempt_current) + round0(ley27037_current),
    ])
}

fn agregar_totales_compras(
    casillas: &mut Vec<Casilla>,
    general_tables: &Table,
    coefficient: f64,
) -> Result<(), Box<dyn Error>> {
    let rate = table_rate(general_tables, "53", "TIGV", 0, usize::MAX)?;
    let mut import_rate = table_rate(general_tables, "93", "ANT2", 0, usize::MAX)?;
    if import_rate == 0.0 {
        import_rate = table_rate(general_tables, "56", "TIGV2", 4, 10)?;
    }

    let exclusive_domestic = amount_for(casillas, 400);
    let exclusive_domestic_19 = amount_for(casillas, 402);
    let mixed_domestic = amount_for(casillas, 410);
    let mixed_domestic_19 = amount_for(casillas, 412);
    let exclusive_imported = amount_for(casillas, 420);
    let exclusive_imported_19 = amount_for(casillas, 422);
    let mixed_imported = amount_for(casillas, 430);
    let mixed_imported_19 = amount_for(casillas, 432);

    let tax401 = apply_rate(exclusive_domestic, rate);
    let tax403 = apply_rate(exclusive_domestic_19, import_rate);
    let tax411 = apply_rate(mixed_domestic, rate);
    let tax413 = apply_rate(mixed_domestic_19, import_rate);
    let tax421 = apply_rate(exclusive_imported, rate);
    let tax423 = apply_rate(exclusive_imported_19, import_rate);
    let tax431 = apply_rate(mixed_imported, rate);
    let tax433 = apply_rate(mixed_imported_19, import_rate);

    casillas.extend([
        (
            107,
            "013 C 1 Nacionales - Destinadas a ventas gravadas exclusivamente, Compras Netas",
            round0(exclusive_domestic + exclusive_domestic_19),
        ),
        (401, "", tax401),
        (403, "", tax403),
        (108, "013 C 2", round0(tax401 + tax403)),
        (411, "", tax411),
        (413, "", tax413),
        (
            110,
            "014 C 1 Nacionales - Destinadas a ventas gravadas y no gravadas, Compras Netas",
            round0(mixed_domestic + mixed_domestic_19),
        ),
        (421, "", tax421),
        (423, "", tax423),
        (
            114,
            "016 C 1 Importaciones - Destinadas a ventas no gravadas exclusivamente, Compras Netas",
            round0(exclusive_imported + exclusive_imported_19),
        ),
        (115, "016 C 2", round0(tax421 + tax423)),
        (431, "", tax431),
        (433, "", tax433),
        (
            116,
            "017 C 1 Importaciones - Destinadas a ventas gravadas y no gravadas, Compras Netas",
            round0(mixed_imported + mixed_imported_19),
        ),
    ]);

    let mixed_tax =
        unrounded_rate(mixed_domestic, rate) + unrounded_rate(mixed_domestic_19, import_rate);
    let mixed_import_tax = tax431 + unrounded_rate(mixed_imported_19, import_rate);
    let coefficient_tax = round0(mixed_tax * coefficient);
    let coefficient_import_tax = round0(mixed_import_tax * coefficient);
    let total = round0(
        amount_for(casillas, 108)
            + amount_for(casillas, 153)
            + coefficient_tax
            + amount_for(casillas, 175)
            + amount_for(casillas, 115)
            + coefficient_import_tax,
    );
    casillas.extend([
        (173, "025 C 1 Coeficiente", coefficient),
        (111, "014 C 2", coefficient_tax),
        (117, "017 C 2", coefficient_import_tax),
        (178, "021 C 1 Total", total),
    ]);
    Ok(())
}

fn amount_for(casillas: &[Casilla], code: u32) -> f64 {
    casillas
        .iter()
        .find(|(candidate, _, _)| *candidate == code)
        .map(|(_, _, amount)| *amount)
        .unwrap_or(0.0)
}

fn apply_rate(base: f64, rate: f64) -> f64 {
    if base != 0.0 && rate > 0.0 {
        round0(base * rate / 100.0)
    } else {
        0.0
    }
}

fn unrounded_rate(base: f64, rate: f64) -> f64 {
    if base != 0.0 && rate > 0.0 {
        base * rate / 100.0
    } else {
        0.0
    }
}

fn table_rate(
    table: &Table,
    table_code: &str,
    key: &str,
    start: usize,
    length: usize,
) -> Result<f64, Box<dyn Error>> {
    let table_column = table.index("TCOD")?;
    let key_column = table.index("TCLAVE")?;
    let description_column = table.index("TDESCRI")?;
    let Some(row) = table
        .rows
        .iter()
        .find(|row| row[table_column].trim() == table_code && row[key_column].trim() == key)
    else {
        return Ok(0.0);
    };
    let selected = row[description_column]
        .chars()
        .skip(start)
        .take(length)
        .collect::<String>();
    let selected = selected.trim();
    if selected.is_empty() {
        return Ok(0.0);
    }
    let rate = selected
        .parse::<f64>()
        .map_err(|error| format!("Table {table_code} entry {key} has an invalid rate: {error}"))?;
    if !rate.is_finite() {
        return Err(format!("Table {table_code} entry {key} rate must be finite").into());
    }
    Ok(rate)
}

#[derive(Default)]
struct PurchaseAmounts {
    domestic_exclusive: f64,
    domestic_exclusive_19: f64,
    domestic_mixed: f64,
    domestic_mixed_19: f64,
    domestic_for_non_taxable: f64,
    domestic_for_non_taxable_19: f64,
    domestic_non_taxed: f64,
    imported_exclusive: f64,
    imported_exclusive_19: f64,
    imported_mixed: f64,
    imported_mixed_19: f64,
    imported_for_non_taxable: f64,
    imported_non_taxed: f64,
}

struct PurchaseFields {
    document_type: usize,
    serial: usize,
    document_number: usize,
    column_type: usize,
    igv_rate: usize,
    igv: usize,
    affected: usize,
    non_affected: usize,
    subjournal: usize,
}

impl PurchaseFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            document_type: table.index("VT_TIPDOC")?,
            serial: table.index("VT_SERDOC")?,
            document_number: table.index("VT_NUMDOC")?,
            column_type: table.index("VT_COLUM")?,
            igv_rate: table.index("VT_IGVPOR")?,
            igv: table.index("VT_MNIGV")?,
            affected: table.index("VT_MNAFEC")?,
            non_affected: table.index("VT_MNINAF")?,
            subjournal: table.index("VT_SUBDIA")?,
        })
    }
}
