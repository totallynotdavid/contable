use super::comprobantes::{self, unique_columns};
use crate::vouchers::{cents, column, money};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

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
