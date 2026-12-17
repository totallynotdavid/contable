use crate::{
    contabilidad::balance_comprobacion,
    contabilidad::importes::{cents, money},
    vouchers::column,
};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 12] = [
    "record_type",
    "parity",
    "period",
    "account",
    "name",
    "type",
    "currency",
    "debit",
    "credit",
    "debit_balance",
    "credit_balance",
    "filter_include_order",
];

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
    debit_balance: i128,
    credit_balance: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    currency: &str,
    include_order: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(include_order, "S" | "N") {
        return Err("include-order must be S or N".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let mut balances = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            account_start: None,
            account_end: None,
            currency: Some(currency),
        },
        cost_centers,
        annexes,
        document_types,
        &mut balances,
    )?;

    let mut reader = csv::Reader::from_reader(balances.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let row_currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let debit_balance = column(&headers, "debit_balance")?;
    let credit_balance = column(&headers, "credit_balance")?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[6] = currency.to_owned();
    criteria[11] = include_order.to_owned();
    writer.write_record(criteria)?;

    let mut totals = Totals::default();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if &row[row_currency] != currency {
            return Err("balance workpaper returned a different currency".into());
        }
        if include_order == "N" && &row[kind] == "O" {
            continue;
        }
        let values = Totals {
            debit: cents(&row[debit]).map_err(|error| format!("row {}: {error}", index + 2))?,
            credit: cents(&row[credit]).map_err(|error| format!("row {}: {error}", index + 2))?,
            debit_balance: cents(&row[debit_balance])
                .map_err(|error| format!("row {}: {error}", index + 2))?,
            credit_balance: cents(&row[credit_balance])
                .map_err(|error| format!("row {}: {error}", index + 2))?,
        };
        write_row(
            &mut writer,
            "account",
            month,
            &row[account],
            &row[name],
            &row[kind],
            currency,
            &values,
            include_order,
        )?;
        add(&mut totals, &values)?;
    }
    write_row(
        &mut writer,
        "total",
        month,
        "",
        "TOTAL GENERAL",
        "",
        currency,
        &totals,
        include_order,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn add(target: &mut Totals, value: &Totals) -> Result<(), Box<dyn Error>> {
    target.debit = target
        .debit
        .checked_add(value.debit)
        .ok_or("debit total overflow")?;
    target.credit = target
        .credit
        .checked_add(value.credit)
        .ok_or("credit total overflow")?;
    target.debit_balance = target
        .debit_balance
        .checked_add(value.debit_balance)
        .ok_or("debit balance total overflow")?;
    target.credit_balance = target
        .credit_balance
        .checked_add(value.credit_balance)
        .ok_or("credit balance total overflow")?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_row(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    month: &str,
    account: &str,
    name: &str,
    kind: &str,
    currency: &str,
    totals: &Totals,
    include_order: &str,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        account.to_owned(),
        name.to_owned(),
        kind.to_owned(),
        currency.to_owned(),
        money(totals.debit),
        money(totals.credit),
        money(totals.debit_balance),
        money(totals.credit_balance),
        include_order.to_owned(),
    ])?;
    Ok(())
}
