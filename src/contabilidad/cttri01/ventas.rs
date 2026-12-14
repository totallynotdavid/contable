use crate::vouchers::{column, journal_row_is_deleted};
use csv::StringRecord;
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

const OUTPUT_FIELDS: [&str; 5] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
];

pub fn calcular(
    period: &str,
    sales_path: &Path,
    references_path: &Path,
    general_tables_path: &Path,
    formula_headers_path: &Path,
    formula_details_path: &Path,
    journal_details_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let sales = Table::read(sales_path)?;
    let references = ReferenceDates::read(references_path)?;
    let general_tables = GeneralTables::read(general_tables_path)?;
    let formula_headers = Table::read(formula_headers_path)?;
    let formula_details = Table::read(formula_details_path)?;
    let journal_details = Table::read(journal_details_path)?;

    let sales_amounts = calcular_bases(
        period,
        &sales,
        &references,
        &formula_headers,
        &formula_details,
        &journal_details,
    )?;
    let mut casillas = sales_amounts;
    agregar_totales(&mut casillas, &general_tables)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    for (code, label, amount) in casillas {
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
    period: &str,
    sales: &Table,
    references: &ReferenceDates,
    formula_headers: &Table,
    formula_details: &Table,
    journal_details: &Table,
) -> Result<Vec<(u16, &'static str, f64)>, Box<dyn Error>> {
    let period_year_month = period[2..6].to_owned();
    let fields = SalesFields::new(sales)?;
    let extended = fields.extended;
    let mut exported = 0.0;
    let mut export_invoiced = 0.0;
    let mut exempt_current = 0.0;
    let mut exempt_prior = 0.0;
    let mut exempt_prior_rate19 = 0.0;
    let mut ley27037_current = 0.0;
    let mut ley27037_rate19 = 0.0;
    let mut ley27037_other_rate = 0.0;

    let mut ordered_rows = sales.rows.iter().enumerate().collect::<Vec<_>>();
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
        let affected_amount = number(
            row,
            fields.affected_amount,
            "CTVENT",
            row_number,
            "VT_MNAFEC",
            0.0,
        )?;
        let non_affected_amount = number(
            row,
            fields.non_affected_amount,
            "CTVENT",
            row_number,
            "VT_MNINAF",
            0.0,
        )?;

        if matches!(document_type, "NA" | "NC") {
            if references.in_period(
                &row[fields.subjournal],
                &row[fields.voucher],
                &period_year_month,
            ) {
                exported += affected_amount;
            } else if igv_rate == 19.0 {
                exempt_prior_rate19 += affected_amount;
            } else {
                exempt_prior += affected_amount;
            }
        } else {
            exported += affected_amount;
        }

        if export_amount == 0.0 {
            if column_type == "E" {
                export_invoiced += non_affected_amount;
            } else if extended {
                exempt_current += number(
                    row,
                    fields.exempt_current,
                    "CTVENT",
                    row_number,
                    "VT_MNEXO",
                    0.0,
                )?;
                ley27037_current += number(
                    row,
                    fields.ley27037_current,
                    "CTVENT",
                    row_number,
                    "VT_MNINA2",
                    0.0,
                )?;
                if igv_rate == 19.0 {
                    ley27037_rate19 += non_affected_amount;
                } else {
                    ley27037_other_rate += non_affected_amount;
                }
            } else {
                ley27037_current += non_affected_amount;
                if igv_rate == 19.0 {
                    ley27037_rate19 += non_affected_amount;
                } else {
                    ley27037_other_rate += non_affected_amount;
                }
            }
        } else {
            export_invoiced += export_amount;
            if extended {
                exempt_current += number(
                    row,
                    fields.exempt_current,
                    "CTVENT",
                    row_number,
                    "VT_MNEXO",
                    0.0,
                )?;
                ley27037_current += number(
                    row,
                    fields.ley27037_current,
                    "CTVENT",
                    row_number,
                    "VT_MNINA2",
                    0.0,
                )?;
                if igv_rate == 19.0 {
                    ley27037_rate19 += non_affected_amount;
                } else {
                    ley27037_other_rate += non_affected_amount;
                }
            } else {
                ley27037_current += non_affected_amount;
                if igv_rate == 19.0 {
                    ley27037_rate19 += non_affected_amount;
                } else {
                    ley27037_other_rate += non_affected_amount;
                }
            }
        }
    }

    let mut casillas = vec![
        (100, "001 V 1 Gravadas - Ventas Netas", round0(exported)),
        (200, "", round0(exempt_prior)),
        (202, "", round0(exempt_prior_rate19)),
        (124, "003 V 1 Gravadas - Ventas asumidas por el Estado", 0.0),
        (125, "003 V 2", 0.0),
        (
            126,
            "004 V 1 Gravadas - Desc. Concedidos y/o dev. de Ventas (Vta. asumidas)",
            0.0,
        ),
        (128, "004 V 2", 0.0),
        (
            160,
            "005 V 1 Grabadas - Ventas - Ley 27037 incisos 11.1, 12.1, 12.3 y 12.4",
            0.0,
        ),
        (220, "", round0(ley27037_other_rate)),
        (222, "", round0(ley27037_rate19)),
        (
            162,
            "006 V 1 Gravadas - Descuentos y devoluciones (Ley 27037)",
            0.0,
        ),
        (
            106,
            "007 V 1 Grabadas - Exportaciones: Facturadas en el Periodo",
            round0(export_invoiced),
        ),
        (127, "008 V 1 Grabadas - Embarcadas en el Periodo", 0.0),
        (
            105,
            "009 V 1 Ventas no gravadas (sin considerar exportaciones)",
            round0(exempt_current) + round0(ley27037_current),
        ),
        (109, "010 V 1 Ventas no gravadas sin efecto en ratio", 0.0),
        (
            112,
            "011 V 1 Otras Ventas (insiso ii), numeral 6.2 del artículo 6 del reglamento",
            0.0,
        ),
    ];

    for (code, _, value) in casillas.iter_mut() {
        if matches!(*code, 127 | 109) {
            *value = formula_value(
                period,
                *code,
                formula_headers,
                formula_details,
                journal_details,
            )?;
        }
    }
    Ok(casillas)
}

