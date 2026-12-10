use crate::{
    contabilidad::{anexos, balance_comprobacion, comprobantes, plan_de_cuentas},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const CAPITAL_CONFIGURATION_HEADERS: [&str; 5] = [
    "year",
    "nominal_value_per_share",
    "shares_subscribed",
    "shares_paid",
    "shareholder_count",
];
const SHAREHOLDER_CONFIGURATION_HEADERS: [&str; 3] = ["annex_code", "share_type", "share_count"];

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

#[derive(Clone)]
struct CapitalSetting {
    year: String,
    nominal_value: i128,
    subscribed_shares: u64,
    paid_shares: u64,
    shareholder_count: usize,
}

#[derive(Clone)]
struct ShareholderSetting {
    annex_code: String,
    share_type: String,
    share_count: u64,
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
    validate_year(year)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let month = format!("{year}-12");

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

pub fn crear_capital_configuracion(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    write_capital_settings(&[], &mut out)
}

pub fn listar_capital_configuracion(
    path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    write_capital_settings(&load_capital_settings(path)?, &mut out)
}

pub fn consultar_capital_configuracion(
    path: &Path,
    year: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_year(year)?;
    let settings = load_capital_settings(path)?;
    let setting = settings
        .iter()
        .find(|setting| setting.year == year)
        .ok_or_else(|| format!("capital configuration for {year} is not configured"))?;
    write_capital_settings(std::slice::from_ref(setting), &mut out)
}

pub fn agregar_capital_configuracion(
    path: &Path,
    year: &str,
    nominal_value: &str,
    subscribed_shares: &str,
    paid_shares: &str,
    shareholder_count: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let setting = new_capital_setting(
        year,
        nominal_value,
        subscribed_shares,
        paid_shares,
        shareholder_count,
    )?;
    let mut settings = load_capital_settings(path)?;
    if settings
        .iter()
        .any(|existing| existing.year == setting.year)
    {
        return Err(format!("capital configuration for {} already exists", setting.year).into());
    }
    settings.push(setting);
    write_capital_settings(&settings, &mut out)
}

pub fn modificar_capital_configuracion(
    path: &Path,
    current_year: &str,
    year: &str,
    nominal_value: &str,
    subscribed_shares: &str,
    paid_shares: &str,
    shareholder_count: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let replacement = new_capital_setting(
        year,
        nominal_value,
        subscribed_shares,
        paid_shares,
        shareholder_count,
    )?;
    let mut settings = load_capital_settings(path)?;
    let index = settings
        .iter()
        .position(|setting| setting.year == current_year)
        .ok_or_else(|| format!("capital configuration for {current_year} is not configured"))?;
    if settings
        .iter()
        .enumerate()
        .any(|(position, setting)| position != index && setting.year == replacement.year)
    {
        return Err(format!(
            "capital configuration for {} already exists",
            replacement.year
        )
        .into());
    }
    settings[index] = replacement;
    write_capital_settings(&settings, &mut out)
}

pub fn eliminar_capital_configuracion(
    path: &Path,
    year: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_year(year)?;
    let mut settings = load_capital_settings(path)?;
    let before = settings.len();
    settings.retain(|setting| setting.year != year);
    if settings.len() == before {
        return Err(format!("capital configuration for {year} is not configured").into());
    }
    write_capital_settings(&settings, &mut out)
}

pub fn crear_accionistas_configuracion(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    write_shareholder_settings(&[], &mut out)
}

pub fn listar_accionistas_configuracion(
    path: &Path,
    annexes_path: &Path,
    share_types_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = load_shareholder_settings(path)?;
    validate_shareholder_settings(&settings, annexes_path, share_types_path)?;
    write_shareholder_settings(&settings, &mut out)
}

pub fn consultar_accionista_configuracion(
    path: &Path,
    annex_code: &str,
    annexes_path: &Path,
    share_types_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = load_shareholder_settings(path)?;
    let setting = settings
        .iter()
        .find(|setting| setting.annex_code == annex_code.trim())
        .ok_or_else(|| format!("shareholder annex {} is not configured", annex_code.trim()))?;
    validate_shareholder_settings(
        std::slice::from_ref(setting),
        annexes_path,
        share_types_path,
    )?;
    write_shareholder_settings(std::slice::from_ref(setting), &mut out)
}

pub fn agregar_accionista_configuracion(
    path: &Path,
    annex_code: &str,
    share_type: &str,
    share_count: &str,
    annexes_path: &Path,
    share_types_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let setting = new_shareholder_setting(annex_code, share_type, share_count)?;
    validate_shareholder_settings(
        std::slice::from_ref(&setting),
        annexes_path,
        share_types_path,
    )?;
    let mut settings = load_shareholder_settings(path)?;
    if settings
        .iter()
        .any(|existing| existing.annex_code == setting.annex_code)
    {
        return Err(format!(
            "shareholder annex {} is already configured",
            setting.annex_code
        )
        .into());
    }
    settings.push(setting);
    write_shareholder_settings(&settings, &mut out)
}

pub fn modificar_accionista_configuracion(
    path: &Path,
    current_annex_code: &str,
    annex_code: &str,
    share_type: &str,
    share_count: &str,
    annexes_path: &Path,
    share_types_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let replacement = new_shareholder_setting(annex_code, share_type, share_count)?;
    validate_shareholder_settings(
        std::slice::from_ref(&replacement),
        annexes_path,
        share_types_path,
    )?;
    let mut settings = load_shareholder_settings(path)?;
    let index = settings
        .iter()
        .position(|setting| setting.annex_code == current_annex_code.trim())
        .ok_or_else(|| {
            format!(
                "shareholder annex {} is not configured",
                current_annex_code.trim()
            )
        })?;
    if settings.iter().enumerate().any(|(position, setting)| {
        position != index && setting.annex_code == replacement.annex_code
    }) {
        return Err(format!(
            "shareholder annex {} is already configured",
            replacement.annex_code
        )
        .into());
    }
    settings[index] = replacement;
    write_shareholder_settings(&settings, &mut out)
}

pub fn eliminar_accionista_configuracion(
    path: &Path,
    annex_code: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let annex_code = annex_code.trim();
    let mut settings = load_shareholder_settings(path)?;
    let before = settings.len();
    settings.retain(|setting| setting.annex_code != annex_code);
    if settings.len() == before {
        return Err(format!("shareholder annex {annex_code} is not configured").into());
    }
    write_shareholder_settings(&settings, &mut out)
}

fn load_configuration(path: &Path, year: &str) -> Result<CapitalConfiguration, Box<dyn Error>> {
    let setting = load_capital_settings(path)?
        .into_iter()
        .find(|setting| setting.year == year)
        .ok_or_else(|| format!("capital config has no row for {year}"))?;
    Ok(CapitalConfiguration {
        nominal_value: setting.nominal_value,
        subscribed_shares: setting.subscribed_shares,
        paid_shares: setting.paid_shares,
        shareholder_count: setting.shareholder_count,
    })
}

fn load_capital_settings(path: &Path) -> Result<Vec<CapitalSetting>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("capital configuration has empty or duplicate columns".into());
    }
    let year = column(&headers, "year")?;
    let nominal_value = column(&headers, "nominal_value_per_share")?;
    let subscribed = column(&headers, "shares_subscribed")?;
    let paid = column(&headers, "shares_paid")?;
    let shareholder_count = column(&headers, "shareholder_count")?;
    let mut settings = Vec::new();
    let mut seen_years = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("capital config row {row_number}: unexpected number of fields").into(),
            );
        }
        let setting = new_capital_setting(
            row[year].trim(),
            row[nominal_value].trim(),
            row[subscribed].trim(),
            row[paid].trim(),
            row[shareholder_count].trim(),
        )
        .map_err(|error| format!("capital config row {row_number}: {error}"))?;
        if !seen_years.insert(setting.year.clone()) {
            return Err(format!("capital config has duplicate year {}", setting.year).into());
        }
        settings.push(setting);
    }
    Ok(settings)
}

