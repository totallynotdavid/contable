use super::balance_comprobacion::{self, Filters};
use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

type FormatAssignments = [String; 4];

struct AccountInfo {
    name: String,
    kind: String,
    formats: FormatAssignments,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    currency: &str,
    include_order_accounts: bool,
    level: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(level, "registral" | "2" | "3" | "4") {
        return Err("level must be registral, 2, 3, or 4".into());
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
    let account_info = load_accounts(&account_data)?;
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

    if level == "registral" {
        for row in reader.records() {
            let row = row?;
            if !include_order_accounts && &row[kind] == "O" {
                continue;
            }
            let info = account_info
                .get(&row[account])
                .ok_or_else(|| format!("missing account {} in chart", &row[account]))?;
            write_row(
                &mut writer,
                &row[account],
                &row[name],
                &row[kind],
                &info.formats,
                &row[row_currency],
                &row[debit],
                &row[credit],
                &row[debit_balance],
                &row[credit_balance],
            )?;
        }
    } else {
        let digits = level.parse::<usize>()?;
        let mut groups = BTreeMap::<String, Totals>::new();
        for row in reader.records() {
            let row = row?;
            if !include_order_accounts && &row[kind] == "O" {
                continue;
            }
            let code = &row[account];
            let prefix = code.get(..digits).ok_or_else(|| {
                format!("account {code} is shorter than the {digits}-digit summary level")
            })?;
            let totals = groups.entry(prefix.to_owned()).or_default();
            totals.debit = totals
                .debit
                .checked_add(cents(&row[debit])?)
                .ok_or("balance total overflow")?;
            totals.credit = totals
                .credit
                .checked_add(cents(&row[credit])?)
                .ok_or("balance total overflow")?;
        }
        for (prefix, totals) in groups {
            let title = account_info
                .get(&prefix)
                .ok_or_else(|| format!("missing {digits}-digit title account {prefix}"))?;
            if title.kind != "X" {
                return Err(
                    format!("{digits}-digit account {prefix} must be a title account").into(),
                );
            }
            let (debit_balance, credit_balance) = balance_sides(totals.debit, totals.credit)?;
            write_row(
                &mut writer,
                &prefix,
                &title.name,
                &title.kind,
                &title.formats,
                currency,
                &money(totals.debit),
                &money(totals.credit),
                &money(debit_balance),
                &money(credit_balance),
            )?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, AccountInfo>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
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
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account = row.get(code).ok_or("account row is missing its code")?;
        if account.is_empty() {
            return Err("account code is required for sumas y saldos".into());
        }
        let formats = formats.map(|index| {
            index
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .to_owned()
        });
        let info = AccountInfo {
            name: row[name].to_owned(),
            kind: row[kind].to_owned(),
            formats,
        };
        if accounts.insert(account.to_owned(), info).is_some() {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn balance_sides(debit: i128, credit: i128) -> Result<(i128, i128), Box<dyn Error>> {
    let net = debit
        .checked_sub(credit)
        .ok_or("balance difference overflow")?;
    let debit_balance = net.max(0);
    let credit_balance = if net < 0 {
        net.checked_neg().ok_or("balance difference overflow")?
    } else {
        0
    };
    Ok((debit_balance, credit_balance))
}

fn write_row(
    writer: &mut csv::Writer<impl Write>,
    account: &str,
    name: &str,
    kind: &str,
    formats: &FormatAssignments,
    currency: &str,
    debit: &str,
    credit: &str,
    debit_balance: &str,
    credit_balance: &str,
) -> Result<(), csv::Error> {
    writer.write_record([
        account,
        name,
        kind,
        &formats[0],
        &formats[1],
        &formats[2],
        &formats[3],
        currency,
        debit,
        credit,
        debit_balance,
        credit_balance,
    ])
}
