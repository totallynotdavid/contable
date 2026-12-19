use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes::JournalAmounts, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 11] = [
    "record_type",
    "parity",
    "digits",
    "currency",
    "month",
    "account",
    "account_name",
    "previous_balance",
    "debit",
    "credit",
    "current_balance",
];

#[derive(Clone, Default)]
struct Movement {
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct PeriodTotals {
    previous: i128,
    debit: i128,
    credit: i128,
    current: i128,
}

struct Account {
    name: String,
    kind: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month_start: &str,
    month_end: &str,
    digits: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let digits = validate_selection(month_start, month_end, digits, currency)?;
    let months = months_between(month_start, month_end)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month_end,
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
    let account_map = load_accounts(&account_data)?;
    let journal_data = fs::read(journal)?;
    let (opening, movements, account_names) = collect_movements(
        &journal_data,
        &account_map,
        month_start,
        month_end,
        digits,
        currency,
    )?;
    write_workpaper(
        opening,
        movements,
        account_names,
        &months,
        month_start,
        month_end,
        digits,
        currency,
        out,
    )
}

fn validate_selection(
    month_start: &str,
    month_end: &str,
    digits: &str,
    currency: &str,
) -> Result<usize, Box<dyn Error>> {
    validate_month(month_start)?;
    validate_month(month_end)?;
    if month_start > month_end {
        return Err("initial month must not be after final month".into());
    }
    let digits = match digits {
        "2" => 2,
        "3" => 3,
        "8" => 8,
        _ => return Err("account digits must be 2, 3, or 8".into()),
    };
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(digits)
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || &bytes[..4] == b"0000"
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err(format!("invalid accounting month {month}; expected YYYY-MM").into());
    }
    Ok(())
}

