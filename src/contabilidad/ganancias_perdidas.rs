use crate::{
    contabilidad::{balance_comprobacion, comprobantes::JournalAmounts},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    path::Path,
};

pub(crate) struct Account {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) annex_type: String,
    pub(crate) format_code: String,
    pub(crate) inflation_adjustment: String,
    pub(crate) requires_cost_center: bool,
}

pub(crate) struct Workpaper {
    pub(crate) accounts: HashMap<String, Account>,
    pub(crate) format_names: HashMap<String, String>,
    pub(crate) totals: BTreeMap<String, Totals>,
}

pub(crate) struct CenterWorkpaper {
    pub(crate) accounts: HashMap<String, Account>,
    pub(crate) format_names: HashMap<String, String>,
    pub(crate) totals: BTreeMap<(String, String), Totals>,
}

pub(crate) struct Totals {
    pub(crate) month_debit: i128,
    pub(crate) month_credit: i128,
    pub(crate) accumulated_debit: i128,
    pub(crate) accumulated_credit: i128,
}

impl Default for Totals {
    fn default() -> Self {
        Self {
            month_debit: 0,
            month_credit: 0,
            accumulated_debit: 0,
            accumulated_credit: 0,
        }
    }
}

pub(crate) fn load_workpaper(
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
) -> Result<Workpaper, Box<dyn Error>> {
    validate_selection(month, currency, format_table)?;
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
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let accounts = load_accounts(&account_data, format_table)?;
    let totals = accumulate(journal, month, currency, format_table, &accounts)?;
    Ok(Workpaper {
        accounts,
        format_names: load_format_names(formats, format_table)?,
        totals,
    })
}

pub(crate) fn load_center_workpaper(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    cost_centers_path: &Path,
    selected_centers: &BTreeMap<String, String>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<CenterWorkpaper, Box<dyn Error>> {
    validate_selection(month, currency, format_table)?;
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
        Some(cost_centers_path),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let accounts = load_accounts(&account_data, format_table)?;
    let totals = accumulate_by_center(
        journal,
        month,
        currency,
        format_table,
        selected_centers,
        &accounts,
    )?;
    Ok(CenterWorkpaper {
        accounts,
        format_names: load_format_names(formats, format_table)?,
        totals,
    })
}

fn validate_selection(
    month: &str,
    currency: &str,
    format_table: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "11" | "13" | "21" | "23" | "71" | "72") {
        return Err("account format table must be 11, 13, 21, 23, 71, or 72".into());
    }
    validate_month(month)
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must be YYYY-MM".into());
    }
    let month_number = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&month_number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn accumulate(
    journal: &Path,
    selected_month: &str,
    currency: &str,
    format_table: &str,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let selected_year = &selected_month[..4];
    let mut totals = BTreeMap::<String, Totals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        let date = &row[date];
        let period = date.get(..7).ok_or("journal date must use YYYY-MM-DD")?;
        if period.len() != 7 || &period[..4] != selected_year || period > selected_month {
            continue;
        }
        if !amounts.has_amount_for_currency(&row, currency) {
            continue;
        }
        if date.len() < 10 || date.as_bytes().get(7) != Some(&b'-') {
            return Err("journal date must use YYYY-MM-DD".into());
        }
        let code = &row[account_column];
        let account = accounts
            .get(code)
            .ok_or_else(|| format!("unknown account {code}"))?;
        if !belongs_to_format(code, account, format_table) || account.format_code.is_empty() {
            continue;
        }
        if period.ends_with("-01") && &row[subjournal] == "00" {
            continue;
        }

        let amount = amounts
            .amount_for_currency_if_present(&row, currency, row_number)?
            .ok_or_else(|| format!("journal row {row_number} has no selected currency amount"))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err("invalid debit/credit side".into()),
        };
        let entry = totals.entry(code.to_owned()).or_default();
        entry.accumulated_debit = entry
            .accumulated_debit
            .checked_add(debit)
            .ok_or("accumulated debit overflow")?;
        entry.accumulated_credit = entry
            .accumulated_credit
            .checked_add(credit)
            .ok_or("accumulated credit overflow")?;
        if period == selected_month {
            entry.month_debit = entry
                .month_debit
                .checked_add(debit)
                .ok_or("monthly debit overflow")?;
            entry.month_credit = entry
                .month_credit
                .checked_add(credit)
                .ok_or("monthly credit overflow")?;
        }
    }
    Ok(totals)
}

