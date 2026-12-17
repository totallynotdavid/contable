use super::comprobantes::{
    self,
    conversion::{self, TipoConversion},
    unique_columns,
};
use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, journal_row_is_deleted};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const CHANGE_HEADERS: [&str; 4] = ["field", "match", "replacement", "match_only"];
const STATE_CONVERSION_FIELDS: [(&str, &str); 6] = [
    ("conversion", "voucher_conversion"),
    ("conversion_type", "voucher_conversion_type"),
    ("exchange_rate", "voucher_exchange_rate"),
    ("exchange_date", "voucher_exchange_date"),
    ("rate_selection", "voucher_rate_selection"),
    ("source_currency", "voucher_source_currency"),
];

struct Change {
    match_value: String,
    replacement: String,
    match_only: bool,
}

pub fn listar_fuentes(
    journal: &Path,
    new_date: &str,
    include_previous_year: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(new_date) {
        return Err("invalid copy date".into());
    }
    let current_year = &new_date[..4];
    let previous_year = current_year.parse::<u16>()?.checked_sub(1);
    if include_previous_year && previous_year.is_none() {
        return Err("copy date has no preceding exercise".into());
    }
    let previous_year = previous_year.map(|year| format!("{year:04}"));
    let source = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(source.as_slice());
    let headers = reader.headers()?.clone();
    unique_columns(&headers, "journal")?;
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut sources = BTreeSet::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "journal row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let source_date = &row[date];
        if !comprobantes::valid_date(source_date) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        let year = &source_date[..4];
        if year != current_year && previous_year.as_deref() != Some(year) {
            continue;
        }
        if row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("journal row {} has an empty voucher key", index + 2).into());
        }
        sources.insert((
            source_date.to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        ));
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["source_date", "subjournal", "voucher"])?;
    for (date, subjournal, voucher) in sources {
        writer.write_record([date, subjournal, voucher])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn emitir(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let template = plantilla_copiada(
        &journal_data,
        subjournal,
        voucher,
        source_date,
        new_date,
        voucher_description,
        None,
    )?;
    out.write_all(&template)?;
    Ok(())
}

pub fn emitir_con_estado(
    journal: &Path,
    states: &Path,
    subjournal: &str,
    voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let states_data = fs::read(states)?;
    let metadata = load_source_metadata(&states_data, subjournal, voucher, source_date)?;
    let template = plantilla_copiada(
        &journal_data,
        subjournal,
        voucher,
        source_date,
        new_date,
        voucher_description,
        Some(&metadata),
    )?;
    out.write_all(&template)?;
    Ok(())
}

pub fn emitir_con_conversion(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    source_date: &str,
    new_date: &str,
    source_currency: &str,
    conversion: TipoConversion<'_>,
    voucher_description: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let template = plantilla_copiada(
        &journal_data,
        subjournal,
        voucher,
        source_date,
        new_date,
        voucher_description,
        None,
    )?;
    let converted = convertir_copia(&template, source_currency, conversion)?;
    out.write_all(&converted)?;
    Ok(())
}

fn convertir_copia(
    template: &[u8],
    source_currency: &str,
    conversion: TipoConversion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if !matches!(source_currency, "MN" | "US") {
        return Err("source currency must be MN or US".into());
    }
    let mut reader = csv::Reader::from_reader(template);
    let headers = reader.headers()?.clone();
    let columns = unique_columns(&headers, "copied voucher")?;
    let mn_amount = column(&headers, "mn_amount")?;
    let us_amount = column(&headers, "us_amount")?;
    if columns.contains_key("currency") || columns.contains_key("amount") {
        return Err("copied voucher has an invalid amount schema".into());
    }
    let source_amount = if source_currency == "MN" {
        mn_amount
    } else {
        us_amount
    };
    let opposite_amount = if source_currency == "MN" {
        us_amount
    } else {
        mn_amount
    };
    let detail_conversion_columns = [
        "conversion_type",
        "rate_date",
        "rate_selection",
        "exchange_rate",
    ];
    let detail_conversion = detail_conversion_columns
        .iter()
        .filter_map(|name| columns.get(*name).copied())
        .collect::<Vec<_>>();
    if !detail_conversion.is_empty() && detail_conversion.len() != detail_conversion_columns.len() {
        return Err("copied voucher must contain all per-line conversion columns".into());
    }

    let mut input_headers = csv::StringRecord::new();
    for (index, header) in headers.iter().enumerate() {
        if index == mn_amount {
            input_headers.push_field("amount");
        } else if index != us_amount {
            input_headers.push_field(header);
        }
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&input_headers)?;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "copied voucher row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        if !row[opposite_amount].is_empty() && cents(&row[opposite_amount])? != 0 {
            return Err("conversion copy requires every source line to use one currency".into());
        }
        if detail_conversion
            .iter()
            .any(|column| !row[*column].is_empty())
        {
            return Err("conversion copy cannot replace stored per-line conversion rates".into());
        }
        let mut input_row = csv::StringRecord::new();
        for (column, value) in row.iter().enumerate() {
            if column == mn_amount {
                input_row.push_field(&row[source_amount]);
            } else if column != us_amount {
                input_row.push_field(value);
            }
        }
        writer.write_record(&input_row)?;
    }
    conversion::convertir_bytes(&writer.into_inner()?, source_currency, conversion)
}