fn agregar_totales(
    casillas: &mut Vec<(u16, &'static str, f64)>,
    tables: &GeneralTables,
) -> Result<(), Box<dyn Error>> {
    let igv1 = tables.rate("56", "TIGV1", 4, 10)?;
    let mut igv2 = tables.rate("56", "TIGV2", 4, 10)?;
    if igv2 == 0.0 {
        igv2 = tables.rate("93", "ANT2", 0, usize::MAX)?;
    }
    let values = casillas
        .iter()
        .map(|(code, _, value)| (*code, *value))
        .collect::<HashMap<_, _>>();
    let apply = |base: f64, rate: f64, nonzero_only: bool| {
        if (nonzero_only && base != 0.0) || (!nonzero_only && base > 0.0) {
            if rate > 0.0 {
                round0(base * rate / 100.0)
            } else {
                0.0
            }
        } else {
            0.0
        }
    };
    let amount101 = apply(*values.get(&100).unwrap_or(&0.0), igv1, false);
    let amount201 = apply(*values.get(&200).unwrap_or(&0.0), igv1, true);
    let amount203 = apply(*values.get(&202).unwrap_or(&0.0), igv2, true);
    let amount161 = apply(*values.get(&160).unwrap_or(&0.0), igv1, true);
    let amount221 = apply(*values.get(&220).unwrap_or(&0.0), igv1, true);
    let amount223 = apply(*values.get(&222).unwrap_or(&0.0), igv2, true);
    let amount163 = apply(*values.get(&162).unwrap_or(&0.0), igv1, true);
    let amount102 =
        values.get(&200).copied().unwrap_or(0.0) + values.get(&202).copied().unwrap_or(0.0);
    let amount103 = amount201 + amount203;
    let amount131 = amount101
        + amount103
        + values.get(&125).copied().unwrap_or(0.0)
        + values.get(&128).copied().unwrap_or(0.0)
        + amount161
        + amount163;
    casillas.extend([
        (101, "001 V 2", amount101),
        (
            102,
            "002 V 1 Gravadas - Desc. Concedidos y/o devoluciones de Ventas",
            amount102,
        ),
        (201, "", amount201),
        (203, "", amount203),
        (103, "002 V 2", amount103),
        (161, "005 V 2", amount161),
        (221, "", amount221),
        (223, "", amount223),
        (163, "006 V 2", amount163),
        (131, "012 V 2 TOTAL", amount131),
    ]);
    Ok(())
}

pub(super) fn formula_value(
    period: &str,
    casilla: u16,
    headers: &Table,
    details: &Table,
    journal: &Table,
) -> Result<f64, Box<dyn Error>> {
    let header_period = headers.index("LF_CPERIODO")?;
    let header_code = headers.index("LF_CCODRUB")?;
    let header_type = headers.index("LF_CCTIPPAR")?;
    let header_date_mode = headers.index("LF_CCTIPCAL")?;
    let header_amount_mode = headers.index("LF_CCAMBCAL")?;
    let code = casilla.to_string();
    let Some(header) = headers
        .rows
        .iter()
        .find(|row| row[header_period].trim() == period && row[header_code].trim() == code)
    else {
        return Ok(0.0);
    };
    if !matches!(header[header_type].trim(), "P") {
        return Ok(0.0);
    }

    let details_period = details.index("LF_DPERIODO")?;
    let details_code = details.index("LF_DCODRUB")?;
    let details_type = details.index("LF_DCTIPAR")?;
    let details_value = details.index("LF_DCDETA")?;
    let mut accounts = Vec::new();
    let mut subjournals = Vec::new();
    for row in details
        .rows
        .iter()
        .filter(|row| row[details_period].trim() == period && row[details_code].trim() == code)
    {
        match row[details_type].trim() {
            "C" => accounts.push(row[details_value].trim().to_owned()),
            "S" => subjournals.push(row[details_value].trim().to_owned()),
            _ => {}
        }
    }
    if accounts.is_empty() && subjournals.is_empty() {
        return Ok(0.0);
    }

    let journal_subjournal = journal.index("DSUBDIA")?;
    let journal_date = journal.index("DFECCOM2")?;
    let journal_account = journal.index("DCUENTA")?;
    let journal_side = journal.index("DDH")?;
    let journal_amount = journal.index("DMNIMPOR")?;
    let deleted_column = journal
        .headers
        .iter()
        .position(|header| header == "_deleted");
    let mut debit = 0.0;
    let mut credit = 0.0;
    for (index, row) in journal.rows.iter().enumerate() {
        if journal_row_is_deleted(row, deleted_column, index + 2)? {
            continue;
        }
        if !subjournals.is_empty()
            && !subjournals
                .iter()
                .any(|pattern| matches_rule(row[journal_subjournal].trim(), pattern))
        {
            continue;
        }
        if !accounts.is_empty()
            && !accounts
                .iter()
                .any(|pattern| matches_rule(row[journal_account].trim(), pattern))
        {
            continue;
        }
        if !matches_formula_date(&row[journal_date], header[header_date_mode].trim(), period)? {
            continue;
        }
        let amount = number(row, journal_amount, "CTCOMD", index + 2, "DMNIMPOR", 0.0)?;
        if row[journal_side].trim() == "D" {
            debit += amount;
        } else {
            credit += amount;
        }
    }

    let amount = match header[header_amount_mode].trim() {
        "A" => round0(debit - credit),
        "D" => round0(debit),
        "H" => round0(credit),
        _ => 0.0,
    };
    let amount = if matches!(casilla, 172 | 169 | 182 | 305 | 328 | 306 | 317) && amount > 0.0 {
        amount * -1.0
    } else if casilla == 301 && amount < 0.0 {
        amount * -1.0
    } else {
        amount
    };
    Ok(amount)
}

pub(super) fn matches_formula_date(
    value: &str,
    mode: &str,
    period: &str,
) -> Result<bool, Box<dyn Error>> {
    let date = parse_yyyymm(value);
    let year = period[..4].parse::<u16>()?;
    let month = period[4..].parse::<u8>()?;
    Ok(match mode {
        "M" => date == Some((year, month)),
        "S" => date.is_some_and(|(date_year, date_month)| date_year == year && date_month <= month),
        _ => true,
    })
}

pub(super) fn matches_rule(value: &str, rule: &str) -> bool {
    if let Some(prefix) = rule.strip_suffix('X') {
        value.starts_with(prefix.trim())
    } else {
        value == rule
    }
}

pub(super) fn round0(value: f64) -> f64 {
    value.round_ties_even()
}

pub(super) fn number(
    row: &StringRecord,
    index: usize,
    table_name: &str,
    row_number: usize,
    field: &str,
    default: f64,
) -> Result<f64, Box<dyn Error>> {
    let value = row[index].trim();
    if value.is_empty() {
        return Ok(default);
    }
    let parsed = value.parse::<f64>().map_err(|error| {
        format!("{table_name} row {row_number} field {field} is not numeric: {error}")
    })?;
    if !parsed.is_finite() {
        return Err(format!("{table_name} row {row_number} field {field} is not finite").into());
    }
    Ok(parsed)
}

fn parse_yyyymm(value: &str) -> Option<(u16, u8)> {
    let value = value.trim();
    let bytes = value.as_bytes();
    let (year, month) = if bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        (
            value.get(..4)?.parse().ok()?,
            value.get(5..7)?.parse().ok()?,
        )
    } else if bytes.len() >= 6 && bytes[..6].iter().all(u8::is_ascii_digit) {
        (
            value.get(..4)?.parse().ok()?,
            value.get(4..6)?.parse().ok()?,
        )
    } else {
        return None;
    };
    (year > 0 && (1..=12).contains(&month)).then_some((year, month))
}

