use super::balance_comprobacion::{self, Filters};
use crate::vouchers::column;
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

struct AccountFormat {
    kind: String,
    code: String,
}

struct AnalyticBalance {
    format_name: String,
    account_name: String,
    kind: String,
    debit_balance: String,
    credit_balance: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "10" | "20") {
        return Err("balance format table must be 10 or 20".into());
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
    let account_formats = load_account_formats(&account_data, format_table)?;
    let format_names = load_format_names(formats, format_table)?;
    let mut reader = csv::Reader::from_reader(balances.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let row_currency = column(&headers, "currency")?;
    let debit_balance = column(&headers, "debit_balance")?;
    let credit_balance = column(&headers, "credit_balance")?;
    let mut rows = BTreeMap::<(String, String), AnalyticBalance>::new();

    for row in reader.records() {
        let row = row?;
        if row[row_currency] != *currency {
            return Err("balance currency filter returned an unexpected currency".into());
        }
        if !matches!(&row[kind], "A" | "P") {
            continue;
        }
        let code = &row[account];
        let settings = account_formats
            .get(code)
            .ok_or_else(|| format!("account {code} is missing from the chart"))?;
        let Some(name) = format_names.get(&settings.code) else {
            continue;
        };
        let key = (settings.code.clone(), code.to_owned());
        if rows
            .insert(
                key,
                AnalyticBalance {
                    format_name: name.clone(),
                    account_name: row[account_name].to_owned(),
                    kind: settings.kind.clone(),
                    debit_balance: row[debit_balance].to_owned(),
                    credit_balance: row[credit_balance].to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account balance {code}").into());
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
        "debit_balance",
        "credit_balance",
    ])?;
    for ((format_code, account), row) in rows {
        writer.write_record([
            format_table,
            &format_code,
            &row.format_name,
            &account,
            &row.account_name,
            &row.kind,
            currency,
            &row.debit_balance,
            &row.credit_balance,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn load_account_formats(
    data: &[u8],
    format_table: &str,
) -> Result<HashMap<String, AccountFormat>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let kind = column(&headers, "type")?;
    let format = column(
        &headers,
        if format_table == "10" {
            "balance_sheet_format"
        } else {
            "alternate_balance_sheet_format"
        },
    )?;
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account = row[code].to_owned();
        let account_format = AccountFormat {
            kind: row[kind].trim().to_owned(),
            code: row[format].trim().to_owned(),
        };
        if accounts.insert(account.clone(), account_format).is_some() {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(
    path: &Path,
    format_table: &str,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut formats = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != format_table {
            continue;
        }
        let format_code = row[code].trim().to_owned();
        if format_code.is_empty() {
            return Err(format!("Table {format_table} format code is required").into());
        }
        if formats
            .insert(format_code.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(
                format!("duplicate Table {format_table} balance format {format_code}").into(),
            );
        }
    }
    Ok(formats)
}
