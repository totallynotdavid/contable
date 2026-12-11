use crate::{
    contabilidad::{
        comprobantes,
        cuentas_bancos::{self, BankAccountDetails},
    },
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 16] = [
    "record_type",
    "bank",
    "bank_description",
    "ledger_account",
    "account_name",
    "currency",
    "balance_date",
    "previous_balance_us",
    "income_us",
    "expense_us",
    "current_balance_us",
    "previous_balance_mn",
    "income_mn",
    "expense_mn",
    "current_balance_mn",
    "filter_currency",
];

struct Bank {
    code: String,
    description: String,
    ledger_account: String,
    account_name: String,
    currency: String,
}

#[derive(Default)]
struct CurrencyBalances {
    previous: i128,
    income: i128,
    expense: i128,
}

#[derive(Default)]
struct Balances {
    mn: CurrencyBalances,
    us: CurrencyBalances,
}

pub fn emit(
    journal: &Path,
    accounts: &Path,
    bank_accounts: &Path,
    balance_date: &str,
    currency_filter: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(balance_date) {
        return Err("balance date must be a valid YYYY-MM-DD date".into());
    }
    if !matches!(currency_filter, "MN" | "US" | "XX") {
        return Err("currency must be MN, US, or XX".into());
    }

    let account_names = load_account_names(&fs::read(accounts)?)?;
    let mut banks = BTreeMap::new();
    for detail in cuentas_bancos::load_report_accounts(bank_accounts)? {
        if !matches!(detail.currency.as_str(), "MN" | "US") {
            return Err(format!(
                "bank account {} has unsupported currency {}",
                detail.code, detail.currency
            )
            .into());
        }
        if currency_filter != "XX" && detail.currency != currency_filter {
            continue;
        }
        if detail.ledger_account.is_empty() {
            return Err(format!("bank account {} has no ledger account", detail.code).into());
        }
        let account_name = account_names
            .get(&detail.ledger_account)
            .ok_or_else(|| format!("unknown ledger account {}", detail.ledger_account))?
            .clone();
        let bank = Bank::from_detail(detail, account_name);
        banks.insert(bank.code.clone(), bank);
    }

    let mut balances: BTreeMap<String, Balances> = banks
        .keys()
        .map(|code| (code.clone(), Balances::default()))
        .collect();
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let mn_amount = headers.iter().position(|header| header == "mn_amount");
    let us_amount = headers.iter().position(|header| header == "us_amount");
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&record, deleted_column, row_number)? {
            continue;
        }
        let movement_date = &record[date];
        if !comprobantes::valid_date(movement_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let Some(bank) = banks.get(&record[annex]) else {
            continue;
        };
        if record[account] != bank.ledger_account {
            continue;
        }
        if !matches!(record[currency].as_ref(), "MN" | "US") {
            return Err(format!("row {row_number}: currency must be MN or US").into());
        }
        if movement_date > balance_date {
            continue;
        }
        let side = match &record[side] {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let (amount_mn, amount_us) = match (mn_amount, us_amount) {
            (Some(mn_column), Some(us_column))
                if !record[mn_column].is_empty() || !record[us_column].is_empty() =>
            {
                (
                    parse_optional_amount(&record[mn_column], row_number, "mn_amount")?,
                    parse_optional_amount(&record[us_column], row_number, "us_amount")?,
                )
            }
            _ => {
                let source_amount =
                    cents(&record[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
                match record[currency].as_ref() {
                    "MN" => (source_amount, 0),
                    "US" => (0, source_amount),
                    _ => {
                        return Err(format!(
                            "row {row_number}: currency must be MN or US when dual-currency amounts are empty"
                        )
                        .into());
                    }
                }
            }
        };
        let balance = balances
            .get_mut(&bank.code)
            .expect("every selected bank has a balance row");
        accumulate(
            &mut balance.mn,
            amount_mn,
            side,
            movement_date < balance_date,
        )?;
        accumulate(
            &mut balance.us,
            amount_us,
            side,
            movement_date < balance_date,
        )?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[6] = balance_date.to_owned();
    criteria[15] = currency_filter.to_owned();
    writer.write_record(criteria)?;
    for (code, bank) in &banks {
        write_balance(&mut writer, bank, &balances[code], balance_date)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

impl Bank {
    fn from_detail(detail: BankAccountDetails, account_name: String) -> Self {
        Self {
            code: detail.code,
            description: detail.description,
            ledger_account: detail.ledger_account,
            account_name,
            currency: detail.currency,
        }
    }
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn parse_optional_amount(value: &str, row: usize, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| {
            format!(
                "row {row_number}: invalid {field}: {error}",
                row_number = row
            )
            .into()
        })
    }
}

fn accumulate(
    balance: &mut CurrencyBalances,
    amount: i128,
    side: &str,
    prior_day: bool,
) -> Result<(), Box<dyn Error>> {
    if prior_day {
        let signed = if side == "D" {
            amount
        } else {
            amount.checked_neg().ok_or("previous balance overflow")?
        };
        balance.previous = balance
            .previous
            .checked_add(signed)
            .ok_or("previous balance overflow")?;
    } else if side == "D" {
        balance.income = balance
            .income
            .checked_add(amount)
            .ok_or("income total overflow")?;
    } else {
        balance.expense = balance
            .expense
            .checked_add(amount)
            .ok_or("expense total overflow")?;
    }
    Ok(())
}

fn write_balance(
    writer: &mut csv::Writer<Vec<u8>>,
    bank: &Bank,
    balances: &Balances,
    balance_date: &str,
) -> Result<(), Box<dyn Error>> {
    let current_us = current_balance(&balances.us)?;
    let current_mn = current_balance(&balances.mn)?;
    writer.write_record([
        "balance",
        &bank.code,
        &bank.description,
        &bank.ledger_account,
        &bank.account_name,
        &bank.currency,
        balance_date,
        &money(balances.us.previous),
        &money(balances.us.income),
        &money(balances.us.expense),
        &money(current_us),
        &money(balances.mn.previous),
        &money(balances.mn.income),
        &money(balances.mn.expense),
        &money(current_mn),
        "",
    ])?;
    Ok(())
}

fn current_balance(balance: &CurrencyBalances) -> Result<i128, Box<dyn Error>> {
    balance
        .previous
        .checked_add(balance.income)
        .and_then(|value| value.checked_sub(balance.expense))
        .ok_or_else(|| "current balance overflow".into())
}