struct SalesFields {
    document_type: usize,
    column_type: usize,
    igv_rate: usize,
    export_amount: usize,
    affected_amount: usize,
    non_affected_amount: usize,
    exempt_current: usize,
    ley27037_current: usize,
    subjournal: usize,
    voucher: usize,
    serial: usize,
    document_number: usize,
    extended: bool,
}

impl SalesFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        let has_exempt = table.headers.iter().any(|field| field == "VT_MNEXO");
        let has_amazon = table.headers.iter().any(|field| field == "VT_MNINA2");
        let extended = has_exempt && has_amazon;
        Ok(Self {
            document_type: table.index("VT_TIPDOC")?,
            column_type: table.index("VT_COLUM")?,
            igv_rate: table.index("VT_IGVPOR")?,
            export_amount: table.index("VT_MNEXPO")?,
            affected_amount: table.index("VT_MNAFEC")?,
            non_affected_amount: table.index("VT_MNINAF")?,
            exempt_current: if extended {
                table.index("VT_MNEXO")?
            } else {
                0
            },
            ley27037_current: if extended {
                table.index("VT_MNINA2")?
            } else {
                0
            },
            subjournal: table.index("VT_SUBDIA")?,
            voucher: table.index("VT_COMPRO")?,
            serial: table.index("VT_SERDOC")?,
            document_number: table.index("VT_NUMDOC")?,
            extended,
        })
    }
}

