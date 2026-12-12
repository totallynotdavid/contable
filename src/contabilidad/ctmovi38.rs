use super::ctmovi09::{self, Row};
use crate::contabilidad::comprobantes;
use crate::vouchers;
use csv::{Reader, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const PART_HEADERS: [&str; 21] = [
    "entry_part",
    "entry_date",
    "entry_item",
    "provider",
    "account",
    "side",
    "amount",
    "annex",
    "cost_center",
    "area",
    "due_date",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "payment_method",
    "account_tax_rate_type",
    "memo",
];
const SELECTION_HEADERS: [&str; 1] = ["entry_part"];
const SOURCE_FIELDS: [&str; 3] = [
    "source_entry_part",
    "source_entry_date",
    "source_entry_item",
];
#[derive(Clone)]
struct PartLine {
    part: String,
    date: String,
    item: String,
    detail: Row,
}

pub fn preparar_journal(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut prepared = Vec::new();
    ctmovi09::preparar_journal(path, &mut prepared)?;
    let mut reader = Reader::from_reader(prepared.as_slice());
    let mut headers = reader.headers()?.clone();
    let existing: HashSet<_> = headers.iter().collect();
    if SOURCE_FIELDS.iter().any(|field| existing.contains(field)) {
        return Err("journal already has CTMOVI38 source-entry columns".into());
    }
    let original_len = headers.len();
    for field in SOURCE_FIELDS {
        headers.push_field(field);
    }
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(&headers)?;
    for record in reader.records() {
        let record = record?;
        if record.len() != original_len {
            return Err("journal row has a different number of columns than its header".into());
        }
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        row.resize(headers.len(), String::new());
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    parts_path: &Path,
    selected_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    entry_date_start: &str,
    entry_date_end: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(entry_date_start)
        || !comprobantes::valid_date(entry_date_end)
        || entry_date_start > entry_date_end
    {
        return Err(
            "entry-part date range must be valid YYYY-MM-DD dates in ascending order".into(),
        );
    }

    let header = ctmovi09::read_purchase_header(header_path)?;
    if header["provider"].trim().is_empty() {
        return Err("purchase header provider is required to select entry parts".into());
    }
    let conversion = comprobantes::conversion::seleccionar(
        &header["conversion_type"],
        &header["rate_date"],
        &header["rate_selection"],
        &header["custom_rate"],
        rates_path,
    )?;
    let conversion_rate = conversion
        .as_ref()
        .map(|tipo| comprobantes::conversion::resolved_rate_units(&header["date"], tipo))
        .transpose()?;
    let selected = read_selection(selected_path)?;
    let parts = read_parts(parts_path)?;
    let selected_lines = select_parts(
        &parts,
        &selected,
        &header["provider"],
        entry_date_start,
        entry_date_end,
    )?;
    if selected_lines.is_empty() {
        return Err("selected entry parts contain no valued item lines".into());
    }
    reject_posted_parts(journal_path, &selected)?;

    let details = selected_lines
        .iter()
        .map(|part| part.detail.clone())
        .collect();
    let mut generated = Vec::new();
    ctmovi09::generar_desde_datos(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header.clone(),
        details,
        "ctmovi38",
        general_tables_path,
        general_settings_path,
        conversion_rate,
        &mut generated,
    )?;
    let mut referenced = Vec::new();
    add_source_references(&generated, &selected_lines, &mut referenced)?;
    if let Some(conversion) = conversion {
        let converted = comprobantes::conversion::convertir_journal_bytes(&referenced, conversion)?;
        out.write_all(&converted)?;
        Ok(())
    } else {
        out.write_all(&referenced)?;
        Ok(())
    }
}

fn read_selection(path: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let records = read_records(path, &SELECTION_HEADERS, "entry-part selection")?;
    if records.is_empty() {
        return Err("entry-part selection must contain at least one row".into());
    }
    let mut seen = HashSet::new();
    records
        .into_iter()
        .map(|row| {
            let part = clean(&row[0]);
            if part.is_empty() || !seen.insert(part.clone()) {
                return Err("entry-part selection has an empty or duplicate entry_part".into());
            }
            Ok(part)
        })
        .collect()
}

fn read_parts(path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut extended_headers = PART_HEADERS.to_vec();
    extended_headers.extend(ctmovi09::DETAIL_TAX_FIELDS);
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(PART_HEADERS.iter().copied());
    let extended = headers.iter().eq(extended_headers.iter().copied());
    if !legacy && !extended {
        return Err(format!(
            "warehouse entry parts columns must be {} or {}",
            PART_HEADERS.join(","),
            extended_headers.join(",")
        )
        .into());
    }
    reader
        .records()
        .enumerate()
        .map(|(index, result)| {
            let record = result?;
            if record.len() != headers.len() {
                return Err(format!(
                    "warehouse entry parts row {} has a different number of columns than its header",
                    index + 2
                )
                .into());
            }
            Ok(record.iter().map(clean).collect())
        })
        .collect()
}

fn select_parts(
    rows: &[Vec<String>],
    selected: &[String],
    provider: &str,
    date_start: &str,
    date_end: &str,
) -> Result<Vec<PartLine>, Box<dyn Error>> {
    let selected_set: HashSet<_> = selected.iter().map(String::as_str).collect();
    let mut identities: HashMap<String, (String, String)> = HashMap::new();
    let mut item_keys = HashSet::new();
    let mut parts_with_items = HashSet::new();
    let mut lines = Vec::new();
    let detail_fields = if rows.first().is_some_and(|values| {
        values.len() == PART_HEADERS.len() + ctmovi09::DETAIL_TAX_FIELDS.len()
    }) {
        ctmovi09::DETAIL_HEADERS
            .iter()
            .chain(ctmovi09::DETAIL_TAX_FIELDS.iter())
            .copied()
            .collect::<Vec<_>>()
    } else {
        ctmovi09::DETAIL_HEADERS.to_vec()
    };
    for (index, values) in rows.iter().enumerate() {
        let row_number = index + 2;
        let part = clean(&values[0]);
        let date = clean(&values[1]);
        let item = clean(&values[2]);
        let row_provider = clean(&values[3]);
        if part.is_empty() || item.is_empty() || row_provider.is_empty() {
            return Err(format!(
                "warehouse entry parts row {row_number}: entry_part, entry_item, and provider are required"
            )
            .into());
        }
        if !comprobantes::valid_date(&date) {
            return Err(format!(
                "warehouse entry parts row {row_number}: entry_date must be a valid YYYY-MM-DD date"
            )
            .into());
        }
        if let Some((prior_date, prior_provider)) = identities.get(&part) {
            if *prior_date != date || *prior_provider != row_provider {
                return Err(format!(
                    "warehouse entry part {part} has inconsistent date or provider values"
                )
                .into());
            }
        } else {
            identities.insert(part.clone(), (date.clone(), row_provider.clone()));
        }
        if !item_keys.insert((part.clone(), item.clone())) {
            return Err(format!(
                "warehouse entry parts row {row_number}: duplicate entry_part and entry_item"
            )
            .into());
        }
        if !selected_set.contains(part.as_str())
            || row_provider != provider
            || date.as_str() < date_start
            || date.as_str() > date_end
        {
            continue;
        }
        let detail = detail_fields
            .iter()
            .zip(values[4..].iter())
            .map(|(field, value)| ((*field).to_owned(), clean(value)))
            .collect();
        parts_with_items.insert(part.clone());
        lines.push(PartLine {
            part,
            date,
            item,
            detail,
        });
    }

    for part in selected {
        let Some((date, row_provider)) = identities.get(part) else {
            return Err(
                format!("selected entry part {part} was not found in warehouse data").into(),
            );
        };
        if *row_provider != provider || date.as_str() < date_start || date.as_str() > date_end {
            return Err(format!(
                "selected entry part {part} is outside the supplier or date range"
            )
            .into());
        }
        if !parts_with_items.contains(part) {
            return Err(format!("selected entry part {part} has no item lines").into());
        }
    }
    Ok(lines)
}

fn reject_posted_parts(path: &Path, selected: &[String]) -> Result<(), Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let part_column = headers
        .iter()
        .position(|field| field == SOURCE_FIELDS[0])
        .ok_or("journal is missing source_entry_part; run ctmovi38 preparar-journal first")?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    for field in SOURCE_FIELDS.iter().skip(1) {
        if !headers.iter().any(|header| header == *field) {
            return Err(
                format!("journal is missing {field}; run ctmovi38 preparar-journal first").into(),
            );
        }
    }
    let selected: HashSet<_> = selected.iter().map(String::as_str).collect();
    for (index, row) in reader.records().enumerate() {
        let record = row?;
        if vouchers::journal_row_is_deleted(&record, deleted_column, index + 2)? {
            continue;
        }
        if let Some(part) = record.get(part_column)
            && selected.contains(part)
        {
            return Err(format!("entry part {part} is already present in the journal").into());
        }
    }
    Ok(())
}

fn add_source_references(
    generated: &[u8],
    parts: &[PartLine],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = Reader::from_reader(generated);
    let headers = reader.headers()?.clone();
    let indexes: Vec<_> = SOURCE_FIELDS
        .iter()
        .map(|field| {
            headers
                .iter()
                .position(|header| header == *field)
                .ok_or_else(|| format!("generated voucher is missing {field}"))
        })
        .collect::<Result<_, _>>()?;
    let original_len = headers.len();
    if indexes.iter().any(|index| *index >= original_len) {
        return Err("invalid source-entry columns".into());
    }
    let mut records = Vec::new();
    for record in reader.records() {
        records.push(record?);
    }
    let source_start = records
        .len()
        .checked_sub(parts.len())
        .filter(|start| *start > 0)
        .ok_or("generated purchase voucher has fewer lines than selected PE data")?;

    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    for (index, record) in records.into_iter().enumerate() {
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        if row.len() != original_len {
            return Err(
                "generated voucher row has a different number of columns than its header".into(),
            );
        }
        if let Some(source) = index
            .checked_sub(source_start)
            .and_then(|part| parts.get(part))
        {
            row[indexes[0]] = source.part.clone();
            row[indexes[1]] = source.date.clone();
            row[indexes[2]] = source.item.clone();
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn read_records(
    path: &Path,
    expected: &[&str],
    label: &str,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected.iter().copied()) {
        return Err(format!("{label} columns must be {}", expected.join(",")).into());
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.len() != expected.len() {
            return Err(
                format!("{label} row has a different number of columns than its header").into(),
            );
        }
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}

fn clean(value: &str) -> String {
    if value == "-" {
        String::new()
    } else {
        value.to_owned()
    }
}