fn load_source_metadata(
    data: &[u8],
    selected_subjournal: &str,
    selected_voucher: &str,
    source_date: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let columns = unique_columns(&headers, "voucher states")?;
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut metadata = None;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "voucher state row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        if row.get(date) != Some(source_date)
            || row.get(subjournal) != Some(selected_subjournal)
            || row.get(voucher) != Some(selected_voucher)
        {
            continue;
        }
        if metadata.is_some() {
            return Err("source voucher has duplicate state rows".into());
        }
        let mut values = BTreeMap::new();
        for (state_field, voucher_field) in STATE_CONVERSION_FIELDS {
            if let Some(index) = columns.get(state_field) {
                let value = row[*index].to_owned();
                if !value.is_empty() {
                    match state_field {
                        "conversion" if !matches!(value.as_str(), "S" | "N") => {
                            return Err("source state has an invalid conversion flag".into());
                        }
                        "source_currency" if !matches!(value.as_str(), "MN" | "US") => {
                            return Err("source state has an invalid source currency".into());
                        }
                        _ => {}
                    }
                    values.insert(voucher_field.to_owned(), value);
                }
            }
        }
        metadata = Some(values);
    }
    metadata.ok_or_else(|| "source voucher has no matching state row".into())
}

fn plantilla_copiada(
    source: &[u8],
    selected_subjournal: &str,
    selected_voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
    source_metadata: Option<&BTreeMap<String, String>>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if selected_subjournal.is_empty() || selected_voucher.is_empty() {
        return Err("source subjournal and voucher are required".into());
    }
    if !comprobantes::valid_date(source_date) {
        return Err("invalid source date".into());
    }
    if !comprobantes::valid_date(new_date) {
        return Err("invalid copy date".into());
    }
    if voucher_description.is_some_and(|description| description.chars().count() > 40) {
        return Err("voucher description must contain at most 40 characters".into());
    }
    let mut reader = csv::Reader::from_reader(source);
    let headers = reader.headers()?.clone();
    let columns = unique_columns(&headers, "journal")?;
    for field in STATE_CONVERSION_FIELDS.map(|(_, voucher_field)| voucher_field) {
        if columns.contains_key(field) {
            return Err(format!("journal contains reserved voucher metadata field {field}").into());
        }
    }
    let has_mn_amount = columns.contains_key("mn_amount");
    let has_us_amount = columns.contains_key("us_amount");
    let has_single_currency = columns.contains_key("currency");
    let has_single_amount = columns.contains_key("amount");
    let bimonetary = has_mn_amount || has_us_amount;
    if has_mn_amount != has_us_amount
        || (bimonetary && (has_single_currency || has_single_amount))
        || (!bimonetary && (!has_single_currency || !has_single_amount))
    {
        return Err("journal must use either currency/amount or mn_amount/us_amount".into());
    }
    let conversion_columns = [
        "conversion_type",
        "rate_date",
        "rate_selection",
        "exchange_rate",
    ];
    let conversion_column_count = conversion_columns
        .iter()
        .filter(|name| columns.contains_key(**name))
        .count();
    if conversion_column_count != 0 && conversion_column_count != conversion_columns.len() {
        return Err("journal must contain all four per-line conversion columns".into());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let side = column(&headers, "side")?;
    let automatic_origin = columns.get(comprobantes::AUTOMATIC_ORIGIN_COLUMN).copied();
    let currency = columns.get("currency").copied();
    let amount = columns.get("amount").copied();
    let mn_amount = columns.get("mn_amount").copied();
    let us_amount = columns.get("us_amount").copied();
    if voucher_description.is_some() && columns.contains_key("voucher_description") {
        return Err("voucher_description is reserved for voucher header metadata".into());
    }
    let mut selected = Vec::<csv::StringRecord>::new();
    let mut totals = BTreeMap::<String, (i128, i128)>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "journal row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if &row[subjournal] != selected_subjournal
            || &row[voucher] != selected_voucher
            || &row[date] != source_date
        {
            continue;
        }
        if let Some(origin) = automatic_origin {
            match row[origin].as_ref() {
                "" => {}
                comprobantes::FIXED_DESTINATION_ORIGIN
                | comprobantes::COST_CENTER_TRANSFER_ORIGIN => continue,
                value => {
                    return Err(
                        format!("source voucher has unknown automatic origin {value}").into(),
                    );
                }
            }
        }
        let amounts = if bimonetary {
            [
                ("MN", &row[mn_amount.unwrap()]),
                ("US", &row[us_amount.unwrap()]),
            ]
            .into_iter()
            .map(|(currency, value)| {
                let value = if value.is_empty() { 0 } else { cents(value)? };
                Ok::<_, Box<dyn Error>>((currency, value))
            })
            .collect::<Result<Vec<_>, _>>()?
        } else {
            let currency = &row[currency.unwrap()];
            if !matches!(currency.as_ref(), "MN" | "US") {
                return Err("source voucher has an invalid currency".into());
            }
            vec![(currency.as_ref(), cents(&row[amount.unwrap()])?)]
        };
        for (currency, value) in amounts {
            let (debit, credit) = totals.entry(currency.to_owned()).or_default();
            let total = match &row[side] {
                "D" | "+" => debit,
                "H" | "-" => credit,
                _ => return Err("source voucher has an invalid debit/credit side".into()),
            };
            *total = total
                .checked_add(value)
                .ok_or("source voucher amount total overflow")?;
        }
        selected.push(row);
    }
    if selected.is_empty() {
        return Err("voucher not found".into());
    }
    if totals.values().any(|(debit, credit)| debit != credit) {
        return Err("source voucher is unbalanced".into());
    }

    let conversion_type = columns.get("conversion_type").copied();
    let has_converted_detail = bimonetary
        && conversion_type.is_some_and(|column| selected.iter().any(|row| !row[column].is_empty()));
    let mut metadata = source_metadata.cloned().unwrap_or_default();
    if has_converted_detail {
        if metadata
            .get("voucher_conversion")
            .is_some_and(|value| value == "N")
        {
            return Err("source state marks a converted detail voucher as unconverted".into());
        }
        metadata.insert("voucher_conversion".to_owned(), "S".to_owned());
        if !metadata.contains_key("voucher_source_currency") {
            if let Some(currency) = infer_source_currency(
                &selected,
                mn_amount.unwrap(),
                us_amount.unwrap(),
                conversion_type.unwrap(),
            )? {
                metadata.insert("voucher_source_currency".to_owned(), currency.to_owned());
            }
        }
    }
    if new_date != source_date {
        if let Some(selection) = metadata
            .get("voucher_conversion_type")
            .and_then(|kind| daily_rate_selection(kind))
            .map(str::to_owned)
        {
            metadata.insert("voucher_conversion_type".to_owned(), "F".to_owned());
            metadata.insert("voucher_exchange_date".to_owned(), source_date.to_owned());
            metadata.insert("voucher_rate_selection".to_owned(), selection);
        }
    }

    let mut output_headers = if bimonetary {
        headers.iter().map(str::to_owned).collect()
    } else {
        let mut output = Vec::new();
        for name in &headers {
            match name.as_ref() {
                "currency" => {}
                "amount" => {
                    output.push("mn_amount".to_owned());
                    output.push("us_amount".to_owned());
                }
                _ => output.push(name.to_owned()),
            }
        }
        output
    };
    if voucher_description.is_some() {
        output_headers.push("voucher_description".to_owned());
    }
    output_headers.extend(metadata.keys().cloned());

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for source_row in selected {
        let copied_daily_rate = if bimonetary && new_date != source_date {
            conversion_type.and_then(|column| daily_rate_selection(&source_row[column]))
        } else {
            None
        };
        let copied_row: Result<Vec<_>, Box<dyn Error>> = output_headers
            .iter()
            .map(|name| {
                if let Some(value) = metadata.get(name) {
                    return Ok(value.clone());
                }
                Ok(match name.as_str() {
                    "date" => new_date.to_owned(),
                    "voucher" => "AUTO".to_owned(),
                    "conversion_type" if copied_daily_rate.is_some() => "F".to_owned(),
                    "rate_date" if copied_daily_rate.is_some() => source_date.to_owned(),
                    "rate_selection" if copied_daily_rate.is_some() => {
                        copied_daily_rate.unwrap().to_owned()
                    }
                    "voucher_description" => voucher_description.unwrap_or_default().to_owned(),
                    "mn_amount" if !bimonetary => {
                        let value = cents(&source_row[amount.unwrap()])?;
                        if source_row.get(currency.unwrap()) == Some("MN") {
                            money(value)
                        } else {
                            String::new()
                        }
                    }
                    "us_amount" if !bimonetary => {
                        let value = cents(&source_row[amount.unwrap()])?;
                        if source_row.get(currency.unwrap()) == Some("US") {
                            money(value)
                        } else {
                            String::new()
                        }
                    }
                    field => {
                        let index = columns
                            .get(field)
                            .ok_or_else(|| format!("unsupported voucher field {field}"))?;
                        source_row[*index].to_owned()
                    }
                })
            })
            .collect();
        writer.write_record(copied_row?)?;
    }
    Ok(writer.into_inner()?)
}

