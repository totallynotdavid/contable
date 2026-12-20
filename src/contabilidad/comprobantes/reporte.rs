use super::JournalAmounts;
use crate::{
    contabilidad::importes::money,
    contabilidad::lado_asiento::LadoAsiento,
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const REPORT_COLUMNS: usize = 39;

#[derive(Default)]
struct Comprobante {
    date: String,
    subjournal: String,
    voucher: String,
    status: String,
    description: String,
    conversion: String,
    conversion_type: String,
    exchange_rate: String,
    exchange_date: String,
    source_currency: String,
    rate_selection: String,
    observation: String,
    currencies: BTreeSet<String>,
    totals: BTreeMap<String, (String, String)>,
}

struct Detalle {
    sequence: String,
    currency: String,
    account: String,
    annex: String,
    cost_center: String,
    debit: String,
    credit: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    area: String,
    memo: String,
    reference_annex: String,
    conversion_type: String,
    rate_date: String,
    rate_selection: String,
    exchange_rate: String,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    subjournals: Option<&Path>,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    spacing: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut relation = Vec::new();
    super::relacion::por_subdiario(
        states,
        journal,
        subjournal,
        voucher_start,
        voucher_end,
        &mut relation,
    )?;
    emitir_seleccionados(
        states,
        journal,
        subjournals,
        subjournal,
        voucher_start,
        voucher_end,
        spacing,
        "",
        "",
        &relation,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn emitir_por_rango_meses(
    states: &Path,
    journal: &Path,
    subjournals: Option<&Path>,
    month_start: &str,
    month_end: &str,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    spacing: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut relation = Vec::new();
    super::relacion::por_rango_meses(
        states,
        journal,
        month_start,
        month_end,
        subjournal,
        voucher_start,
        voucher_end,
        &mut relation,
    )?;
    emitir_seleccionados(
        states,
        journal,
        subjournals,
        subjournal,
        voucher_start,
        voucher_end,
        spacing,
        month_start,
        month_end,
        &relation,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn emitir_seleccionados(
    states: &Path,
    journal: &Path,
    subjournals: Option<&Path>,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    spacing: &str,
    month_start: &str,
    month_end: &str,
    relation: &[u8],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty() || voucher_start.is_empty() || voucher_end.is_empty() {
        return Err("subjournal and voucher range are required".into());
    }
    if voucher_start > voucher_end {
        return Err("invalid voucher range".into());
    }
    if !matches!(spacing, "1" | "2") {
        return Err("spacing must be 1 or 2".into());
    }
    let subjournal_name = subjournals
        .map(crate::contabilidad::subdiarios::load_names)
        .transpose()?
        .map(|names| {
            names
                .get(subjournal)
                .cloned()
                .ok_or_else(|| format!("unknown subjournal {subjournal}"))
        })
        .transpose()?
        .unwrap_or_default();

    let mut selected = seleccionados(&relation)?;
    cargar_metadata(states, &mut selected)?;

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date_column = column(&journal_headers, "date")?;
    let subjournal_column = column(&journal_headers, "subjournal")?;
    let voucher_column = column(&journal_headers, "voucher")?;
    let account_column = column(&journal_headers, "account")?;
    let side_column = column(&journal_headers, "side")?;
    let amounts = JournalAmounts::from_headers(&journal_headers)?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let sequence_column = optional_column(&journal_headers, "sequence");
    let annex_column = optional_column(&journal_headers, "annex");
    let cost_center_column = optional_column(&journal_headers, "cost_center");
    let document_type_column = optional_column(&journal_headers, "document_type");
    let document_number_column = optional_column(&journal_headers, "document_number");
    let document_date_column = optional_column(&journal_headers, "document_date");
    let due_date_column = optional_column(&journal_headers, "due_date");
    let area_column = optional_column(&journal_headers, "area");
    let memo_column = optional_column(&journal_headers, "memo")
        .or_else(|| optional_column(&journal_headers, "glosa"));
    let reference_annex_column = optional_column(&journal_headers, "reference_annex");
    let line_conversion_type_column = optional_column(&journal_headers, "conversion_type");
    let line_rate_date_column = optional_column(&journal_headers, "rate_date");
    let line_rate_selection_column = optional_column(&journal_headers, "rate_selection");
    let line_exchange_rate_column = optional_column(&journal_headers, "exchange_rate");
    let mut details: BTreeMap<_, Vec<Detalle>> = BTreeMap::new();
    let mut line_numbers: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        let key = (
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
        );
        let Some(voucher) = selected.get_mut(&key) else {
            continue;
        };
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row[date_column] != voucher.date || row[account_column].is_empty() {
            return Err(format!("row {row_number}: invalid voucher detail").into());
        }
        let entries = amounts.entries_by_currency(&row, row_number)?;
        if entries.is_empty() {
            return Err(format!("row {row_number}: missing currency amount").into());
        }
        let line_number = line_numbers.entry(key.clone()).or_default();
        *line_number += 1;
        let generated_sequence = format!("{line_number:03}");
        let sequence = value_at(&row, sequence_column);
        let sequence = if sequence.is_empty() {
            generated_sequence
        } else {
            sequence.to_owned()
        };
        let side = LadoAsiento::from_detail_code(&row[side_column])
            .ok_or_else(|| format!("row {row_number}: invalid debit/credit side"))?;
        for (currency, value) in entries {
            voucher.currencies.insert(currency.clone());
            let mut detail = Detalle {
                sequence: sequence.clone(),
                currency,
                account: row[account_column].to_owned(),
                annex: value_at(&row, annex_column).to_owned(),
                cost_center: value_at(&row, cost_center_column).to_owned(),
                debit: String::new(),
                credit: String::new(),
                document_type: value_at(&row, document_type_column).to_owned(),
                document_number: value_at(&row, document_number_column).to_owned(),
                document_date: value_at(&row, document_date_column).to_owned(),
                due_date: value_at(&row, due_date_column).to_owned(),
                area: value_at(&row, area_column).to_owned(),
                memo: value_at(&row, memo_column).to_owned(),
                reference_annex: value_at(&row, reference_annex_column).to_owned(),
                conversion_type: value_at(&row, line_conversion_type_column).to_owned(),
                rate_date: value_at(&row, line_rate_date_column).to_owned(),
                rate_selection: value_at(&row, line_rate_selection_column).to_owned(),
                exchange_rate: value_at(&row, line_exchange_rate_column).to_owned(),
            };
            if side.is_debit() {
                detail.debit = money(value);
            } else {
                detail.credit = money(value);
            }
            details.entry(key.clone()).or_default().push(detail);
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record([
        "record_type",
        "parity",
        "subjournal",
        "subjournal_name",
        "voucher_start",
        "voucher_end",
        "spacing",
        "date",
        "voucher",
        "status",
        "description",
        "currencies",
        "conversion",
        "conversion_type",
        "exchange_rate",
        "exchange_date",
        "observation",
        "sequence",
        "currency",
        "account",
        "annex",
        "cost_center",
        "debit",
        "credit",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "area",
        "memo",
        "reference_annex",
        "source_currency",
        "rate_selection",
        "line_conversion_type",
        "line_rate_date",
        "line_rate_selection",
        "line_exchange_rate",
        "month_start",
        "month_end",
    ])?;
    let mut criteria = blank_record();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = subjournal.to_owned();
    criteria[3] = subjournal_name.clone();
    criteria[4] = voucher_start.to_owned();
    criteria[5] = voucher_end.to_owned();
    criteria[6] = spacing.to_owned();
    criteria[37] = month_start.to_owned();
    criteria[38] = month_end.to_owned();
    writer.write_record(criteria)?;

    for (key, voucher) in selected {
        let mut voucher_row = blank_record();
        voucher_row[0] = "voucher".to_owned();
        voucher_row[1] = "partial".to_owned();
        voucher_row[2] = voucher.subjournal.clone();
        voucher_row[3] = subjournal_name.clone();
        voucher_row[4] = voucher_start.to_owned();
        voucher_row[5] = voucher_end.to_owned();
        voucher_row[6] = spacing.to_owned();
        voucher_row[7] = voucher.date.clone();
        voucher_row[8] = voucher.voucher.clone();
        voucher_row[9] = voucher.status.clone();
        voucher_row[10] = voucher.description.clone();
        voucher_row[11] = voucher
            .currencies
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        voucher_row[12] = voucher.conversion.clone();
        voucher_row[13] = voucher.conversion_type.clone();
        voucher_row[14] = voucher.exchange_rate.clone();
        voucher_row[15] = voucher.exchange_date.clone();
        voucher_row[16] = voucher.observation.clone();
        voucher_row[31] = voucher.source_currency.clone();
        voucher_row[32] = voucher.rate_selection.clone();
        writer.write_record(voucher_row)?;

        if let Some(voucher_details) = details.remove(&key) {
            for detail in voucher_details {
                let mut detail_row = blank_record();
                detail_row[0] = "detail".to_owned();
                detail_row[2] = voucher.subjournal.clone();
                detail_row[3] = subjournal_name.clone();
                detail_row[4] = voucher_start.to_owned();
                detail_row[5] = voucher_end.to_owned();
                detail_row[6] = spacing.to_owned();
                detail_row[7] = voucher.date.clone();
                detail_row[8] = voucher.voucher.clone();
                detail_row[17] = detail.sequence;
                detail_row[18] = detail.currency;
                detail_row[19] = detail.account;
                detail_row[20] = detail.annex;
                detail_row[21] = detail.cost_center;
                detail_row[22] = detail.debit;
                detail_row[23] = detail.credit;
                detail_row[24] = detail.document_type;
                detail_row[25] = detail.document_number;
                detail_row[26] = detail.document_date;
                detail_row[27] = detail.due_date;
                detail_row[28] = detail.area;
                detail_row[29] = detail.memo;
                detail_row[30] = detail.reference_annex;
                detail_row[33] = detail.conversion_type;
                detail_row[34] = detail.rate_date;
                detail_row[35] = detail.rate_selection;
                detail_row[36] = detail.exchange_rate;
                writer.write_record(detail_row)?;
            }
        }
        for (currency, (debit, credit)) in voucher.totals {
            let mut total_row = blank_record();
            total_row[0] = "total".to_owned();
            total_row[2] = voucher.subjournal.clone();
            total_row[7] = voucher.date.clone();
            total_row[8] = voucher.voucher.clone();
            total_row[18] = currency;
            total_row[22] = debit;
            total_row[23] = credit;
            writer.write_record(total_row)?;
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
    let currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit_total")?;
    let credit = column(&headers, "credit_total")?;
    let status = column(&headers, "status")?;
    let mut selected = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let entry = selected.entry(key.clone()).or_insert_with(|| Comprobante {
            date: row[date].to_owned(),
            subjournal: key.0.clone(),
            voucher: key.1.clone(),
            status: row[status].to_owned(),
            ..Comprobante::default()
        });
        if !row[currency].is_empty() {
            entry.currencies.insert(row[currency].to_owned());
            entry.totals.insert(
                row[currency].to_owned(),
                (row[debit].to_owned(), row[credit].to_owned()),
            );
        }
    }
    Ok(selected)
}

fn cargar_metadata(
    states: &Path,
    selected: &mut BTreeMap<(String, String), Comprobante>,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let mut reader = csv::Reader::from_reader(state_data.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let description = optional_column(&headers, "description");
    let conversion = optional_column(&headers, "conversion");
    let conversion_type = optional_column(&headers, "conversion_type");
    let exchange_rate = optional_column(&headers, "exchange_rate");
    let exchange_date = optional_column(&headers, "exchange_date");
    let source_currency = optional_column(&headers, "source_currency");
    let rate_selection = optional_column(&headers, "rate_selection");
    let observation = optional_column(&headers, "observation")
        .or_else(|| optional_column(&headers, "observations"));
    for row in reader.records() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let Some(selected_voucher) = selected.get_mut(&key) else {
            continue;
        };
        let stored_source_currency = value_at(&row, source_currency);
        if !stored_source_currency.is_empty() && !matches!(stored_source_currency, "MN" | "US") {
            return Err(format!("invalid source currency for voucher {}/{}", key.0, key.1).into());
        }
        selected_voucher.description = value_at(&row, description).to_owned();
        selected_voucher.conversion = match value_at(&row, conversion) {
            "" | "N" => "N".to_owned(),
            value => value.to_owned(),
        };
        selected_voucher.conversion_type = value_at(&row, conversion_type).to_owned();
        selected_voucher.exchange_rate = value_at(&row, exchange_rate).to_owned();
        selected_voucher.exchange_date = value_at(&row, exchange_date).to_owned();
        selected_voucher.source_currency = stored_source_currency.to_owned();
        selected_voucher.rate_selection = value_at(&row, rate_selection).to_owned();
        selected_voucher.observation = value_at(&row, observation).to_owned();
    }
    Ok(())
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at<'a>(row: &'a csv::StringRecord, column: Option<usize>) -> &'a str {
    column.map_or("", |index| &row[index])
}

fn blank_record() -> Vec<String> {
    vec![String::new(); REPORT_COLUMNS]
}
