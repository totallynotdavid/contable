use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctregc22, ctregc23},
};
use std::{error::Error, io::Write, path::Path};

const COLUMNS: [&str; 7] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
];
const AMOUNT_COLUMNS: [usize; 3] = [
    ctregc22::TAXABLE_BASE,
    ctregc22::UNAFFECTED_BASE,
    ctregc22::TOTAL_AMOUNT,
];
const TAXABLE_BASE_OUTPUT_COLUMN: usize = COLUMNS.len() + 6;
const UNAFFECTED_BASE_OUTPUT_COLUMN: usize = COLUMNS.len() + 7;
const TOTAL_AMOUNT_OUTPUT_COLUMN: usize = COLUMNS.len() + 8;
const AMOUNT_OUTPUT_COLUMNS: [usize; 3] = [
    TAXABLE_BASE_OUTPUT_COLUMN,
    UNAFFECTED_BASE_OUTPUT_COLUMN,
    TOTAL_AMOUNT_OUTPUT_COLUMN,
];

pub fn emitir(
    archive_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let order = ctregc23::Order::parse(order)?;
    let archive = ctregc22::leer(archive_path)?;
    let mut purchases = archive
        .rows
        .into_iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
        .collect::<Vec<_>>();
    purchases.sort_by(|left, right| order.compare(left, right));

    let mut writer = csv::Writer::from_writer(out);
    let mut headers = COLUMNS.to_vec();
    headers.extend([
        "document_date",
        "due_date",
        "document_type",
        "document_number",
        "provider_name",
        "purchase_column",
        "taxable_base",
        "unaffected_base",
        "total_amount",
        "subjournal",
        "voucher",
        "exchange_rate",
    ]);
    writer.write_record(&headers)?;

    let mut criteria = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        order.number().to_owned(),
        order.label().to_owned(),
        String::new(),
    ];
    criteria.resize(headers.len(), String::new());
    writer.write_record(criteria)?;

    let mut totals = [0_i128; AMOUNT_COLUMNS.len()];
    let mut last_subjournal: Option<String> = None;
    for purchase in purchases {
        ctregc23::validar_compra(&purchase)?;
        for (total, index) in totals.iter_mut().zip(AMOUNT_COLUMNS) {
            if purchase[index].is_empty() {
                continue;
            }
            *total = total
                .checked_add(cents(&purchase[index])?)
                .ok_or("purchase report total overflow")?;
        }

        let subjournal = purchase[ctregc22::SUBJOURNAL].clone();
        let break_marker = if order.break_by_subjournal()
            && last_subjournal.as_deref() != Some(subjournal.as_str())
        {
            "S"
        } else {
            "N"
        };
        last_subjournal = Some(subjournal);

        let mut row = vec![
            "purchase".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            order.number().to_owned(),
            order.label().to_owned(),
            break_marker.to_owned(),
        ];
        row.extend([
            purchase[ctregc22::DOCUMENT_DATE].clone(),
            purchase[ctregc22::DUE_DATE].clone(),
            purchase[ctregc22::DOCUMENT_TYPE].clone(),
            purchase[ctregc22::DOCUMENT_NUMBER].clone(),
            purchase[ctregc22::PROVIDER_NAME].clone(),
            purchase[ctregc22::PURCHASE_COLUMN].clone(),
            purchase[ctregc22::TAXABLE_BASE].clone(),
            purchase[ctregc22::UNAFFECTED_BASE].clone(),
            purchase[ctregc22::TOTAL_AMOUNT].clone(),
            purchase[ctregc22::SUBJOURNAL].clone(),
            purchase[ctregc22::VOUCHER].clone(),
            String::new(),
        ]);
        writer.write_record(row)?;
    }

    let mut total = vec![
        "total".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        order.number().to_owned(),
        order.label().to_owned(),
        String::new(),
    ];
    total.resize(headers.len(), String::new());
    for (amount, output_index) in totals.into_iter().zip(AMOUNT_OUTPUT_COLUMNS) {
        total[output_index] = money(amount);
    }
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}
