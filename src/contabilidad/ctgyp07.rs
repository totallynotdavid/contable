use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone)]
struct Account {
    name: String,
    kind: String,
    format_code: String,
}

#[derive(Default, Clone, Copy)]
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
    formats: &Path,
    initial_month: &str,
    final_month: &str,
    currency: &str,
    statement: &str,
    form: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let months = month_range(initial_month, final_month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(form, "80" | "132") {
        return Err("form must be 80 or 132".into());
    }
    let (format_table, format_column, statement_type) = match statement {
        "funcion" => ("11", "income_function_format", AccountType::Function),
        "naturaleza" => ("13", "income_nature_format", AccountType::Nature),
        _ => return Err("statement must be funcion or naturaleza".into()),
    };

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        final_month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let account_map = load_accounts(&account_data, format_column)?;
    let format_names = load_format_names(formats, format_table)?;
    let totals = accumulate(
        journal,
        &months,
        currency,
        statement_type,
        &account_map,
        &format_names,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    let mut header = vec![
        "scope".to_owned(),
        "format_table".to_owned(),
        "format_code".to_owned(),
        "format_name".to_owned(),
        "account".to_owned(),
        "account_name".to_owned(),
        "type".to_owned(),
        "currency".to_owned(),
    ];
    for month in &months {
        header.push(format!("{month}_debit"));
        header.push(format!("{month}_credit"));
    }
    writer.write_record(header)?;

    for ((format_code, account_code), monthly) in totals {
        let account = account_map
            .get(&account_code)
            .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
        let format_name = format_names
            .get(&format_code)
            .ok_or_else(|| format!("Table {format_table} format {format_code} is missing"))?;
        let mut row = vec![
            "partial".to_owned(),
            format_table.to_owned(),
            format_code,
            format_name.clone(),
            account_code,
            account.name.clone(),
            account.kind.clone(),
            currency.to_owned(),
        ];
        for month_totals in monthly {
            row.push(money(month_totals.debit));
            row.push(money(month_totals.credit));
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[derive(Clone, Copy)]
enum AccountType {
    Function,
    Nature,
}

fn month_range(initial: &str, final_month: &str) -> Result<Vec<String>, Box<dyn Error>> {
    validate_month(initial)?;
    validate_month(final_month)?;
    if &initial[..4] != &final_month[..4] {
        return Err("initial and final months must be in the same year".into());
    }
    if initial > final_month {
        return Err("initial month must be on or before final month".into());
    }
    let year = &initial[..4];
    let first = initial[5..].parse::<u8>()?;
    let last = final_month[5..].parse::<u8>()?;
    Ok((first..=last)
        .map(|month| format!("{year}-{month:02}"))
        .collect())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>().unwrap_or_default())
    {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn load_accounts(
    data: &[u8],
    format_column: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let format = column(&headers, format_column)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let account = Account {
            name: row[name].trim().to_owned(),
            kind: row[kind].trim().to_owned(),
            format_code: row[format].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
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
            return Err(format!("duplicate Table {format_table} format {format_code}").into());
        }
    }
    Ok(formats)
}

fn accumulate(
    journal: &Path,
    months: &[String],
    currency: &str,
    statement: AccountType,
    accounts: &HashMap<String, Account>,
    format_names: &HashMap<String, String>,
) -> Result<BTreeMap<(String, String), Vec<Totals>>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let source_currency = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let selected_months = months
        .iter()
        .enumerate()
        .map(|(index, month)| (month.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut totals = BTreeMap::<(String, String), Vec<Totals>>::new();

    for row in reader.records() {
        let row = row?;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        let date_value = &row[date];
        let period = date_value
            .get(..7)
            .ok_or("journal date must use YYYY-MM-DD")?;
        if !comprobantes::valid_date(date_value) {
            return Err("journal date must use YYYY-MM-DD".into());
        }
        let Some(&month_index) = selected_months.get(period) else {
            continue;
        };
        if &row[source_currency] != currency {
            continue;
        }
        if period.ends_with("-01") && &row[subjournal] == "00" {
            continue;
        }
        let account_code = row[account_column].trim();
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if !matches_statement(account_code, account, statement)
            || account.format_code.is_empty()
            || !format_names.contains_key(&account.format_code)
        {
            continue;
        }
        let amount = cents(&row[amount])?;
        let entry = totals
            .entry((account.format_code.clone(), account_code.to_owned()))
            .or_insert_with(|| vec![Totals::default(); months.len()]);
        let month = &mut entry[month_index];
        match &row[side] {
            "D" | "+" => {
                month.debit = month
                    .debit
                    .checked_add(amount)
                    .ok_or("monthly debit overflow")?;
            }
            "H" | "-" => {
                month.credit = month
                    .credit
                    .checked_add(amount)
                    .ok_or("monthly credit overflow")?;
            }
            _ => return Err("invalid debit/credit side".into()),
        }
    }

    Ok(totals)
}

fn matches_statement(code: &str, account: &Account, statement: AccountType) -> bool {
    match statement {
        AccountType::Function => account.kind == "G",
        AccountType::Nature => code
            .as_bytes()
            .first()
            .is_some_and(|digit| (b'6'..=b'9').contains(digit)),
    }
}
