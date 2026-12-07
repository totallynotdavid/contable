use crate::{
    contabilidad::{anexos, balance_comprobacion, comprobantes, plan_de_cuentas},
    vouchers::{cents, column, money},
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
    "parity",
    "period",
    "currency",
    "nominal_value_per_share",
    "shares_subscribed",
    "shares_paid",
    "shareholder_count",
    "annex_code",
    "shareholder_name",
    "identity_number",
    "share_type",
    "share_type_name",
    "share_count",
    "ledger_balance",
    "filter_currency",
];

struct CapitalConfiguration {
    nominal_value: i128,
    subscribed_shares: u64,
    paid_shares: u64,
    shareholder_count: usize,
}

struct Shareholder {
    name: String,
    identity_number: String,
    share_type: String,
    share_type_name: String,
    share_count: u64,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    capital_config: &Path,
    shareholders_path: &Path,
    share_types_path: &Path,
    year: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: &Path,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must contain four digits".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let month = format!("{year}-12");
    if !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("year is outside the supported calendar range".into());
    }

    let configuration = load_configuration(capital_config, year)?;
    let share_types = load_share_types(share_types_path)?;
    let annex_data = fs::read(annexes)?;
    let identities = anexos::load_report_identities(&annex_data)?;
    let shareholders = load_shareholders(shareholders_path, &share_types, &identities)?;
    if shareholders.len() != configuration.shareholder_count {
        return Err("configured shareholder count does not match shareholder rows".into());
    }

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    let capital_accounts = account_settings
        .iter()
        .filter(|(code, settings)| {
            code.starts_with("50") && settings.kind != "X" && settings.annex_type == "A"
        })
        .map(|(code, _)| code.clone())
        .collect::<std::collections::BTreeSet<_>>();
    if capital_accounts.is_empty() {
        return Err("chart has no account 50 accounts configured with annex type A".into());
    }
    if capital_accounts
        .iter()
        .any(|code| !account_names.contains_key(code))
    {
        return Err("an account 50 capital account has no chart name".into());
    }

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        &month,
        balance_comprobacion::Filters {
            account_start: Some("50"),
            account_end: Some("50999999"),
            currency: Some(currency),
        },
        cost_centers,
        Some(annexes),
        document_types,
        std::io::sink(),
    )?;

    let balances = load_balances(journal, &month, currency, &capital_accounts, &shareholders)?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = year.to_owned();
    criteria[3] = currency.to_owned();
    criteria[4] = money(configuration.nominal_value);
    criteria[5] = configuration.subscribed_shares.to_string();
    criteria[6] = configuration.paid_shares.to_string();
    criteria[7] = configuration.shareholder_count.to_string();
    criteria[15] = currency.to_owned();
    writer.write_record(criteria)?;

    let mut total = 0_i128;
    for (annex_code, shareholder) in &shareholders {
        let balance = balances.get(annex_code).copied().unwrap_or_default();
        writer.write_record([
            "shareholder".to_owned(),
            "partial".to_owned(),
            year.to_owned(),
            currency.to_owned(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            annex_code.clone(),
            shareholder.name.clone(),
            shareholder.identity_number.clone(),
            shareholder.share_type.clone(),
            shareholder.share_type_name.clone(),
            shareholder.share_count.to_string(),
            money(balance),
            String::new(),
        ])?;
        total = total.checked_add(balance).ok_or("capital total overflow")?;
    }
    let mut total_row = vec![String::new(); HEADERS.len()];
    total_row[0] = "general_total".to_owned();
    total_row[1] = "partial".to_owned();
    total_row[2] = year.to_owned();
    total_row[3] = currency.to_owned();
    total_row[14] = money(total);
    writer.write_record(total_row)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load_configuration(path: &Path, year: &str) -> Result<CapitalConfiguration, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let year_column = column(&headers, "year")?;
    let nominal_value = column(&headers, "nominal_value_per_share")?;
    let subscribed = column(&headers, "shares_subscribed")?;
    let paid = column(&headers, "shares_paid")?;
    let shareholder_count = column(&headers, "shareholder_count")?;
    let mut configuration = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if &row[year_column] != year {
            return Err(format!("capital config row {row_number}: year must be {year}").into());
        }
        let nominal_value = cents(&row[nominal_value])?;
        let subscribed_shares = row[subscribed].parse::<u64>().map_err(|_| {
            format!("capital config row {row_number}: invalid subscribed share count")
        })?;
        let paid_shares = row[paid]
            .parse::<u64>()
            .map_err(|_| format!("capital config row {row_number}: invalid paid share count"))?;
        let shareholder_count = row[shareholder_count]
            .parse::<usize>()
            .map_err(|_| format!("capital config row {row_number}: invalid shareholder count"))?;
        if nominal_value <= 0 || paid_shares > subscribed_shares {
            return Err(format!(
                "capital config row {row_number}: invalid nominal value or share counts"
            )
            .into());
        }
        if configuration
            .replace(CapitalConfiguration {
                nominal_value,
                subscribed_shares,
                paid_shares,
                shareholder_count,
            })
            .is_some()
        {
            return Err("capital config must contain one row per year".into());
        }
    }
    configuration.ok_or_else(|| "capital config is empty".into())
}

