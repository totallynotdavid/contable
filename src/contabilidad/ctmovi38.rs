use super::ctmovi09::{self, Row};
use crate::{contabilidad::comprobantes, vouchers::cents};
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
const CONVERSION_FIELDS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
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

    let header = read_purchase_header(header_path)?;
    if header["provider"].trim().is_empty() {
        return Err("purchase header provider is required to select entry parts".into());
    }
    let conversion = selected_conversion(&header, rates_path)?;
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
        &mut generated,
    )?;
    let mut referenced = Vec::new();
    add_source_references(&generated, &selected_lines, &header, &mut referenced)?;
    if let Some(conversion) = conversion {
        let (input, currency) = without_currency_column(&referenced)?;
        let converted = comprobantes::conversion::convertir_bytes(&input, &currency, conversion)?;
        out.write_all(&converted)?;
        Ok(())
    } else {
        out.write_all(&referenced)?;
        Ok(())
    }
}

fn read_purchase_header(path: &Path) -> Result<Row, Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers
        .iter()
        .eq(ctmovi09::PURCHASE_HEADERS.iter().copied());
    let extended = headers.iter().eq(ctmovi09::PURCHASE_HEADERS
        .iter()
        .chain(CONVERSION_FIELDS.iter())
        .copied());
    if !legacy && !extended {
        let mut expected = ctmovi09::PURCHASE_HEADERS.to_vec();
        expected.extend(CONVERSION_FIELDS);
        return Err(format!(
            "purchase header columns must be {} or {}",
            ctmovi09::PURCHASE_HEADERS.join(","),
            expected.join(",")
        )
        .into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("purchase header must contain exactly one row".into());
    }
    let record = &rows[0];
    if record.len() != headers.len() {
        return Err("purchase header row has a different number of columns than its header".into());
    }
    let mut header: Row = headers
        .iter()
        .zip(record.iter())
        .map(|(field, value)| (field.to_owned(), clean(value)))
        .collect();
    for field in CONVERSION_FIELDS {
        header.entry(field.to_owned()).or_default();
    }
    Ok(header)
}

fn selected_conversion<'a>(
    header: &'a Row,
    rates_path: Option<&'a Path>,
) -> Result<Option<comprobantes::conversion::TipoConversion<'a>>, Box<dyn Error>> {
    use comprobantes::conversion::TipoConversion;
    let kind = header["conversion_type"].as_str();
    let date = header["rate_date"].as_str();
    let selection = header["rate_selection"].as_str();
    let custom_rate = header["custom_rate"].as_str();
    let conversion = match kind {
        "" => {
            if !date.is_empty() || !selection.is_empty() || !custom_rate.is_empty() {
                return Err("conversion details require conversion_type".into());
            }
            if rates_path.is_some() {
                return Err("RATES.csv must be '-' when conversion is blank".into());
            }
            return Ok(None);
        }
        "M" | "V" => {
            if !date.is_empty() || !selection.is_empty() || !custom_rate.is_empty() {
                return Err("M/V conversion uses the voucher date and no extra rate fields".into());
            }
            TipoConversion::Diaria {
                tasas: rates_path.ok_or("M/V conversion requires a rate CSV")?,
                tipo: kind,
            }
        }
        "F" => {
            if !comprobantes::valid_date(date)
                || !matches!(selection, "buy" | "sell")
                || !custom_rate.is_empty()
            {
                return Err("F conversion needs a rate date and buy or sell selection".into());
            }
            TipoConversion::Fecha {
                tasas: rates_path.ok_or("F conversion requires a rate CSV")?,
                fecha: date,
                seleccion: selection,
            }
        }
        "C" => {
            if !date.is_empty() || !selection.is_empty() || custom_rate.is_empty() {
                return Err("C conversion needs a custom rate only".into());
            }
            if rates_path.is_some() {
                return Err("RATES.csv must be '-' for C conversion".into());
            }
            TipoConversion::Especial { tasa: custom_rate }
        }
        _ => return Err("conversion_type must be M, V, F, or C".into()),
    };
    Ok(Some(conversion))
}

fn without_currency_column(data: &[u8]) -> Result<(Vec<u8>, String), Box<dyn Error>> {
    let mut reader = Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let columns = comprobantes::unique_columns(&headers, "generated purchase voucher")?;
    let currency_column = *columns
        .get("currency")
        .ok_or("generated purchase voucher is missing currency")?;
    let mut rows = Vec::new();
    let mut currency: Option<String> = None;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "generated purchase voucher row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        let row_currency = record[currency_column].to_owned();
        if !matches!(row_currency.as_str(), "MN" | "US")
            || currency
                .as_ref()
                .is_some_and(|value| value != &row_currency)
        {
            return Err("generated purchase voucher must use one MN or US currency".into());
        }
        currency.get_or_insert(row_currency);
        rows.push(record);
    }
    let currency = currency.ok_or("generated purchase voucher has no lines")?;
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(
        headers
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (index != currency_column).then_some(value)),
    )?;
    for row in rows {
        writer.write_record(
            row.iter()
                .enumerate()
                .filter_map(|(index, value)| (index != currency_column).then_some(value)),
        )?;
    }
    Ok((writer.into_inner()?, currency))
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
    read_records(path, &PART_HEADERS, "warehouse entry parts")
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
        let detail = ctmovi09::DETAIL_HEADERS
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
    for field in SOURCE_FIELDS.iter().skip(1) {
        if !headers.iter().any(|header| header == *field) {
            return Err(
                format!("journal is missing {field}; run ctmovi38 preparar-journal first").into(),
            );
        }
    }
    let selected: HashSet<_> = selected.iter().map(String::as_str).collect();
    for record in reader.records() {
        let record = record?;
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
    header: &Row,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let generated_lines = 1
        + usize::from(nonzero(&header["igv_amount"])?)
        + usize::from(nonzero(&header["isc_amount"])?)
        + parts.len();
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
    if records.len() != generated_lines {
        return Err("generated purchase voucher has an unexpected number of lines".into());
    }

    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    for (index, record) in records.into_iter().enumerate() {
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        if row.len() != original_len {
            return Err(
                "generated voucher row has a different number of columns than its header".into(),
            );
        }
        if let Some(part) = index.checked_sub(generated_lines - parts.len()) {
            if let Some(source) = parts.get(part) {
                row[indexes[0]] = source.part.clone();
                row[indexes[1]] = source.date.clone();
                row[indexes[2]] = source.item.clone();
            }
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn nonzero(value: &str) -> Result<bool, Box<dyn Error>> {
    Ok(cents(value)? > 0)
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
