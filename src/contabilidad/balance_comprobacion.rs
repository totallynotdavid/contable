use crate::{
    contabilidad::{comprobantes, consolidacion, periodos, plan_de_cuentas},
    vouchers::{cents, column, money},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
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

#[derive(Clone, Copy, Default)]
pub struct Filters<'a> {
    pub account_start: Option<&'a str>,
    pub account_end: Option<&'a str>,
    pub currency: Option<&'a str>,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    filters: Filters<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    periodos::validar_consolidado(periods, month)?;
    let filters = normalize_filters(filters)?;
    let journal_data = fs::read(journal)?;
    let states_data = fs::read(states)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = account_names(&account_data)?;
    verificar_meses(
        periods,
        states,
        &states_data,
        journal,
        &journal_data,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
    )?;
    let totals = acumular(&journal_data, month)?;
    escribir(totals, &account_names, &account_settings, filters, out)
}

fn verificar_meses(
    periods: &Path,
    states: &Path,
    states_data: &[u8],
    journal: &Path,
    journal_data: &[u8],
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    comprobantes::translate_journal(journal_data)?;
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let mut months = BTreeSet::new();
    for row in reader.records() {
        let row = row?;
        let row_month = &row[date][..7];
        if row_month <= month {
            months.insert(row_month.to_owned());
        }
    }
    let mut state_reader = csv::Reader::from_reader(states_data);
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    for row in state_reader.records() {
        let row = row?;
        let voucher_date = &row[state_date];
        if !comprobantes::valid_date(voucher_date) {
            return Err("invalid voucher status date".into());
        }
        let row_month = &voucher_date[..7];
        if row_month <= month {
            months.insert(row_month.to_owned());
        }
    }
    for row_month in months {
        periodos::validar_consolidado(periods, &row_month)?;
        consolidacion::verificar_con_referencias(
            states,
            journal,
            accounts,
            rates,
            &row_month,
            cost_centers,
            annexes,
            document_types,
            std::io::sink(),
        )?;
    }
    Ok(())
}

fn acumular(
    journal_data: &[u8],
    month: &str,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let mut totals: BTreeMap<(String, String), Totals> = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if &row[date][..7] > month {
            continue;
        }
        let account_code = row[account].to_owned();
        let currency_code = row[currency].to_owned();
        if currency_code.is_empty() {
            return Err("currency is required".into());
        }
        let amount = cents(&row[amount])?;
        let totals = totals.entry((account_code, currency_code)).or_default();
        let total = match &row[side] {
            "D" | "+" => &mut totals.debit,
            "H" | "-" => &mut totals.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *total = total.checked_add(amount).ok_or("balance total overflow")?;
    }
    Ok(totals)
}

fn escribir(
    totals: BTreeMap<(String, String), Totals>,
    account_names: &HashMap<String, String>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    filters: Filters<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "type",
        "currency",
        "debit",
        "credit",
        "debit_balance",
        "credit_balance",
    ])?;
    for ((account, currency), total) in totals {
        if filters
            .account_start
            .is_some_and(|start| account.as_str() < start)
            || filters
                .account_end
                .is_some_and(|end| account.as_str() > end)
            || filters
                .currency
                .is_some_and(|selected| currency != selected)
        {
            continue;
        }
        let net = total
            .debit
            .checked_sub(total.credit)
            .ok_or("balance difference overflow")?;
        let debit_balance = net.max(0);
        let credit_balance = if net < 0 {
            net.checked_neg().ok_or("balance difference overflow")?
        } else {
            0
        };
        let name = account_names
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        let kind = &account_settings
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?
            .kind;
        writer.write_record([
            &account,
            name,
            kind,
            &currency,
            &money(total.debit),
            &money(total.credit),
            &money(debit_balance),
            &money(credit_balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn normalize_filters<'a>(filters: Filters<'a>) -> Result<Filters<'a>, Box<dyn Error>> {
    let account_start = normalize_account_bound(filters.account_start)?;
    let account_end = normalize_account_bound(filters.account_end)?;
    if let (Some(start), Some(end)) = (account_start, account_end)
        && start > end
    {
        return Err("account range start must not be after end".into());
    }
    let currency = match filters.currency {
        None | Some("-") => None,
        Some(value) if !value.is_empty() => Some(value),
        Some(_) => return Err("currency filter cannot be empty".into()),
    };
    Ok(Filters {
        account_start,
        account_end,
        currency,
    })
}

fn normalize_account_bound<'a>(value: Option<&'a str>) -> Result<Option<&'a str>, Box<dyn Error>> {
    match value {
        None | Some("-") => Ok(None),
        Some(code)
            if !code.is_empty()
                && code.len() <= 8
                && code.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            Ok(Some(code))
        }
        Some(_) => Err("account bound must be - or one to eight digits".into()),
    }
}

fn account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        names.insert(row[code].to_owned(), row[name].to_owned());
    }
    Ok(names)
}
