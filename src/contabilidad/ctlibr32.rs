use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes, cuentas_bancos},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 17] = [
    "record_type",
    "parity",
    "period",
    "account",
    "account_name",
    "detail_code",
    "detail_description",
    "financial_entity",
    "bank_name",
    "account_number",
    "currency",
    "debit_balance",
    "credit_balance",
    "filter_account_start",
    "filter_account_end",
    "filter_currency",
    "filter_extended_name",
];

#[derive(Default)]
struct Balance {
    debit: i128,
    credit: i128,
}

struct Account {
    name: String,
    balance: Balance,
    details: Vec<cuentas_bancos::BankAccountDetails>,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    bank_accounts: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    extended_name: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(extended_name, "S" | "N") {
        return Err("extended-name must be S or N".into());
    }

    let account_names = load_account_names(accounts)?;
    for code in [account_start, account_end] {
        if !account_names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }
    let mut selected_accounts = account_names
        .iter()
        .filter(|(code, _)| code.as_str() >= account_start && code.as_str() <= account_end)
        .map(|(code, name)| {
            (
                code.clone(),
                Account {
                    name: name.clone(),
                    balance: Balance::default(),
                    details: Vec::new(),
                },
            )
        })
        .collect::<BTreeMap<_, _>>();

    let mut balance_csv = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            account_start: Some(account_start),
            account_end: Some(account_end),
            currency: Some(currency),
        },
        cost_centers,
        annexes,
        document_types,
        &mut balance_csv,
    )?;
    load_balances(&balance_csv, currency, &mut selected_accounts)?;

    for detail in cuentas_bancos::load_report_accounts(bank_accounts)? {
        if detail.currency != currency
            || detail.ledger_account.as_str() < account_start
            || detail.ledger_account.as_str() > account_end
        {
            continue;
        }
        let account = selected_accounts
            .get_mut(&detail.ledger_account)
            .ok_or_else(|| format!("unknown ledger account {}", detail.ledger_account))?;
        account.details.push(detail);
    }

    let detail_balances = load_detail_balances(journal, month, currency, &selected_accounts)?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[13] = account_start.to_owned();
    criteria[14] = account_end.to_owned();
    criteria[15] = currency.to_owned();
    criteria[16] = extended_name.to_owned();
    writer.write_record(criteria)?;

    let mut general = Balance::default();
    for (code, account) in &selected_accounts {
        for detail in &account.details {
            let signed = detail_balances
                .get(&detail.code)
                .copied()
                .unwrap_or_default();
            let (debit, credit) = balance_sides(signed)?;
            writer.write_record([
                "bank_detail".to_owned(),
                "partial".to_owned(),
                month.to_owned(),
                code.clone(),
                account.name.clone(),
                detail.code.clone(),
                detail.description.clone(),
                detail.financial_entity.clone(),
                detail.bank_name.clone(),
                detail.account_number.clone(),
                currency.to_owned(),
                money(debit),
                money(credit),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ])?;
        }
        writer.write_record([
            "account_total".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            code.clone(),
            account.name.clone(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            currency.to_owned(),
            money(account.balance.debit),
            money(account.balance.credit),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ])?;
        general.debit = general
            .debit
            .checked_add(account.balance.debit)
            .ok_or("general debit balance overflow")?;
        general.credit = general
            .credit
            .checked_add(account.balance.credit)
            .ok_or("general credit balance overflow")?;
    }
    write_general(&mut writer, month, currency, &general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load_account_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    crate::contabilidad::plan_de_cuentas::load_active_account_names(&std::fs::read(path)?)
}

fn load_balances(
    data: &[u8],
    currency: &str,
    accounts: &mut BTreeMap<String, Account>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let row_currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit_balance")?;
    let credit = column(&headers, "credit_balance")?;
    for row in reader.records() {
        let row = row?;
        if &row[row_currency] != currency {
            return Err("balance currency filter returned a different currency".into());
        }
        let code = &row[account];
        let account = accounts
            .get_mut(code)
            .ok_or_else(|| format!("balance returned out-of-range account {code}"))?;
        if account.name != row[name] {
            return Err(format!("inconsistent chart details for account {code}").into());
        }
        account.balance.debit = cents(&row[debit])?;
        account.balance.credit = cents(&row[credit])?;
    }
    Ok(())
}

fn load_detail_balances(
    journal: &Path,
    month: &str,
    currency: &str,
    accounts: &BTreeMap<String, Account>,
) -> Result<HashMap<String, i128>, Box<dyn Error>> {
    let detail_accounts = accounts
        .values()
        .flat_map(|account| account.details.iter())
        .map(|detail| {
            (
                detail.code.as_str(),
                (detail.ledger_account.as_str(), detail.currency.as_str()),
            )
        })
        .collect::<HashMap<_, _>>();
    let mut balances = HashMap::<String, i128>::new();
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency_column, amount) = if amounts.has_bimonetary_columns() {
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
    let annex = column(&headers, "annex")?;
    let side = column(&headers, "side")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let voucher_date = &row[date];
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &voucher_date[..7] > month {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, currency) {
                continue;
            }
        } else if let Some(currency_column) = currency_column {
            if &row[currency_column] != currency {
                continue;
            }
        } else {
            return Err(format!(
                "journal row {}: journal detail has no currency amount",
                index + 2
            )
            .into());
        }
        let bank_code = &row[annex];
        let Some((ledger_account, bank_currency)) = detail_accounts.get(bank_code) else {
            continue;
        };
        if &row[account] != *ledger_account || *bank_currency != currency {
            continue;
        }
        let amount = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, currency, index + 2)?
                .ok_or_else(|| format!("row {}: selected currency amount is missing", index + 2))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?
        };
        let signed = match &row[side] {
            "D" | "+" => amount,
            "H" | "-" => amount.checked_neg().ok_or("bank balance overflow")?,
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let balance = balances.entry(bank_code.to_owned()).or_default();
        *balance = balance.checked_add(signed).ok_or("bank balance overflow")?;
    }
    Ok(balances)
}

fn balance_sides(balance: i128) -> Result<(i128, i128), Box<dyn Error>> {
    if balance >= 0 {
        Ok((balance, 0))
    } else {
        Ok((0, balance.checked_neg().ok_or("bank balance overflow")?))
    }
}

fn write_general(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    currency: &str,
    total: &Balance,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "general_total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[10] = currency.to_owned();
    row[11] = money(total.debit);
    row[12] = money(total.credit);
    writer.write_record(row)?;
    Ok(())
}
