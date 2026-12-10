use crate::{
    contabilidad::ganancias_perdidas::load_workpaper,
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let workpaper = load_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        "71",
        cost_centers,
        annexes,
        document_types,
    )?;
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date_column = column(&headers, "date")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let currency_column = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side_column = column(&headers, "side")?;
    let amount_column = column(&headers, "amount")?;
    let memo_column = headers.iter().position(|header| header == "memo");
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "parity",
        "format_code",
        "format_name",
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "account_name",
        "side",
        "debit",
        "credit",
        "memo",
    ])?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date = &row[date_column];
        if date.get(..7) != Some(month)
            || &row[currency_column] != currency
            || (month.ends_with("-01") && &row[subjournal_column] == "00")
        {
            continue;
        }
        let account_code = &row[account_column];
        let Some(account) = workpaper.accounts.get(account_code) else {
            return Err(format!("unknown account {account_code}").into());
        };
        if account.format_code.is_empty() {
            continue;
        }
        let Some(format_name) = workpaper.format_names.get(&account.format_code) else {
            continue;
        };
        let amount = cents(&row[amount_column])?;
        let (side, debit, credit) = match &row[side_column] {
            "D" | "+" => ("D", money(amount), money(0)),
            "H" | "-" => ("H", money(0), money(amount)),
            _ => return Err("invalid debit/credit side".into()),
        };
        writer.write_record([
            "partial".to_owned(),
            account.format_code.clone(),
            format_name.clone(),
            date.to_owned(),
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
            currency.to_owned(),
            account_code.to_owned(),
            account.name.clone(),
            side.to_owned(),
            debit,
            credit,
            memo_column
                .map(|index| row[index].to_owned())
                .unwrap_or_default(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