fn infer_source_currency(
    rows: &[csv::StringRecord],
    mn_amount: usize,
    us_amount: usize,
    conversion_type: usize,
) -> Result<Option<&'static str>, Box<dyn Error>> {
    let (mut source_mn, mut source_us, mut source_unknown) = (false, false, false);
    for row in rows {
        if !row[conversion_type].is_empty() {
            source_mn = true;
            continue;
        }
        let mn = !row[mn_amount].is_empty() && cents(&row[mn_amount])? != 0;
        let us = !row[us_amount].is_empty() && cents(&row[us_amount])? != 0;
        match (mn, us) {
            (true, false) => source_mn = true,
            (false, true) => source_us = true,
            (true, true) => source_unknown = true,
            (false, false) => {}
        }
    }
    Ok(match (source_mn, source_us, source_unknown) {
        (true, false, false) => Some("MN"),
        (false, true, false) => Some("US"),
        _ => None,
    })
}

fn daily_rate_selection(kind: &str) -> Option<&'static str> {
    match kind {
        "M" => Some("buy"),
        "V" => Some("sell"),
        _ => None,
    }
}

pub fn aplicar_cambios(
    template: &Path,
    changes: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let template_data = fs::read(template)?;
    let changes_data = fs::read(changes)?;
    let updated = aplicar_cambios_bytes(&template_data, &changes_data)?;
    out.write_all(&updated)?;
    Ok(())
}

