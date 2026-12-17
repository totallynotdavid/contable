use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{centros_costo, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{cmp::Ordering, collections::HashMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 19] = [
    "record_type",
    "parity",
    "legacy_status",
    "month",
    "cost_center",
    "cost_center_name",
    "voucher_date",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "bank_reference",
    "memo",
    "currency",
    "side",
    "amount",
];

struct Movement {
    voucher_date: String,
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    bank_reference: String,
    memo: String,
    currency: String,
    side: String,
    amount: String,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    month: &str,
    center: &str,
    annex_start: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let center_name = centers
        .get(center)
        .ok_or_else(|| format!("unknown cost center {center}"))?;
    let account_names = plan_de_cuentas::load_active_account_names(&fs::read(accounts)?)?;
    let movements = select_movements(
        &fs::read(journal)?,
        month,
        center,
        annex_start,
        &account_names,
    )?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        "obsolete",
        month,
        center,
        center_name,
        "",
        "",
        "",
        "",
        annex_start,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for movement in movements {
        writer.write_record([
            "detail".to_owned(),
            "partial".to_owned(),
            "obsolete".to_owned(),
            month.to_owned(),
            center.to_owned(),
            center_name.to_owned(),
            movement.voucher_date,
            movement.account,
            movement.account_name,
            movement.annex_type,
            movement.annex,
            movement.document_type,
            movement.document_number,
            movement.document_date,
            movement.bank_reference,
            movement.memo,
            movement.currency,
            movement.side,
            movement.amount,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if !crate::contabilidad::comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must use YYYY-MM format".into());
    }
    Ok(())
}

fn select_movements(
    journal: &[u8],
    month: &str,
    center: &str,
    annex_start: &str,
    account_names: &HashMap<String, String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let cost_center = column(&headers, "cost_center")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex_type = optional_column(&headers, "annex_type");
    let annex = optional_column(&headers, "annex");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let bank_reference = optional_column(&headers, "bank_reference");
    let memo = optional_column(&headers, "memo");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    if annex_start != "-" && annex.is_none() {
        return Err("journal is missing annex column required by annex-start filter".into());
    }
    let mut movements = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)?
            || &row[cost_center] != center
            || row[date].get(..7) != Some(month)
        {
            continue;
        }
        if !crate::contabilidad::comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let annex_code = value_at(&row, annex);
        if annex_start != "-" && annex_code < annex_start {
            continue;
        }
        let account_code = &row[account];
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let currency_code = &row[currency];
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {row_number}: unsupported currency {currency_code}").into());
        }
        let side_code = match &row[side] {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let amount = cents(&row[amount])
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        movements.push(Movement {
            voucher_date: row[date].to_owned(),
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            annex_type: value_at(&row, annex_type).to_owned(),
            annex: annex_code.to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            bank_reference: value_at(&row, bank_reference).to_owned(),
            memo: value_at(&row, memo).to_owned(),
            currency: currency_code.to_owned(),
            side: side_code.to_owned(),
            amount: money(amount),
        });
    }
    movements.sort_by(compare_movements);
    Ok(movements)
}

fn compare_movements(left: &Movement, right: &Movement) -> Ordering {
    (
        &left.voucher_date,
        &left.account,
        &left.annex_type,
        &left.annex,
        &left.document_type,
        &left.document_number,
    )
        .cmp(&(
            &right.voucher_date,
            &right.account,
            &right.annex_type,
            &right.annex,
            &right.document_type,
            &right.document_number,
        ))
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map(|index| &row[index]).unwrap_or_default()
}
