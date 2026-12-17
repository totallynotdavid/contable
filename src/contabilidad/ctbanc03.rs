use crate::{
    contabilidad::ctbanc01,
    contabilidad::importes::{cents, money},
    vouchers::column,
};
use csv::StringRecord;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 10] = [
    "record_type",
    "balance_date",
    "currency",
    "bank_account_count",
    "previous_balance",
    "income",
    "expense",
    "current_balance",
    "filter_currency",
    "parity_status",
];

#[derive(Default)]
struct CurrencyTotals {
    bank_accounts: usize,
    previous: i128,
    income: i128,
    expense: i128,
    current: i128,
}

#[derive(Default)]
struct CorporateTotals {
    mn: CurrencyTotals,
    us: CurrencyTotals,
}

pub fn emit(
    journal: &Path,
    accounts: &Path,
    bank_accounts: &Path,
    balance_date: &str,
    currency_filter: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut account_report = Vec::new();
    ctbanc01::emit(
        journal,
        accounts,
        bank_accounts,
        balance_date,
        currency_filter,
        &mut account_report,
    )?;

    let mut reader = csv::Reader::from_reader(account_report.as_slice());
    let source_headers = reader.headers()?.clone();
    let record_type = column(&source_headers, "record_type")?;
    let source_date = column(&source_headers, "balance_date")?;
    let source_filter = column(&source_headers, "filter_currency")?;
    let previous_us = column(&source_headers, "previous_balance_us")?;
    let income_us = column(&source_headers, "income_us")?;
    let expense_us = column(&source_headers, "expense_us")?;
    let current_us = column(&source_headers, "current_balance_us")?;
    let previous_mn = column(&source_headers, "previous_balance_mn")?;
    let income_mn = column(&source_headers, "income_mn")?;
    let expense_mn = column(&source_headers, "expense_mn")?;
    let current_mn = column(&source_headers, "current_balance_mn")?;
    let mut criteria = None;
    let mut totals = CorporateTotals::default();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        match &record[record_type] {
            "criteria" => {
                if criteria.is_some() {
                    return Err("duplicate CTBANC01 criteria row".into());
                }
                criteria = Some((
                    record[source_date].to_owned(),
                    record[source_filter].to_owned(),
                ));
            }
            "balance" => {
                add_account(
                    &mut totals.mn,
                    &record,
                    [previous_mn, income_mn, expense_mn, current_mn],
                    row_number,
                    "MN",
                )?;
                add_account(
                    &mut totals.us,
                    &record,
                    [previous_us, income_us, expense_us, current_us],
                    row_number,
                    "US",
                )?;
            }
            other => {
                return Err(
                    format!("row {row_number}: unknown CTBANC01 record type {other}").into(),
                );
            }
        }
    }

    let (balance_date, currency_filter) =
        criteria.ok_or("CTBANC01 report is missing its criteria row")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        &balance_date,
        "",
        "",
        "",
        "",
        "",
        "",
        &currency_filter,
        "partial",
    ])?;
    write_total(&mut writer, "MN", &balance_date, &totals.mn)?;
    write_total(&mut writer, "US", &balance_date, &totals.us)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn add_account(
    totals: &mut CurrencyTotals,
    record: &StringRecord,
    fields: [usize; 4],
    row_number: usize,
    currency: &str,
) -> Result<(), Box<dyn Error>> {
    let names = ["previous balance", "income", "expense", "current balance"];
    let mut amounts = [0_i128; 4];
    for index in 0..fields.len() {
        amounts[index] = cents(&record[fields[index]]).map_err(|error| {
            format!(
                "row {row_number}: invalid {currency} {}: {error}",
                names[index]
            )
        })?;
    }
    totals.bank_accounts = totals
        .bank_accounts
        .checked_add(1)
        .ok_or("bank account count overflow")?;
    totals.previous = totals
        .previous
        .checked_add(amounts[0])
        .ok_or("corporate previous balance overflow")?;
    totals.income = totals
        .income
        .checked_add(amounts[1])
        .ok_or("corporate income total overflow")?;
    totals.expense = totals
        .expense
        .checked_add(amounts[2])
        .ok_or("corporate expense total overflow")?;
    totals.current = totals
        .current
        .checked_add(amounts[3])
        .ok_or("corporate current balance overflow")?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    currency: &str,
    balance_date: &str,
    totals: &CurrencyTotals,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        "summary",
        balance_date,
        currency,
        &totals.bank_accounts.to_string(),
        &money(totals.previous),
        &money(totals.income),
        &money(totals.expense),
        &money(totals.current),
        "",
        "partial",
    ])?;
    Ok(())
}
