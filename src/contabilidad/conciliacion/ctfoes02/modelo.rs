use super::fuente::Worksheet;
use super::{excel_column_index, legacy_number_parts, legacy_slice, legacy_text};
use crate::contabilidad::{
    comprobantes::valid_date,
    importes::{cents, money},
    tablas_generales,
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct FieldRule {
    sequence: String,
    field: &'static str,
    column: String,
    column_index: usize,
    start: usize,
    end: usize,
    conditional: bool,
    default: String,
}

struct ConditionRule {
    keyword: String,
    second_column: Option<usize>,
    second_text: String,
    value_type: String,
    value: String,
    column: Option<String>,
    column_index: Option<usize>,
    start: usize,
    end: usize,
    consolidate: bool,
}

pub(super) fn extraer_movimientos(
    source_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    include_invalid_dates: bool,
    include_workbook_row: bool,
    consolidate_itf: bool,
    mut out: impl Write,
) -> Result<()> {
    let workbook = Worksheet::open(source_path, selected_sheet)?;
    let workbook_width = workbook.width();
    if workbook_width == 0 {
        return Err("worksheet has no cells".into());
    }

    let mut format_reader = csv::Reader::from_path(format_path)?;
    let format_headers = format_reader.headers()?.clone();
    let code = super::column(&format_headers, "FC_CCODIGO")?;
    let block = super::column(&format_headers, "FC_CBLOQUE")?;
    let sequence = super::column(&format_headers, "FC_CSECUEN")?;
    let concept = super::column(&format_headers, "FC_CCONCEP")?;
    let column = super::column(&format_headers, "FC_CNROCOL")?;
    let start = super::column(&format_headers, "FC_CPOSINI")?;
    let end = super::column(&format_headers, "FC_CPOSFIN")?;
    let conditional = super::column(&format_headers, "FC_CCONDIC")?;
    let default = super::column(&format_headers, "FC_CVALDEF")?;
    let mut rules = Vec::new();
    let mut fields = HashSet::new();

    for (index, record) in format_reader.records().enumerate() {
        let record = record?;
        let format_row = index + 2;
        if record[code].trim() != format.trim() || record[block].trim() != "D" {
            continue;
        }

        let sequence = record[sequence].trim().to_owned();
        let concept = record[concept].trim().to_owned();
        let field = field_for_concept(&concept).ok_or_else(|| {
            format!("CTFESC row {format_row} has unsupported D-block concept {concept:?}")
        })?;
        if !fields.insert(field) {
            return Err(format!("CTFESC repeats D-block field {field}").into());
        }

        let column = record[column].trim().to_owned();
        let column_index = excel_column_index(&column)
            .map_err(|error| format!("CTFESC row {format_row}: {error}"))?;
        let start = super::parse_template_number(&record[start], format_row, "FC_CPOSINI")?;
        let end = super::parse_template_number(&record[end], format_row, "FC_CPOSFIN")?;
        if start > 0 && end > 0 && end < start {
            return Err(format!("CTFESC row {format_row}: FC_CPOSFIN precedes FC_CPOSINI").into());
        }
        rules.push(FieldRule {
            sequence,
            field,
            column,
            column_index,
            start,
            end,
            conditional: record[conditional].trim() == "S",
            default: record[default].trim().to_owned(),
        });
    }

    if rules.is_empty() {
        return Err(format!("CTFESC has no D block for format {format}").into());
    }
    rules.sort_by(|left, right| left.sequence.cmp(&right.sequence));
    for required in [
        "date",
        "reference",
        "document_type",
        "document_number",
        "charge",
        "credit",
    ] {
        if !fields.contains(required) {
            return Err(format!("CTFESC D block is missing field {required}").into());
        }
    }

    let conditions = load_conditions(conditions_path, format, &rules)?;
    let date_rule = rules
        .iter()
        .find(|rule| rule.field == "date")
        .ok_or("CTFESC D block has no date field")?;
    let amount_rules = rules
        .iter()
        .filter(|rule| matches!(rule.sequence.as_str(), "05" | "06"))
        .collect::<Vec<_>>();
    let first_amount_rule = amount_rules
        .first()
        .ok_or("CTFESC D block has no sequence 05/06 amount field")?;
    let mut first_data_row = None;
    for row in 1..=workbook.last_row() {
        let (date, _, _) = resolve_value(date_rule, row, &workbook, &conditions, true)?;
        let date_is_valid = normalize_date(&date).is_some();
        let (amount, _, _) = resolve_value(first_amount_rule, row, &workbook, &conditions, true)?;
        if parse_amount(&amount, true).is_err() {
            continue;
        }
        if !date_is_valid
            && (!include_invalid_dates
                || !has_movement_data(&rules, row, &workbook, &conditions, &date)?)
        {
            continue;
        }
        first_data_row = Some(row);
        break;
    }
    let first_data_row =
        first_data_row.ok_or("workbook has no date row matching the selected CTFESC format")?;
    let max_invalid_date_rows = match max_invalid_date_rows {
        Some(0) => 5,
        Some(value) => i64::try_from(value).unwrap_or(i64::MAX),
        None => match table_general_path {
            Some(path) => configured_invalid_date_rows(path)?,
            None => 5,
        },
    };

    let mut writer = csv::Writer::from_writer(&mut out);
    let mut output_headers = vec![
        "date",
        "reference",
        "document_type",
        "document_number",
        "charge",
        "credit",
        "itf_key",
        "consolidate_itf",
        "running_balance",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    if include_workbook_row {
        output_headers.push("workbook_row".to_owned());
    }
    if include_invalid_dates {
        for (_, suffix) in super::SOURCE_COORDINATE_FIELDS {
            output_headers.push(format!("source_{suffix}_column"));
            output_headers.push(format!("source_{suffix}_row"));
        }
    }
    writer.write_record(output_headers)?;

    let mut invalid_date_rows = 0i64;
    for excel_row in first_data_row..=workbook.last_row() {
        let raw_date = legacy_text(
            workbook
                .cell(excel_row, date_rule.column_index)
                .unwrap_or("")
                .trim(),
        );
        let invalid_date = normalize_date(&raw_date).is_none();
        if invalid_date {
            invalid_date_rows += 1;
            if invalid_date_rows > max_invalid_date_rows {
                break;
            }
            if !include_invalid_dates
                || !has_movement_data(&rules, excel_row, &workbook, &conditions, &raw_date)?
            {
                continue;
            }
        } else {
            invalid_date_rows = 0;
        }

        let mut values = BTreeMap::<&str, String>::new();
        let mut source_columns = BTreeMap::<&str, String>::new();
        let mut itf_key = String::new();
        let mut consolidate = false;
        for (index, rule) in rules.iter().enumerate() {
            let (mut value, value_column, condition_key) =
                resolve_value(rule, excel_row, &workbook, &conditions, false)?;
            if matches!(rule.sequence.as_str(), "05" | "06") {
                let neighbor_column = if rule.sequence == "05" {
                    rules
                        .get(index + 1)
                        .map(|neighbor| neighbor.column.as_str())
                } else {
                    index
                        .checked_sub(1)
                        .and_then(|previous| rules.get(previous))
                        .map(|neighbor| neighbor.column.as_str())
                };
                let same_column = neighbor_column.is_some_and(|column| {
                    value_column.as_deref().unwrap_or(&rule.column) == column
                });
                value = map_amount_field(&value, &rule.sequence, same_column)?;
            } else if rule.sequence == "07" {
                value = absolute_amount(&value, false)?;
            }

            if rule.field == "date" {
                if let Some(date) = normalize_date(&value) {
                    value = date;
                }
            }
            if let Some(key) = condition_key {
                consolidate = true;
                itf_key = key;
            }
            source_columns.insert(rule.field, value_column.unwrap_or_default());
            values.insert(rule.field, value.trim().to_owned());
        }

        let date = values.get("date").cloned().unwrap_or_default();
        if matches!(format.trim(), "M03" | "M04") {
            // The recovered loader reads H directly for these two workbook formats.
            let raw_itf_amount = workbook.cell(excel_row, 7).unwrap_or("").trim();
            let itf_amount = if raw_itf_amount.is_empty() {
                0
            } else {
                parse_amount(raw_itf_amount, true)?
            };
            if itf_amount < 0 {
                return Err(format!(
                    "workbook row {excel_row}: M03/M04 ITF amount in column H cannot be negative"
                )
                .into());
            }
            if itf_amount != 0 {
                if consolidate_itf {
                    let mut itf_output = vec![
                        date.clone(),
                        values.get("reference").cloned().unwrap_or_default(),
                        "ND".to_owned(),
                        "0909".to_owned(),
                        money(itf_amount),
                        "0.00".to_owned(),
                        itf_key.clone(),
                        "S".to_owned(),
                        values.get("running_balance").cloned().unwrap_or_default(),
                    ];
                    if include_workbook_row {
                        itf_output.push(excel_row.to_string());
                    }
                    if include_invalid_dates {
                        for (field, _) in super::SOURCE_COORDINATE_FIELDS {
                            let column = source_columns
                                .get(field)
                                .map(String::as_str)
                                .filter(|column| !column.is_empty())
                                .unwrap_or("");
                            itf_output.push(column.to_owned());
                            itf_output.push(if column.is_empty() {
                                String::new()
                            } else {
                                excel_row.to_string()
                            });
                        }
                    }
                    writer.write_record(itf_output)?;
                } else {
                    let mapped_charge = values
                        .get("charge")
                        .map(String::as_str)
                        .filter(|amount| !amount.is_empty())
                        .map(|amount| parse_amount(amount, true))
                        .transpose()?
                        .unwrap_or(0);
                    let total_charge = mapped_charge
                        .checked_add(itf_amount)
                        .ok_or("M03/M04 charge with ITF amount overflow")?;
                    values.insert("charge", money(total_charge));
                }
            }
        }

        let mut output = vec![
            date,
            values.get("reference").cloned().unwrap_or_default(),
            values.get("document_type").cloned().unwrap_or_default(),
            values.get("document_number").cloned().unwrap_or_default(),
            values.get("charge").cloned().unwrap_or_default(),
            values.get("credit").cloned().unwrap_or_default(),
            itf_key,
            if consolidate { "S" } else { "" }.to_owned(),
            values.get("running_balance").cloned().unwrap_or_default(),
        ];
        if include_workbook_row {
            output.push(excel_row.to_string());
        }
        if include_invalid_dates {
            for (field, _) in super::SOURCE_COORDINATE_FIELDS {
                let column = source_columns
                    .get(field)
                    .map(String::as_str)
                    .filter(|column| !column.is_empty())
                    .unwrap_or("");
                output.push(column.to_owned());
                output.push(if column.is_empty() {
                    String::new()
                } else {
                    excel_row.to_string()
                });
            }
        }
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

fn has_movement_data(
    rules: &[FieldRule],
    excel_row: usize,
    workbook: &Worksheet,
    conditions: &BTreeMap<String, Vec<ConditionRule>>,
    raw_date: &str,
) -> Result<bool> {
    if !raw_date.trim().is_empty() {
        return Ok(true);
    }
    for rule in rules.iter().filter(|rule| rule.field != "date") {
        let (value, _, _) = resolve_value(rule, excel_row, workbook, conditions, false)?;
        if !value.trim().is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn load_conditions(
    path: &Path,
    format: &str,
    fields: &[FieldRule],
) -> Result<BTreeMap<String, Vec<ConditionRule>>> {
    let conditional_sequences = fields
        .iter()
        .filter(|field| field.conditional)
        .map(|field| field.sequence.as_str())
        .collect::<HashSet<_>>();
    if conditional_sequences.is_empty() {
        return Ok(BTreeMap::new());
    }

    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = super::column(&headers, "FD_CCODIGO")?;
    let block = super::column(&headers, "FD_CBLOQUE")?;
    let sequence = super::column(&headers, "FD_CSECUEN")?;
    let correlation = super::column(&headers, "FD_CCORREL")?;
    let keyword = super::column(&headers, "FD_CPALABR")?;
    let value_type = super::column(&headers, "FD_CTIPDAT")?;
    let value = super::column(&headers, "FD_CVALDAT")?;
    let column = super::column(&headers, "FD_CNROCOL")?;
    let start = super::column(&headers, "FD_CPOSINI")?;
    let end = super::column(&headers, "FD_CPOSFIN")?;
    let consolidate = super::column(&headers, "FD_CCONSOL")?;
    let second_column = headers.iter().position(|name| name == "FD_CCOLVAL");
    let second_text = headers.iter().position(|name| name == "FD_CPALAB2");
    let mut conditions = BTreeMap::<String, Vec<(String, ConditionRule)>>::new();
    let mut has_matching_condition = false;

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        let sequence_value = record[sequence].trim();
        if record[code].trim() != format.trim()
            || record[block].trim() != "D"
            || !conditional_sequences.contains(sequence_value)
        {
            continue;
        }
        has_matching_condition = true;
        if second_column.is_some() != second_text.is_some() {
            return Err(
                "CTFESD must include both FD_CCOLVAL and FD_CPALAB2 when either is present".into(),
            );
        }
        let column_value = record[column].trim().to_owned();
        let column_index = if column_value.is_empty() {
            None
        } else {
            Some(
                excel_column_index(&column_value)
                    .map_err(|error| format!("CTFESD row {row}: {error}"))?,
            )
        };
        let start = super::parse_template_number(&record[start], row, "FD_CPOSINI")?;
        let end = super::parse_template_number(&record[end], row, "FD_CPOSFIN")?;
        if start > 0 && end > 0 && end < start {
            return Err(format!("CTFESD row {row}: FD_CPOSFIN precedes FD_CPOSINI").into());
        }
        let second_column_index = second_column
            .map(|index| record[index].trim())
            .filter(|column| !column.is_empty())
            .map(|column| {
                excel_column_index(column).map_err(|error| format!("CTFESD row {row}: {error}"))
            })
            .transpose()?;
        let rule = ConditionRule {
            keyword: record[keyword].trim().to_owned(),
            second_column: second_column_index,
            second_text: second_text
                .map(|index| record[index].trim().to_owned())
                .unwrap_or_default(),
            value_type: record[value_type].trim().to_owned(),
            value: record[value].trim().to_owned(),
            column: (!column_value.is_empty()).then_some(column_value),
            column_index,
            start,
            end,
            consolidate: record[consolidate].trim() == "S",
        };
        conditions
            .entry(sequence_value.to_owned())
            .or_default()
            .push((record[correlation].trim().to_owned(), rule));
    }

    if has_matching_condition && (second_column.is_none() || second_text.is_none()) {
        return Err("CTFESD condition rows require FD_CCOLVAL and FD_CPALAB2".into());
    }
    for rules in conditions.values_mut() {
        rules.sort_by(|left, right| left.0.cmp(&right.0));
    }
    Ok(conditions
        .into_iter()
        .map(|(sequence, rules)| (sequence, rules.into_iter().map(|(_, rule)| rule).collect()))
        .collect())
}

fn resolve_value(
    rule: &FieldRule,
    excel_row: usize,
    workbook: &Worksheet,
    conditions: &BTreeMap<String, Vec<ConditionRule>>,
    defaults_for_blank: bool,
) -> Result<(String, Option<String>, Option<String>)> {
    let raw = workbook
        .cell(excel_row, rule.column_index)
        .unwrap_or("")
        .trim();
    let raw = legacy_text(raw);
    if !rule.conditional {
        let value = if rule.sequence == "04" && rule.start == 0 && rule.end == 0 {
            legacy_number_parts(&raw).1.trim().to_owned()
        } else {
            legacy_slice(&raw, rule.start, rule.end)?
        };
        return Ok((value, Some(rule.column.clone()), None));
    }
    if raw.is_empty() && !defaults_for_blank {
        return Ok((String::new(), Some(rule.column.clone()), None));
    }

    let (mut value, mut value_column) = default_value(rule, excel_row, workbook, &raw)?;
    let mut consolidate_key = None;
    if let Some(rules) = conditions.get(&rule.sequence) {
        for condition in rules {
            if !raw.contains(condition.keyword.trim()) {
                continue;
            }
            if let Some(second_column) = condition.second_column {
                let second_value = workbook.cell(excel_row, second_column).unwrap_or("");
                if !second_value.trim().contains(condition.second_text.trim()) {
                    continue;
                }
            }

            if condition.value_type == "Col" {
                let column = condition
                    .column
                    .as_deref()
                    .ok_or("CTFESD column rule has no FD_CNROCOL")?;
                let column_index = condition
                    .column_index
                    .ok_or("CTFESD column rule has no FD_CNROCOL")?;
                let source = workbook.cell(excel_row, column_index).unwrap_or("");
                value_column = Some(column.to_owned());
                value = if rule.sequence == "04" && condition.start == 0 && condition.end == 0 {
                    legacy_number_parts(source).1.trim().to_owned()
                } else {
                    let sliced = legacy_slice(source, condition.start, condition.end)?;
                    if rule.sequence == "04" {
                        sliced.trim().replace(' ', "")
                    } else {
                        sliced
                    }
                };
            } else {
                value = condition.value.clone();
                value_column = Some(condition.column.clone().unwrap_or_default());
            }
            if condition.consolidate {
                consolidate_key = Some(condition.keyword.trim().to_owned());
            }
            break;
        }
    }
    Ok((value, value_column, consolidate_key))
}

fn default_value(
    rule: &FieldRule,
    excel_row: usize,
    workbook: &Worksheet,
    original: &str,
) -> Result<(String, Option<String>)> {
    let default = rule.default.trim();
    if !default.contains('|') {
        return Ok((default.to_owned(), None));
    }
    let parts = default.chars().collect::<Vec<_>>();
    if parts.len() < 9 || parts[1] != '|' || parts[5] != '|' {
        return Err(format!("CTFESC default expression {default:?} is invalid").into());
    }
    let column = parts[0].to_string();
    let column_index = excel_column_index(&column)?;
    let start = parse_fixed_position(&parts[2..5]).unwrap_or(1).max(1);
    let configured_end = parse_fixed_position(&parts[6..9]).unwrap_or(0);
    let end = if configured_end > 0 && configured_end >= start {
        configured_end
    } else {
        original.chars().count()
    };
    let source = workbook.cell(excel_row, column_index).unwrap_or("");
    Ok((legacy_slice(source, start, end)?, Some(column)))
}

fn parse_fixed_position(value: &[char]) -> Option<usize> {
    value
        .iter()
        .collect::<String>()
        .trim()
        .parse::<usize>()
        .ok()
}

fn configured_invalid_date_rows(path: &Path) -> Result<i64> {
    let Some(description) = tablas_generales::lookup_description(path, "93", "CNTLINEA")? else {
        return Ok(5);
    };
    let prefix = description.chars().take(5).collect::<String>();
    let rounded = visual_basic_val(&prefix).round_ties_even();
    if !rounded.is_finite() || rounded < i32::MIN as f64 || rounded > i32::MAX as f64 {
        return Err("Table 93 CNTLINEA does not fit a 32-bit integer".into());
    }
    let value = rounded as i32;
    Ok(if value == 0 { 5 } else { i64::from(value) })
}

fn visual_basic_val(value: &str) -> f64 {
    let bytes = value.as_bytes();
    let mut start = 0;
    while bytes
        .get(start)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c))
    {
        start += 1;
    }
    let mut index = start;
    if bytes
        .get(index)
        .is_some_and(|byte| matches!(byte, b'+' | b'-'))
    {
        index += 1;
    }
    let mut digits = 0;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        digits += 1;
        index += 1;
    }
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            digits += 1;
            index += 1;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    let mantissa_end = index;
    if bytes
        .get(index)
        .is_some_and(|byte| matches!(byte, b'e' | b'E'))
    {
        let mut exponent_end = index + 1;
        if bytes
            .get(exponent_end)
            .is_some_and(|byte| matches!(byte, b'+' | b'-'))
        {
            exponent_end += 1;
        }
        let exponent_start = exponent_end;
        while bytes.get(exponent_end).is_some_and(u8::is_ascii_digit) {
            exponent_end += 1;
        }
        if exponent_end > exponent_start {
            index = exponent_end;
        } else {
            index = mantissa_end;
        }
    }
    value[start..index].parse().unwrap_or(0.0)
}

fn field_for_concept(concept: &str) -> Option<&'static str> {
    match concept.trim().to_ascii_lowercase().as_str() {
        "fecha" => Some("date"),
        "referencia" => Some("reference"),
        "tipo documento" => Some("document_type"),
        "numero documento" => Some("document_number"),
        "monto cargo (-)" => Some("charge"),
        "monto abono (+)" => Some("credit"),
        "saldo" => Some("running_balance"),
        _ => None,
    }
}

fn map_amount_field(value: &str, sequence: &str, same_column: bool) -> Result<String> {
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    let amount = parse_amount(value, true)?;
    let value = match (sequence, same_column) {
        ("05", true) if amount < 0 => amount.checked_neg().ok_or("bank amount overflow")?,
        ("05", true) => 0,
        ("06", true) if amount < 0 => 0,
        ("06", true) => amount,
        _ => amount.checked_abs().ok_or("bank amount overflow")?,
    };
    Ok(money(value))
}

fn absolute_amount(value: &str, strip_commas: bool) -> Result<String> {
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    let value = if strip_commas {
        value.replace(',', "")
    } else {
        value.to_owned()
    };
    let amount = parse_amount(&value, false)?;
    Ok(money(amount.checked_abs().ok_or("bank amount overflow")?))
}

fn parse_amount(value: &str, strip_commas: bool) -> Result<i128> {
    let value = if strip_commas {
        value.replace(',', "")
    } else {
        value.to_owned()
    };
    cents(value.trim()).map_err(|_| format!("invalid bank amount {value:?}").into())
}

fn normalize_date(value: &str) -> Option<String> {
    let value = value.trim().split_whitespace().next()?;
    if valid_date(value) {
        return Some(value.to_owned());
    }
    let parts = value.split('/').collect::<Vec<_>>();
    if parts.len() != 3 {
        return None;
    }
    let day = parts[0].parse::<u32>().ok()?;
    let month = parts[1].parse::<u32>().ok()?;
    let year = parts[2].parse::<u32>().ok()?;
    let normalized = format!("{year:04}-{month:02}-{day:02}");
    valid_date(&normalized).then_some(normalized)
}
