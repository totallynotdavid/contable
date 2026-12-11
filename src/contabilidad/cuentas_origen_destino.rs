use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 11] = [
    "record_type",
    "currency",
    "source_account",
    "source_name",
    "destination_side",
    "destination_account",
    "destination_name",
    "scope",
    "filter_currency",
    "filter_account_start",
    "filter_account_end",
];

pub struct Selection<'a> {
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
}

struct Account {
    name: String,
    debit_destination: String,
    credit_destination: String,
}

pub fn emitir(
    accounts_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.account_start > selection.account_end {
        return Err("account range start must not be greater than end".into());
    }
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    if !accounts.contains_key(selection.account_start)
        || !accounts.contains_key(selection.account_end)
    {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }
    write_workpaper(&accounts, &selection, out)
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let debit_destination = headers
        .iter()
        .position(|header| header == "debit_destination");
    let credit_destination = headers
        .iter()
        .position(|header| header == "credit_destination");
    let mut accounts = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account = Account {
            name: row[name].trim().to_owned(),
            debit_destination: debit_destination
                .map(|column| row[column].trim().to_owned())
                .unwrap_or_default(),
            credit_destination: credit_destination
                .map(|column| row[column].trim().to_owned())
                .unwrap_or_default(),
        };
        if account_code.is_empty() || account.name.is_empty() {
            return Err(format!("row {}: account code and name are required", index + 2).into());
        }
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    for (source, account) in &accounts {
        for destination in [&account.debit_destination, &account.credit_destination] {
            if !destination.is_empty() && !accounts.contains_key(destination) {
                return Err(
                    format!("account {source} has unknown destination {destination}").into(),
                );
            }
        }
    }
    Ok(accounts)
}

fn write_workpaper(
    accounts: &BTreeMap<String, Account>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.currency,
        "",
        "",
        "",
        "",
        "",
        "partial",
        selection.currency,
        selection.account_start,
        selection.account_end,
    ])?;

    for (source_code, account) in
        accounts.range(selection.account_start.to_owned()..=selection.account_end.to_owned())
    {
        if !source_code.starts_with('6') {
            continue;
        }
        let has_destination =
            !account.debit_destination.is_empty() || !account.credit_destination.is_empty();
        if !has_destination {
            write_record(
                &mut writer,
                "unmapped",
                source_code,
                &account.name,
                "",
                "",
                "",
                selection,
            )?;
            continue;
        }
        for (side, destination) in [
            ("debit", &account.debit_destination),
            ("credit", &account.credit_destination),
        ] {
            if destination.is_empty() {
                continue;
            }
            write_record(
                &mut writer,
                "mapping",
                source_code,
                &account.name,
                side,
                destination,
                &accounts[destination].name,
                selection,
            )?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn write_record<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    source: &str,
    source_name: &str,
    side: &str,
    destination: &str,
    destination_name: &str,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type,
        selection.currency,
        source,
        source_name,
        side,
        destination,
        destination_name,
        "partial",
        selection.currency,
        selection.account_start,
        selection.account_end,
    ])?;
    Ok(())
}
