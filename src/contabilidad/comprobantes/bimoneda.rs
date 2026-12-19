use crate::{
    contabilidad::{comprobantes::JournalAmounts, importes::money},
    vouchers::{self, column},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

#[derive(Clone)]
struct Comprobante {
    date: String,
    subjournal: String,
    voucher: String,
    status: String,
    description: String,
}

struct Detalle {
    currency: String,
    account: String,
    side: String,
    amount: String,
    memo: String,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    signatures: &str,
    page_mode: &str,
    glosa_chars: &str,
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
    let glosa_chars = glosa_chars.parse::<usize>()?;

    let mut relation = Vec::new();
    super::relacion::por_subdiario(
        states,
        journal,
        subjournal,
        voucher_start,
        voucher_end,
        &mut relation,
    )?;
    let mut selected = seleccionados(&relation)?;

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let description_column = state_headers.iter().position(|name| name == "description");
    if let Some(description_column) = description_column {
        for row in state_reader.records() {
            let row = row?;
            let key = (
                row[state_subjournal].to_owned(),
                row[state_voucher].to_owned(),
            );
            if let Some(voucher) = selected.get_mut(&key) {
                voucher.description = row[description_column].to_owned();
            }
        }
    }

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    let subjournal_column = column(&journal_headers, "subjournal")?;
    let voucher_column = column(&journal_headers, "voucher")?;
    let account = column(&journal_headers, "account")?;
    let side = column(&journal_headers, "side")?;
    let amounts = JournalAmounts::from_headers(&journal_headers)?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let memo = journal_headers
        .iter()
        .position(|name| name == "memo")
        .or_else(|| journal_headers.iter().position(|name| name == "glosa"));
    let mut details: BTreeMap<_, Vec<Detalle>> = BTreeMap::new();
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        let key = (
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
        );
        let Some(selected_voucher) = selected.get(&key) else {
            continue;
        };
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row[date] != selected_voucher.date || row[account].is_empty() {
            return Err(format!("row {row_number}: invalid voucher detail").into());
        }
        let entries = amounts.entries_by_currency(&row, row_number)?;
        if entries.is_empty() {
            return Err(format!("row {row_number}: missing currency amount").into());
        }
        let memo: String = memo
            .map(|column| row[column].chars().take(glosa_chars).collect())
            .unwrap_or_default();
        for (currency, value) in entries {
            details.entry(key.clone()).or_default().push(Detalle {
                currency,
                account: row[account].to_owned(),
                side: row[side].to_owned(),
                amount: money(value),
                memo: memo.clone(),
            });
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    let glosa_chars = glosa_chars.to_string();
    writer.write_record([
        "record_type",
        "parity",
        "date",
        "subjournal",
        "voucher",
        "status",
        "description",
        "currency",
        "account",
        "side",
        "amount",
        "memo",
        "signatures",
        "page_mode",
        "glosa_chars",
        "voucher_start",
        "voucher_end",
    ])?;
    writer.write_record([
        "criteria",
        "partial",
        "",
        subjournal,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        signatures,
        page_mode,
        &glosa_chars,
        voucher_start,
        voucher_end,
    ])?;

    for (key, voucher) in selected {
        writer.write_record([
            "voucher",
            "",
            &voucher.date,
            &voucher.subjournal,
            &voucher.voucher,
            &voucher.status,
            &voucher.description,
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
        ])?;
        if let Some(voucher_details) = details.remove(&key) {
            for detail in voucher_details {
                writer.write_record([
                    "detail",
                    "",
                    &voucher.date,
                    &voucher.subjournal,
                    &voucher.voucher,
                    "",
                    "",
                    &detail.currency,
                    &detail.account,
                    &detail.side,
                    &detail.amount,
                    &detail.memo,
                    "",
                    "",
                    "",
                    "",
                    "",
                ])?;
            }
        }
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn seleccionados(data: &[u8]) -> Result<BTreeMap<(String, String), Comprobante>, Box<dyn Error>> {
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
        selected.entry(key.clone()).or_insert(Comprobante {
            date: row[date].to_owned(),
            subjournal: key.0,
            voucher: key.1,
            status: row[status].to_owned(),
            description: String::new(),
        });
    }
    Ok(selected)
}