fn load_share_types(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut types = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].trim().is_empty() {
            return Err(format!("share type row {} has no code or name", index + 2).into());
        }
        if types
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate share type {}", &row[code]).into());
        }
    }
    Ok(types)
}

fn load_shareholders(
    path: &Path,
    share_types: &HashMap<String, String>,
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<BTreeMap<String, Shareholder>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let annex_code = column(&headers, "annex_code")?;
    let share_type = column(&headers, "share_type")?;
    let share_count = column(&headers, "share_count")?;
    let mut shareholders = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let code = row[annex_code].to_owned();
        if code.is_empty() {
            return Err(format!("shareholder row {row_number}: annex code is required").into());
        }
        let identity = identities
            .get(&("A".to_owned(), code.clone()))
            .ok_or_else(|| format!("shareholder row {row_number}: unknown annex A/{code}"))?;
        let share_type_code = row[share_type].to_owned();
        let share_type_name = share_types
            .get(&share_type_code)
            .ok_or_else(|| {
                format!("shareholder row {row_number}: unknown share type {share_type_code}")
            })?
            .clone();
        let shares = row[share_count]
            .parse::<u64>()
            .map_err(|_| format!("shareholder row {row_number}: invalid share count"))?;
        if shareholders
            .insert(
                code.clone(),
                Shareholder {
                    name: identity.name.clone(),
                    identity_number: identity.ruc.clone(),
                    share_type: share_type_code,
                    share_type_name,
                    share_count: shares,
                },
            )
            .is_some()
        {
            return Err(format!("shareholder row {row_number}: duplicate annex {code}").into());
        }
    }
    if shareholders.is_empty() {
        return Err("at least one shareholder is required".into());
    }
    Ok(shareholders)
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

fn load_balances(
    journal: &Path,
    month: &str,
    currency: &str,
    accounts: &std::collections::BTreeSet<String>,
    shareholders: &BTreeMap<String, Shareholder>,
) -> Result<BTreeMap<String, i128>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let annex = column(&headers, "annex")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let mut balances = BTreeMap::<String, i128>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let voucher_date = &row[date];
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &voucher_date[..7] > month || &row[row_currency] != currency {
            continue;
        }
        if !accounts.contains(&row[account]) {
            continue;
        }
        let code = &row[annex];
        if !shareholders.contains_key(code) {
            return Err(format!(
                "row {}: account 50 has unconfigured shareholder annex {code}",
                index + 2
            )
            .into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let signed = match &row[side] {
            "D" | "+" => value,
            "H" | "-" => value.checked_neg().ok_or("capital balance overflow")?,
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let total = balances.entry(code.to_owned()).or_default();
        *total = total
            .checked_add(signed)
            .ok_or("capital balance overflow")?;
    }
    Ok(balances)
}