fn new_capital_setting(
    year: &str,
    nominal_value: &str,
    subscribed_shares: &str,
    paid_shares: &str,
    shareholder_count: &str,
) -> Result<CapitalSetting, Box<dyn Error>> {
    validate_year(year)?;
    let nominal_value = cents(nominal_value)?;
    let subscribed_shares = subscribed_shares
        .parse::<u64>()
        .map_err(|_| "invalid subscribed share count")?;
    let paid_shares = paid_shares
        .parse::<u64>()
        .map_err(|_| "invalid paid share count")?;
    let shareholder_count = shareholder_count
        .parse::<usize>()
        .map_err(|_| "invalid shareholder count")?;
    if nominal_value <= 0 || paid_shares > subscribed_shares {
        return Err("invalid nominal value or share counts".into());
    }
    Ok(CapitalSetting {
        year: year.to_owned(),
        nominal_value,
        subscribed_shares,
        paid_shares,
        shareholder_count,
    })
}

fn validate_year(year: &str) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must contain four digits".into());
    }
    if !comprobantes::valid_date(&format!("{year}-12-01")) {
        return Err("year is outside the supported calendar range".into());
    }
    Ok(())
}

fn write_capital_settings(
    settings: &[CapitalSetting],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(CAPITAL_CONFIGURATION_HEADERS)?;
    for setting in settings {
        writer.write_record([
            setting.year.as_str(),
            &money(setting.nominal_value),
            &setting.subscribed_shares.to_string(),
            &setting.paid_shares.to_string(),
            &setting.shareholder_count.to_string(),
        ])?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load_shareholder_settings(path: &Path) -> Result<Vec<ShareholderSetting>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("shareholder configuration has empty or duplicate columns".into());
    }
    let annex_code = column(&headers, "annex_code")?;
    let share_type = column(&headers, "share_type")?;
    let share_count = column(&headers, "share_count")?;
    let mut settings = Vec::new();
    let mut seen_annexes = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("shareholder row {row_number}: unexpected number of fields").into(),
            );
        }
        let setting = new_shareholder_setting(
            row[annex_code].trim(),
            row[share_type].trim(),
            row[share_count].trim(),
        )
        .map_err(|error| format!("shareholder row {row_number}: {error}"))?;
        if !seen_annexes.insert(setting.annex_code.clone()) {
            return Err(format!(
                "shareholder row {row_number}: duplicate annex {}",
                setting.annex_code
            )
            .into());
        }
        settings.push(setting);
    }
    Ok(settings)
}