fn aplicar_cambios_bytes(template: &[u8], changes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(template);
    let headers = reader.headers()?.clone();
    let columns = unique_columns(&headers, "copied voucher")?;
    let mut change_reader = csv::Reader::from_reader(changes);
    if change_reader.headers()?.iter().ne(CHANGE_HEADERS) {
        return Err("change columns must be field,match,replacement,match_only".into());
    }

    let mut by_field = HashMap::<String, Vec<Change>>::new();
    let mut seen_matches = HashSet::<(String, String)>::new();
    for (index, row) in change_reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != CHANGE_HEADERS.len() {
            return Err(format!("change row {row_number}: wrong number of columns").into());
        }
        let field = row[0].trim();
        if field.is_empty() || !columns.contains_key(field) {
            return Err(format!("change row {row_number}: unknown field {field}").into());
        }
        if matches!(
            field,
            "subjournal" | "voucher" | comprobantes::AUTOMATIC_ORIGIN_COLUMN
        ) {
            return Err(
                format!("change row {row_number}: field {field} cannot be replaced").into(),
            );
        }
        let match_only = match row[3].trim() {
            "S" => true,
            "N" => false,
            _ => return Err(format!("change row {row_number}: match_only must be S or N").into()),
        };
        let match_value = row[1].to_owned();
        if !match_only && !match_value.is_empty() {
            return Err(format!(
                "change row {row_number}: match must be blank when match_only is N"
            )
            .into());
        }
        let field_changes = by_field.entry(field.to_owned()).or_default();
        if (!match_only && !field_changes.is_empty())
            || field_changes.iter().any(|change| !change.match_only)
        {
            return Err(
                format!("change row {row_number}: field {field} has conflicting rules").into(),
            );
        }
        if match_only && !seen_matches.insert((field.to_owned(), match_value.clone())) {
            return Err(
                format!("change row {row_number}: duplicate match for field {field}").into(),
            );
        }
        field_changes.push(Change {
            match_value,
            replacement: row[2].to_owned(),
            match_only,
        });
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("template row {}: wrong number of columns", index + 2).into());
        }
        let mut row = record.iter().map(str::to_owned).collect::<Vec<_>>();
        for (field, field_changes) in &by_field {
            let column = columns[field];
            if let Some(change) = field_changes
                .iter()
                .find(|change| !change.match_only || row[column] == change.match_value)
            {
                row[column] = change.replacement.clone();
            }
        }
        writer.write_record(row)?;
    }
    Ok(writer.into_inner()?)
}