fn accumulate_by_center(
    journal: &Path,
    selected_month: &str,
    currency: &str,
    format_table: &str,
    selected_centers: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account_column = column(&headers, "account")?;
    let center_column = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let year = &selected_month[..4];
    let mut totals = BTreeMap::<(String, String), Totals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        let date_value = &row[date];
        let period = date_value
            .get(..7)
            .ok_or("journal date must use YYYY-MM-DD")?;
        if period.len() != 7 || &period[..4] != year || period > selected_month {
            continue;
        }
        if !amounts.has_amount_for_currency(&row, currency) {
            continue;
        }
        if date_value.len() < 10 || date_value.as_bytes().get(7) != Some(&b'-') {
            return Err("journal date must use YYYY-MM-DD".into());
        }
        if period.ends_with("-01") && &row[subjournal] == "00" {
            continue;
        }

        let center_code = &row[center_column];
        if !selected_centers.contains_key(center_code) {
            continue;
        }
        let account_code = &row[account_column];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if !belongs_to_format(account_code, account, format_table)
            || account.format_code.is_empty()
            || !account.requires_cost_center
        {
            continue;
        }

        let amount = amounts
            .amount_for_currency_if_present(&row, currency, row_number)?
            .ok_or_else(|| format!("journal row {row_number} has no selected currency amount"))?;
        let total = totals
            .entry((center_code.to_owned(), account_code.to_owned()))
            .or_default();
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err("invalid debit/credit side".into()),
        };
        total.accumulated_debit = total
            .accumulated_debit
            .checked_add(debit)
            .ok_or("accumulated debit overflow")?;
        total.accumulated_credit = total
            .accumulated_credit
            .checked_add(credit)
            .ok_or("accumulated credit overflow")?;
        if period == selected_month {
            total.month_debit = total
                .month_debit
                .checked_add(debit)
                .ok_or("monthly debit overflow")?;
            total.month_credit = total
                .month_credit
                .checked_add(credit)
                .ok_or("monthly credit overflow")?;
        }
    }
    Ok(totals)
}

pub(crate) fn belongs_to_format(code: &str, account: &Account, format_table: &str) -> bool {
    match format_table {
        "11" | "21" => account.kind == "G",
        "13" | "23" => code
            .as_bytes()
            .first()
            .is_some_and(|digit| (b'6'..=b'9').contains(digit)),
        "71" | "72" => true,
        _ => false,
    }
}

pub(crate) fn load_accounts(
    data: &[u8],
    format_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let annex_type = headers.iter().position(|header| header == "annex_type");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let inflation_adjustment = headers
        .iter()
        .position(|header| header == "inflation_adjustment");
    let requires_cost_center = headers
        .iter()
        .position(|header| header == "requires_cost_center");
    let format_column = column(
        &headers,
        match format_table {
            "11" => "income_function_format",
            "13" => "income_nature_format",
            "21" => "alternate_income_function_format",
            "23" => "alternate_income_nature_format",
            "71" => "alternate_income_expenses_format",
            "72" => "alternate_costs_format",
            _ => unreachable!(),
        },
    )?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            kind: row[kind].trim().to_owned(),
            annex_type: annex_type
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .trim()
                .to_owned(),
            format_code: row[format_column].trim().to_owned(),
            inflation_adjustment: inflation_adjustment
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .to_owned(),
            requires_cost_center: super::plan_de_cuentas::cost_center_enabled(
                requires_cost_center
                    .and_then(|index| row.get(index))
                    .unwrap_or_default(),
                &account_code,
            )?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

pub(crate) fn load_format_names(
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
                format!("duplicate Table {format_table} account format {format_code}").into(),
            );
        }
    }
    Ok(formats)
}
