use crate::{contabilidad::ctbanc01, vouchers::column};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 11] = [
    "record_type",
    "bank",
    "bank_description",
    "ledger_account",
    "account_name",
    "currency",
    "balance_date",
    "current_balance_mn",
    "current_balance_us",
    "filter_currency",
    "parity_status",
];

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
    let bank = column(&source_headers, "bank")?;
    let bank_description = column(&source_headers, "bank_description")?;
    let ledger_account = column(&source_headers, "ledger_account")?;
    let account_name = column(&source_headers, "account_name")?;
    let currency = column(&source_headers, "currency")?;
    let balance_date = column(&source_headers, "balance_date")?;
    let current_balance_mn = column(&source_headers, "current_balance_mn")?;
    let current_balance_us = column(&source_headers, "current_balance_us")?;
    let filter_currency = column(&source_headers, "filter_currency")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;

    for record in reader.records() {
        let record = record?;
        match &record[record_type] {
            "criteria" => writer.write_record([
                "criteria",
                "",
                "",
                "",
                "",
                "",
                &record[balance_date],
                "",
                "",
                &record[filter_currency],
                "partial",
            ])?,
            "balance" => writer.write_record([
                "balance",
                &record[bank],
                &record[bank_description],
                &record[ledger_account],
                &record[account_name],
                &record[currency],
                &record[balance_date],
                &record[current_balance_mn],
                &record[current_balance_us],
                "",
                "partial",
            ])?,
            other => return Err(format!("unknown CTBANC01 record type {other}").into()),
        }
    }

    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
