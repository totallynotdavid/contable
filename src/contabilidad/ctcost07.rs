use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, centros_costo},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

struct Account {
    cost_format: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    cost_centers: &Path,
    month: &str,
    currency: &str,
    center_start: &str,
    center_end: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let selected_centers = select_centers(&centers, center_start, center_end)?;
    let account_data = fs::read(accounts)?;
    let account_map = load_accounts(&account_data)?;
    let format_names = load_format_names(formats)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        Some(cost_centers),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let totals = accumulate(journal, month, currency, &selected_centers, &account_map)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "month",
        "currency",
        "cost_center",
        "cost_center_name",
        "rubric",
        "rubric_name",
        "debit",
        "credit",
    ])?;
    for ((center, rubric), totals) in totals {
        let center_name = selected_centers
            .get(&center)
            .ok_or_else(|| format!("cost center {center} is missing from the selected range"))?;
        let rubric_name = format_names
            .get(&rubric)
            .map(String::as_str)
            .unwrap_or_default();
        writer.write_record([
            month,
            currency,
            &center,
            center_name,
            &rubric,
            rubric_name,
            &money(totals.debit),
            &money(totals.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn select_centers(
    centers: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    if start > end {
        return Err("cost center start must not be greater than end".into());
    }
    if !centers.contains_key(start) || !centers.contains_key(end) {
        return Err("cost center range endpoints must exist in the cost-center CSV".into());
    }
    Ok(centers
        .range(start.to_owned()..=end.to_owned())
        .map(|(code, name)| (code.clone(), name.clone()))
        .collect())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let cost_format = column(&headers, "cost_format")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            cost_format: row[cost_format].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != "12" {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if rubric.is_empty() {
            return Err("Table 12 cost-format code is required".into());
        }
        if names
            .insert(rubric.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 12 cost format {rubric}").into());
        }
    }
    Ok(names)
}

fn accumulate(
    journal: &Path,
    month: &str,
    currency: &str,
    centers: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String), Totals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if row[date].get(..7) != Some(month) || row[source_currency] != *currency {
            continue;
        }
        let center_code = &row[center];
        if !centers.contains_key(center_code) {
            continue;
        }
        let account_code = &row[account];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if account.cost_format.is_empty() {
            continue;
        }
        let total = totals
            .entry((center_code.to_owned(), account.cost_format.clone()))
            .or_default();
        let amount = cents(&row[amount])?;
        match &row[side] {
            "D" | "+" => {
                total.debit = total
                    .debit
                    .checked_add(amount)
                    .ok_or("cost debit overflow")?;
            }
            "H" | "-" => {
                total.credit = total
                    .credit
                    .checked_add(amount)
                    .ok_or("cost credit overflow")?;
            }
            _ => return Err("invalid debit/credit side".into()),
        }
    }
    Ok(totals)
}
