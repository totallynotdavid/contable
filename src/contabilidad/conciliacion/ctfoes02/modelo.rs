use super::{excel_column_index, legacy_number_parts, legacy_slice, legacy_text};
use crate::{
    contabilidad::comprobantes::valid_date,
    vouchers::{cents, money},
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
    mut out: impl Write,
) -> Result<()> {
    let mut workbook_reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_path(source_path)?;
    let workbook_rows = workbook_reader
        .records()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let workbook_width = workbook_rows.iter().map(|row| row.len()).max().unwrap_or(0);
    if workbook_width == 0 {
        return Err("workbook CSV has no cells".into());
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
    for row in 1..=workbook_rows.len() {
        let (date, _, _) = resolve_value(
            date_rule,
            row,
            &workbook_rows,
            workbook_width,
            &conditions,
            true,
        )?;
        if normalize_date(&date).is_none() {
            continue;
        }
        let (amount, _, _) = resolve_value(
            first_amount_rule,
            row,
            &workbook_rows,
            workbook_width,
            &conditions,
            true,
        )?;
        if parse_amount(&amount, true).is_err() {
            continue;
        }
        first_data_row = Some(row);
        break;
    }
    let first_data_row =
        first_data_row.ok_or("workbook CSV has no date row matching the selected CTFESC format")?;
    let max_invalid_date_rows = match max_invalid_date_rows {
        Some(0) | None => 5,
        Some(value) => value,
    };

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record([
        "date",
        "reference",
        "document_type",
        "document_number",
        "charge",
        "credit",
        "itf_key",
        "consolidate_itf",
        "running_balance",
    ])?;

    let mut invalid_date_rows = 0;
    for excel_row in first_data_row..=workbook_rows.len() {
        let raw_date = legacy_text(
            cell(
                &workbook_rows,
                workbook_width,
                excel_row,
                date_rule.column_index,
            )?
            .trim(),
        );
        if normalize_date(&raw_date).is_none() {
            invalid_date_rows += 1;
            if invalid_date_rows > max_invalid_date_rows {
                break;
            }
            continue;
        }
        invalid_date_rows = 0;

        let mut values = BTreeMap::<&str, String>::new();
        let mut itf_key = String::new();
        let mut consolidate = false;
        for (index, rule) in rules.iter().enumerate() {
            let (mut value, value_column, condition_key) = resolve_value(
                rule,
                excel_row,
                &workbook_rows,
                workbook_width,
                &conditions,
                false,
            )?;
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
            values.insert(rule.field, value.trim().to_owned());
        }

        let date = values.get("date").map(String::as_str).unwrap_or("");
        writer.write_record([
            date,
            values.get("reference").map(String::as_str).unwrap_or(""),
            values
                .get("document_type")
                .map(String::as_str)
                .unwrap_or(""),
            values
                .get("document_number")
                .map(String::as_str)
                .unwrap_or(""),
            values.get("charge").map(String::as_str).unwrap_or(""),
            values.get("credit").map(String::as_str).unwrap_or(""),
            &itf_key,
            if consolidate { "S" } else { "" },
            values
                .get("running_balance")
                .map(String::as_str)
                .unwrap_or(""),
        ])?;
    }
    writer.flush()?;
    Ok(())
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
    workbook: &[csv::StringRecord],
    width: usize,
    conditions: &BTreeMap<String, Vec<ConditionRule>>,
    defaults_for_blank: bool,
) -> Result<(String, Option<String>, Option<String>)> {
    let raw = cell(workbook, width, excel_row, rule.column_index)?.trim();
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

    let mut value = default_value(rule, excel_row, workbook, width, &raw)?;
    let mut value_column = Some(rule.column.clone());
    let mut consolidate_key = None;
    if let Some(rules) = conditions.get(&rule.sequence) {
        for condition in rules {
            if !raw.contains(condition.keyword.trim()) {
                continue;
            }
            if let Some(second_column) = condition.second_column {
                let second_value = cell(workbook, width, excel_row, second_column)?;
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
                let source = cell(workbook, width, excel_row, column_index)?;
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
    workbook: &[csv::StringRecord],
    width: usize,
    original: &str,
) -> Result<String> {
    let default = rule.default.trim();
    if !default.contains('|') {
        return Ok(default.to_owned());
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
    let source = cell(workbook, width, excel_row, column_index)?;
    legacy_slice(source, start, end)
}

fn parse_fixed_position(value: &[char]) -> Option<usize> {
    value
        .iter()
        .collect::<String>()
        .trim()
        .parse::<usize>()
        .ok()
}

fn cell(
    workbook: &[csv::StringRecord],
    _width: usize,
    excel_row: usize,
    column: usize,
) -> Result<&str> {
    if excel_row == 0 {
        return Err("Excel row numbers start at 1".into());
    }
    Ok(workbook
        .get(excel_row - 1)
        .and_then(|row| row.get(column))
        .unwrap_or(""))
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