struct ReferenceDates {
    index: HashMap<(String, String), Vec<Option<(u16, u8)>>>,
}

impl ReferenceDates {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        if path == Path::new("-") {
            return Ok(Self {
                index: HashMap::new(),
            });
        }
        let table = Table::read(path)?;
        let subjournal = table.index("DF_CSUBDIA")?;
        let voucher = table.index("DF_CCOMPRO")?;
        let date = table.index("DF_DFECDOC")?;
        let mut index = HashMap::new();
        for row in &table.rows {
            index
                .entry((
                    row[subjournal].trim().to_owned(),
                    row[voucher].trim().to_owned(),
                ))
                .or_insert_with(Vec::new)
                .push(parse_yyyymm(&row[date]));
        }
        Ok(Self { index })
    }

    fn in_period(&self, subjournal: &str, voucher: &str, period_yymm: &str) -> bool {
        let Some(dates) = self
            .index
            .get(&(subjournal.trim().to_owned(), voucher.trim().to_owned()))
        else {
            return true;
        };
        let target = period_yymm.parse::<u16>().unwrap_or_default();
        for date in dates.iter().flatten() {
            let period = (date.0 % 100) * 100 + u16::from(date.1);
            return period >= target;
        }
        true
    }
}

struct GeneralTables {
    descriptions: HashMap<(String, String), String>,
}

impl GeneralTables {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let table = Table::read(path)?;
        let table_code = table.index("TCOD")?;
        let key = table.index("TCLAVE")?;
        let description = table.index("TDESCRI")?;
        let mut descriptions = HashMap::new();
        for row in &table.rows {
            let entry_key = (
                row[table_code].trim().to_owned(),
                row[key].trim().to_owned(),
            );
            if descriptions
                .insert(entry_key.clone(), row[description].trim_end().to_owned())
                .is_some()
            {
                return Err(format!("general tables contain duplicate entry {entry_key:?}").into());
            }
        }
        Ok(Self { descriptions })
    }

    fn rate(
        &self,
        table: &str,
        key: &str,
        start: usize,
        length: usize,
    ) -> Result<f64, Box<dyn Error>> {
        let Some(description) = self.descriptions.get(&(table.to_owned(), key.to_owned())) else {
            return Ok(0.0);
        };
        let selected = description
            .chars()
            .skip(start)
            .take(length)
            .collect::<String>();
        let selected = selected.trim();
        if selected.is_empty() {
            return Ok(0.0);
        }
        let value = selected
            .parse::<f64>()
            .map_err(|error| format!("Table {table} entry {key} has an invalid rate: {error}"))?;
        if !value.is_finite() {
            return Err(format!("Table {table} entry {key} rate must be finite").into());
        }
        Ok(value)
    }
}

pub(super) struct Table {
    pub(super) headers: StringRecord,
    pub(super) rows: Vec<StringRecord>,
}

impl Table {
    pub(super) fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let contents = fs::read(path)?;
        let mut reader = csv::Reader::from_reader(contents.as_slice());
        let headers = reader.headers()?.clone();
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        Ok(Self { headers, rows })
    }

    pub(super) fn index(&self, field: &str) -> Result<usize, Box<dyn Error>> {
        column(&self.headers, field)
    }
}
