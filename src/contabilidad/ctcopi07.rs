use super::comprobantes::{self, unique_columns};
use crate::vouchers::{cents, column, money};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const CHANGE_HEADERS: [&str; 4] = ["field", "match", "replacement", "match_only"];

struct Change {
    match_value: String,
    replacement: String,
    match_only: bool,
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
    )?;
    out.write_all(&template)?;
    Ok(())
}

fn plantilla_copiada(
    source: &[u8],
    selected_subjournal: &str,
    selected_voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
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
    if columns.contains_key("mn_amount") || columns.contains_key("us_amount") {
        return Err("journal uses reserved bimonetary amount columns".into());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    if voucher_description.is_some() && columns.contains_key("voucher_description") {
        return Err("voucher_description is reserved for voucher header metadata".into());
    }
    let mut selected = Vec::<(csv::StringRecord, String, i128)>::new();
    let mut totals = BTreeMap::<String, (i128, i128)>::new();
    for row in reader.records() {
        let row = row?;
        if &row[subjournal] != selected_subjournal
            || &row[voucher] != selected_voucher
            || &row[date] != source_date
        {
            continue;
        }
        if !matches!(&row[currency], "MN" | "US") {
            return Err("source voucher has an invalid currency".into());
        }
        let value = cents(&row[amount])?;
        let (debit, credit) = totals.entry(row[currency].to_owned()).or_default();
        let total = match &row[side] {
            "D" | "+" => debit,
            "H" | "-" => credit,
            _ => return Err("source voucher has an invalid debit/credit side".into()),
        };
        *total = total
            .checked_add(value)
            .ok_or("source voucher amount total overflow")?;
        let row_currency = row[currency].to_owned();
        selected.push((row, row_currency, value));
    }
    if selected.is_empty() {
        return Err("voucher not found".into());
    }
    if totals.values().any(|(debit, credit)| debit != credit) {
        return Err("source voucher is unbalanced".into());
    }

    let mut output_headers = Vec::new();
    for name in &headers {
        match name.as_ref() {
            "currency" => {}
            "amount" => {
                output_headers.push("mn_amount".to_owned());
                output_headers.push("us_amount".to_owned());
            }
            _ => output_headers.push(name.to_owned()),
        }
    }
    if voucher_description.is_some() {
        output_headers.push("voucher_description".to_owned());
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for (source_row, source_currency, value) in selected {
        let value = money(value);
        let row: Result<Vec<_>, Box<dyn Error>> = output_headers
            .iter()
            .map(|name| {
                Ok(match name.as_str() {
                    "date" => new_date.to_owned(),
                    "subjournal" => source_row[subjournal].to_owned(),
                    "voucher" => "AUTO".to_owned(),
                    "mn_amount" if source_currency == "MN" => value.clone(),
                    "mn_amount" => String::new(),
                    "us_amount" if source_currency == "US" => value.clone(),
                    "us_amount" => String::new(),
                    "voucher_description" => voucher_description.unwrap_or_default().to_owned(),
                    field => {
                        let index = columns
                            .get(field)
                            .ok_or_else(|| format!("unsupported voucher field {field}"))?;
                        source_row[*index].to_owned()
                    }
                })
            })
            .collect();
        writer.write_record(row?)?;
    }
    Ok(writer.into_inner()?)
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
        if matches!(field, "subjournal" | "voucher") {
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