fn new_shareholder_setting(
    annex_code: &str,
    share_type: &str,
    share_count: &str,
) -> Result<ShareholderSetting, Box<dyn Error>> {
    let annex_code = annex_code.trim();
    let share_type = share_type.trim();
    if annex_code.is_empty() {
        return Err("annex code is required".into());
    }
    if share_type.is_empty() {
        return Err("share type is required".into());
    }
    let share_count = share_count
        .parse::<u64>()
        .map_err(|_| "invalid share count")?;
    Ok(ShareholderSetting {
        annex_code: annex_code.to_owned(),
        share_type: share_type.to_owned(),
        share_count,
    })
}

fn validate_shareholder_settings(
    settings: &[ShareholderSetting],
    annexes_path: &Path,
    share_types_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let annex_data = fs::read(annexes_path)?;
    let identities = anexos::load_report_identities(&annex_data)?;
    let share_types = load_share_types(share_types_path)?;
    for setting in settings {
        if !identities.contains_key(&("A".to_owned(), setting.annex_code.clone())) {
            return Err(format!("unknown shareholder annex A/{}", setting.annex_code).into());
        }
        if !share_types.contains_key(&setting.share_type) {
            return Err(format!("unknown share type {}", setting.share_type).into());
        }
    }
    Ok(())
}

fn write_shareholder_settings(
    settings: &[ShareholderSetting],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(SHAREHOLDER_CONFIGURATION_HEADERS)?;
    for setting in settings {
        writer.write_record([
            setting.annex_code.as_str(),
            setting.share_type.as_str(),
            &setting.share_count.to_string(),
        ])?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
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
    let mut shareholders = BTreeMap::new();
    for (index, setting) in load_shareholder_settings(path)?.into_iter().enumerate() {
        let row_number = index + 2;
        let code = setting.annex_code;
        let identity = identities
            .get(&("A".to_owned(), code.clone()))
            .ok_or_else(|| format!("shareholder row {row_number}: unknown annex A/{code}"))?;
        let share_type_code = setting.share_type;
        let share_type_name = share_types
            .get(&share_type_code)
            .ok_or_else(|| {
                format!("shareholder row {row_number}: unknown share type {share_type_code}")
            })?
            .clone();
        let shares = setting.share_count;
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::<String, i128>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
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
