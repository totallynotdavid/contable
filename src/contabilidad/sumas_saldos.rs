use super::balance_comprobacion::{self, Filters};
use crate::vouchers::column;
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

type FormatAssignments = [String; 4];

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    currency: &str,
    include_order_accounts: bool,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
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
        Filters {
            currency: Some(currency),
            ..Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        &mut balances,
    )?;

    let account_data = fs::read(accounts)?;
    let format_assignments = load_format_assignments(&account_data)?;
    let mut reader = csv::Reader::from_reader(balances.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let currency_index = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let debit_balance = column(&headers, "debit_balance")?;
    let credit_balance = column(&headers, "credit_balance")?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "type",
        "balance_sheet_format",
        "income_function_format",
        "income_nature_format",
        "cost_format",
        "currency",
        "debit",
        "credit",
        "debit_balance",
        "credit_balance",
    ])?;
    for record in reader.records() {
        let record = record?;
        if !include_order_accounts && &record[kind] == "O" {
            continue;
        }
        let assignments = format_assignments
            .get(&record[account])
            .ok_or_else(|| format!("missing account {} in chart", &record[account]))?;
        writer.write_record([
            &record[account],
            &record[name],
            &record[kind],
            &assignments[0],
            &assignments[1],
            &assignments[2],
            &assignments[3],
            &record[currency_index],
            &record[debit],
            &record[credit],
            &record[debit_balance],
            &record[credit_balance],
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn load_format_assignments(
    data: &[u8],
) -> Result<HashMap<String, FormatAssignments>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "code")?;
    let formats = [
        headers
            .iter()
            .position(|header| header == "balance_sheet_format"),
        headers
            .iter()
            .position(|header| header == "income_function_format"),
        headers
            .iter()
            .position(|header| header == "income_nature_format"),
        headers.iter().position(|header| header == "cost_format"),
    ];
    let mut assignments = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let code = row.get(account).ok_or("account row is missing its code")?;
        if code.is_empty() {
            return Err("account code is required for sumas y saldos".into());
        }
        let values = formats.map(|index| {
            index
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .to_owned()
        });
        if assignments.insert(code.to_owned(), values).is_some() {
            return Err(format!("duplicate account {code}").into());
        }
    }
    Ok(assignments)
}
