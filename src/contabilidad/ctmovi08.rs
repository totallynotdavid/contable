use crate::contabilidad::{
    comprobantes::JournalAmounts, importes::money, lado_asiento::LadoAsiento,
};
use crate::vouchers::{column, journal_row_is_deleted};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const REPORT_COLUMNS: usize = 18;

#[derive(Default)]
struct Comprobante {
    date: String,
    status: String,
    description: String,
    source_currency: String,
}

struct Detalle {
    sequence: String,
    currency: String,
    account: String,
    side: String,
    amount: String,
    memo: String,
}

type VoucherKey = (String, String);

pub fn emitir(
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    signatures: &str,
    page_mode: &str,
    print_glosa: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty() || voucher_start.is_empty() || voucher_end.is_empty() {
        return Err("subjournal and voucher range are required".into());
    }
    if voucher_start > voucher_end {
        return Err("invalid voucher range".into());
    }
    if !matches!(signatures, "1" | "2" | "3") {
        return Err("signatures must be 1, 2, or 3".into());
    }
    if !matches!(page_mode, "completa" | "media") {
        return Err("page mode must be completa or media".into());
    }
    if !matches!(print_glosa, "S" | "N") {
        return Err("print glosa must be S or N".into());
    }

    let mut relation = Vec::new();
    super::comprobantes::relacion::por_subdiario(
        states,
        journal,
        subjournal,
        voucher_start,
        voucher_end,
        &mut relation,
    )?;
    let mut vouchers = selected_vouchers(&relation)?;
    load_state_metadata(states, &mut vouchers)?;

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let sequence = optional_column(&headers, "sequence");
    let memo = optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut details: BTreeMap<VoucherKey, Vec<Detalle>> = BTreeMap::new();
    let mut currencies: BTreeMap<VoucherKey, BTreeSet<String>> = BTreeMap::new();
    let mut line_numbers: BTreeMap<VoucherKey, usize> = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let key = (
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
        );
        let Some(selected) = vouchers.get(&key) else {
            continue;
        };
        let row_number = index + 2;
        if row[date] != selected.date || row[account].is_empty() {
            return Err(format!("row {row_number}: invalid voucher detail").into());
        }
        let entries = amounts.entries_by_currency(&row, row_number)?;
        if entries.is_empty() {
            return Err(format!("row {row_number}: missing currency amount").into());
        }
        LadoAsiento::from_detail_code(&row[side])
            .ok_or_else(|| format!("row {row_number}: invalid debit/credit side"))?;
        let line_number = line_numbers.entry(key.clone()).or_default();
        *line_number += 1;
        let sequence_value = sequence.map_or("", |column| &row[column]);
        let sequence_value = if sequence_value.is_empty() {
            format!("{line_number:03}")
        } else {
            sequence_value.to_owned()
        };
        for (currency, value) in entries {
            if !matches!(currency.as_str(), "MN" | "US") {
                return Err(format!("row {row_number}: invalid currency").into());
            }
            currencies
                .entry(key.clone())
                .or_default()
                .insert(currency.clone());
            details.entry(key.clone()).or_default().push(Detalle {
                sequence: sequence_value.clone(),
                currency,
                account: row[account].to_owned(),
                side: row[side].to_owned(),
                amount: money(value),
                memo: if print_glosa == "S" {
                    memo.map_or_else(String::new, |column| row[column].to_owned())
                } else {
                    String::new()
                },
            });
        }
    }

    for (key, voucher) in &mut vouchers {
        let available = currencies.get(key);
        if voucher.source_currency.is_empty() {
            match available {
                Some(available) if available.len() == 1 => {
                    voucher.source_currency = available.first().cloned().unwrap_or_default();
                }
                Some(available) if available.len() > 1 => {
                    return Err(format!(
                        "voucher {}/{} has multiple currencies but no recorded source currency",
                        key.0, key.1
                    )
                    .into());
                }
                _ => {}
            }
        }
        if !voucher.source_currency.is_empty()
            && !matches!(voucher.source_currency.as_str(), "MN" | "US")
        {
            return Err(format!("voucher {}/{} has invalid source currency", key.0, key.1).into());
        }
        if let Some(available) = available
            && !available.is_empty()
            && !voucher.source_currency.is_empty()
            && !available.contains(&voucher.source_currency)
        {
            return Err(format!(
                "voucher {}/{} source currency is absent from its journal details",
                key.0, key.1
            )
            .into());
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record([
        "record_type",
        "parity",
        "date",
        "subjournal",
        "voucher",
        "status",
        "description",
        "source_currency",
        "sequence",
        "account",
        "side",
        "amount",
        "memo",
        "signatures",
        "page_mode",
        "print_glosa",
        "voucher_start",
        "voucher_end",
    ])?;
    let mut criteria = blank_record();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[3] = subjournal.to_owned();
    criteria[13] = signatures.to_owned();
    criteria[14] = page_mode.to_owned();
    criteria[15] = print_glosa.to_owned();
    criteria[16] = voucher_start.to_owned();
    criteria[17] = voucher_end.to_owned();
    writer.write_record(criteria)?;

    for (key, voucher) in vouchers {
        let mut row = blank_record();
        row[0] = "voucher".to_owned();
        row[1] = "partial".to_owned();
        row[2] = voucher.date;
        row[3] = key.0.clone();
        row[4] = key.1.clone();
        row[5] = voucher.status;
        row[6] = voucher.description;
        row[7] = voucher.source_currency.clone();
        writer.write_record(row)?;
        if let Some(voucher_details) = details.remove(&key) {
            for detail in voucher_details
                .into_iter()
                .filter(|detail| detail_currency(detail, &voucher.source_currency))
            {
                let mut row = blank_record();
                row[0] = "detail".to_owned();
                row[1] = "partial".to_owned();
                row[3] = key.0.clone();
                row[4] = key.1.clone();
                row[7] = voucher.source_currency.clone();
                row[8] = detail.sequence;
                row[9] = detail.account;
                row[10] = detail.side;
                row[11] = detail.amount;
                row[12] = detail.memo;
                writer.write_record(row)?;
            }
        }
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn selected_vouchers(data: &[u8]) -> Result<BTreeMap<VoucherKey, Comprobante>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let mut selected = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        selected.entry(key).or_insert_with(|| Comprobante {
            date: row[date].to_owned(),
            status: row[status].to_owned(),
            ..Comprobante::default()
        });
    }
    Ok(selected)
}

fn load_state_metadata(
    path: &Path,
    vouchers: &mut BTreeMap<VoucherKey, Comprobante>,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let description = optional_column(&headers, "description");
    let source_currency = optional_column(&headers, "source_currency");
    if description.is_none() && source_currency.is_none() {
        return Ok(());
    }
    for row in reader.records() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if let Some(selected) = vouchers.get_mut(&key) {
            if let Some(column) = description {
                selected.description = row[column].to_owned();
            }
            if let Some(column) = source_currency {
                selected.source_currency = row[column].to_owned();
            }
        }
    }
    Ok(())
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn blank_record() -> Vec<String> {
    vec![String::new(); REPORT_COLUMNS]
}

fn detail_currency(detail: &Detalle, source_currency: &str) -> bool {
    detail.currency == source_currency
}