fn months_between(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut year = start[..4].parse::<u16>()?;
    let mut month = start[5..].parse::<u8>()?;
    let end_year = end[..4].parse::<u16>()?;
    let end_month = end[5..].parse::<u8>()?;
    let mut months = Vec::new();
    loop {
        months.push(format!("{year:04}-{month:02}"));
        if year == end_year && month == end_month {
            break;
        }
        if month == 12 {
            year = year.checked_add(1).ok_or("accounting month overflow")?;
            month = 1;
        } else {
            month += 1;
        }
    }
    Ok(months)
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        let account_settings = settings
            .get(&account_code)
            .ok_or_else(|| format!("account {account_code} has no chart settings"))?;
        if accounts
            .insert(
                account_code.clone(),
                Account {
                    name: account_name,
                    kind: account_settings.kind.code().to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn collect_movements(
    data: &[u8],
    accounts: &HashMap<String, Account>,
    month_start: &str,
    month_end: &str,
    digits: usize,
    currency: &str,
) -> Result<
    (
        BTreeMap<String, i128>,
        BTreeMap<(String, String), Movement>,
        BTreeMap<String, String>,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let (row_currency, amount) = if journal_amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let side = column(&headers, "side")?;
    let is_deleted = headers.iter().position(|name| name == "_deleted");
    let mut opening = BTreeMap::<String, i128>::new();
    let mut movements = BTreeMap::<(String, String), Movement>::new();
    let mut account_names = BTreeMap::<String, String>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let bimonetary = journal_amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !journal_amounts.has_amount_for_currency(&row, currency) {
                continue;
            }
        } else if let Some(row_currency) = row_currency {
            if row[row_currency].trim() != currency {
                continue;
            }
        } else {
            return Err(format!("row {}: journal detail has no currency amount", index + 2).into());
        }
        let voucher_date = row[date].trim();
        if voucher_date.len() < 7 || !voucher_date.is_char_boundary(7) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        let month = &voucher_date[..7];
        if month > month_end {
            continue;
        }
        let account_code = row[account].trim();
        let account_data = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {}: unknown account {account_code}", index + 2))?;
        let (group, group_name) = if digits == 8 {
            (account_code.to_owned(), account_data.name.clone())
        } else {
            let prefix: String = account_code.chars().take(digits).collect();
            if prefix.chars().count() != digits {
                return Err(format!(
                    "row {}: account {account_code} is shorter than the {digits}-digit level",
                    index + 2
                )
                .into());
            }
            let title = accounts
                .get(&prefix)
                .ok_or_else(|| format!("missing {digits}-digit title account {prefix}"))?;
            if title.kind != "X" {
                return Err(
                    format!("{digits}-digit account {prefix} must be a title account").into(),
                );
            }
            if title.name.is_empty() {
                return Err(format!("{digits}-digit account {prefix} has an empty name").into());
            }
            (prefix, title.name.clone())
        };
        if group_name.is_empty() {
            return Err(format!("account {group} has an empty name").into());
        }
        if account_names
            .insert(group.clone(), group_name.clone())
            .is_some_and(|name| name != group_name)
        {
            return Err(format!("inconsistent chart details for account {group}").into());
        }
        let value = if bimonetary {
            journal_amounts
                .amount_for_currency_if_present(&row, currency, index + 2)?
                .ok_or_else(|| format!("row {}: selected currency amount is missing", index + 2))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?
        };
        if value < 0 {
            return Err(format!("row {}: amount must not be negative", index + 2).into());
        }
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        if month < month_start {
            let balance = opening.entry(group).or_default();
            *balance = balance
                .checked_add(debit)
                .and_then(|balance| balance.checked_sub(credit))
                .ok_or("opening balance overflow")?;
        } else {
            let total = movements.entry((group, month.to_owned())).or_default();
            total.debit = total
                .debit
                .checked_add(debit)
                .ok_or("debit total overflow")?;
            total.credit = total
                .credit
                .checked_add(credit)
                .ok_or("credit total overflow")?;
        }
    }
    Ok((opening, movements, account_names))
}

fn write_workpaper(
    opening: BTreeMap<String, i128>,
    movements: BTreeMap<(String, String), Movement>,
    account_names: BTreeMap<String, String>,
    months: &[String],
    month_start: &str,
    month_end: &str,
    digits: usize,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let balances = opening;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        &digits.to_string(),
        currency,
        &format!("{month_start}/{month_end}"),
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    let mut period_totals = BTreeMap::<String, PeriodTotals>::new();
    for (account, name) in &account_names {
        let mut previous = *balances.get(account).unwrap_or(&0);
        for month in months {
            let movement = movements
                .get(&(account.clone(), month.clone()))
                .cloned()
                .unwrap_or_default();
            let current = previous
                .checked_add(movement.debit)
                .and_then(|balance| balance.checked_sub(movement.credit))
                .ok_or("current balance overflow")?;
            if previous != 0 || movement.debit != 0 || movement.credit != 0 || current != 0 {
                writer.write_record([
                    "movement",
                    "partial",
                    &digits.to_string(),
                    currency,
                    month,
                    account,
                    name,
                    &money(previous),
                    &money(movement.debit),
                    &money(movement.credit),
                    &money(current),
                ])?;
                let totals = period_totals.entry(month.clone()).or_default();
                totals.previous = totals
                    .previous
                    .checked_add(previous)
                    .ok_or("period opening balance overflow")?;
                totals.debit = totals
                    .debit
                    .checked_add(movement.debit)
                    .ok_or("period debit total overflow")?;
                totals.credit = totals
                    .credit
                    .checked_add(movement.credit)
                    .ok_or("period credit total overflow")?;
                totals.current = totals
                    .current
                    .checked_add(current)
                    .ok_or("period current balance overflow")?;
            }
            previous = current;
        }
    }
    for (month, totals) in period_totals {
        writer.write_record([
            "period_total",
            "partial",
            &digits.to_string(),
            currency,
            &month,
            "",
            "",
            &money(totals.previous),
            &money(totals.debit),
            &money(totals.credit),
            &money(totals.current),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
