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

const CONFIGURATION_HEADERS: [&str; 2] = ["account", "level"];

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "period",
    "level",
    "account",
    "account_name",
    "annex_type",
    "annex_code",
    "annex_name",
    "document_type",
    "document_number",
    "currency",
    "debit_balance",
    "credit_balance",
    "signed_balance",
    "filter_currency",
    "filter_account_count",
    "filter_level_3_account_count",
];

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

struct Account {
    name: String,
    annex_type: String,
    level: u8,
}

#[derive(Clone)]
struct AccountLevelSetting {
    account: String,
    level: u8,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct DocumentKey {
    account: String,
    annex_type: String,
    annex_code: String,
    document_type: String,
    document_number: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    configuration: &Path,
    annexes: &Path,
    document_types: Option<&Path>,
    month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let account_data = fs::read(accounts)?;
    let chart = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    let selected_accounts = load_configuration(configuration, &chart, &account_names)?;
    let needs_documents = selected_accounts.values().any(|account| account.level == 3);
    let identities = if needs_documents {
        let annex_data = fs::read(annexes)?;
        anexos::load_report_identities(&annex_data)?
    } else {
        BTreeMap::new()
    };

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters::default(),
        cost_centers,
        Some(annexes),
        document_types,
        std::io::sink(),
    )?;

    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let (annex, document_type, document_number) = if needs_documents {
        (
            Some(column(&headers, "annex")?),
            Some(column(&headers, "document_type")?),
            Some(column(&headers, "document_number")?),
        )
    } else {
        (None, None, None)
    };
    let mut account_totals = BTreeMap::<String, Totals>::new();
    let mut document_totals = BTreeMap::<DocumentKey, Totals>::new();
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
        let account_code = &row[account];
        let Some(selected) = selected_accounts.get(account_code) else {
            continue;
        };
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if selected.level == 2 {
            add(
                account_totals.entry(account_code.to_owned()).or_default(),
                &row[side],
                value,
            )?;
            continue;
        }

        let annex_code = row[annex.expect("level 3 requires annex column")].to_owned();
        let document_type =
            row[document_type.expect("level 3 requires document type column")].to_owned();
        let document_number =
            row[document_number.expect("level 3 requires document number column")].to_owned();
        if annex_code.is_empty() || document_type.is_empty() || document_number.is_empty() {
            return Err(format!(
                "row {}: level 3 requires an annex, document type, and document number",
                index + 2
            )
            .into());
        }
        if !identities.contains_key(&(selected.annex_type.clone(), annex_code.clone())) {
            return Err(format!(
                "row {}: unknown annex {}/{}",
                index + 2,
                selected.annex_type,
                annex_code
            )
            .into());
        }
        let key = DocumentKey {
            account: account_code.to_owned(),
            annex_type: selected.annex_type.clone(),
            annex_code,
            document_type,
            document_number,
        };
        add(document_totals.entry(key).or_default(), &row[side], value)?;
    }

    let level_3_count = selected_accounts
        .values()
        .filter(|account| account.level == 3)
        .count();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[11] = currency.to_owned();
    criteria[15] = currency.to_owned();
    criteria[16] = selected_accounts.len().to_string();
    criteria[17] = level_3_count.to_string();
    writer.write_record(criteria)?;

    let mut general = Totals::default();
    for (code, selected) in &selected_accounts {
        if selected.level == 2 {
            let Some(totals) = account_totals.get(code).copied() else {
                continue;
            };
            write_balance(
                &mut writer,
                "account_balance",
                month,
                "2",
                code,
                &selected.name,
                "",
                "",
                "",
                "",
                "",
                currency,
                totals,
            )?;
            add_totals(&mut general, totals)?;
            continue;
        }

        let mut subtotal = Totals::default();
        for (key, totals) in document_totals
            .iter()
            .filter(|(key, _)| key.account == *code)
        {
            let identity = identities
                .get(&(key.annex_type.clone(), key.annex_code.clone()))
                .ok_or_else(|| format!("missing annex {}/{}", key.annex_type, key.annex_code))?;
            write_balance(
                &mut writer,
                "document_balance",
                month,
                "3",
                code,
                &selected.name,
                &key.annex_type,
                &key.annex_code,
                &identity.name,
                &key.document_type,
                &key.document_number,
                currency,
                *totals,
            )?;
            add_totals(&mut subtotal, *totals)?;
        }
        if subtotal.debit != 0 || subtotal.credit != 0 {
            write_balance(
                &mut writer,
                "account_total",
                month,
                "3",
                code,
                &selected.name,
                "",
                "",
                "SALDO CUENTA",
                "",
                "",
                currency,
                subtotal,
            )?;
            add_totals(&mut general, subtotal)?;
        }
    }
    write_balance(
        &mut writer,
        "general_total",
        month,
        "",
        "",
        "",
        "",
        "",
        "TOTAL GENERAL",
        "",
        "",
        currency,
        general,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn crear_configuracion(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    write_configuration(&[], &mut out)
}

pub fn listar_configuracion(
    path: &Path,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = load_account_level_settings(path)?;
    validate_account_level_settings(&settings, accounts_path)?;
    write_configuration(&settings, &mut out)
}

pub fn consultar_configuracion(
    path: &Path,
    account: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account = account.trim();
    let settings = load_account_level_settings(path)?;
    let selected = settings
        .iter()
        .find(|setting| setting.account == account)
        .ok_or_else(|| format!("deferred-gains account {account} is not configured"))?;
    validate_account_level_settings(std::slice::from_ref(selected), accounts_path)?;
    write_configuration(std::slice::from_ref(selected), &mut out)
}

pub fn agregar_configuracion(
    path: &Path,
    account: &str,
    level: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let setting = new_account_level_setting(account, level)?;
    validate_account_level_settings(std::slice::from_ref(&setting), accounts_path)?;
    let mut settings = load_account_level_settings(path)?;
    if settings
        .iter()
        .any(|existing| existing.account == setting.account)
    {
        return Err(format!(
            "deferred-gains account {} is already configured",
            setting.account
        )
        .into());
    }
    settings.push(setting);
    write_configuration(&settings, &mut out)
}

pub fn modificar_configuracion(
    path: &Path,
    current_account: &str,
    account: &str,
    level: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let replacement = new_account_level_setting(account, level)?;
    validate_account_level_settings(std::slice::from_ref(&replacement), accounts_path)?;
    let mut settings = load_account_level_settings(path)?;
    let index = settings
        .iter()
        .position(|setting| setting.account == current_account.trim())
        .ok_or_else(|| {
            format!(
                "deferred-gains account {} is not configured",
                current_account.trim()
            )
        })?;
    if settings
        .iter()
        .enumerate()
        .any(|(position, setting)| position != index && setting.account == replacement.account)
    {
        return Err(format!(
            "deferred-gains account {} is already configured",
            replacement.account
        )
        .into());
    }
    settings[index] = replacement;
    write_configuration(&settings, &mut out)
}

pub fn eliminar_configuracion(
    path: &Path,
    account: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account = account.trim();
    let mut settings = load_account_level_settings(path)?;
    let before = settings.len();
    settings.retain(|setting| setting.account != account);
    if settings.len() == before {
        return Err(format!("deferred-gains account {account} is not configured").into());
    }
    write_configuration(&settings, &mut out)
}

fn load_configuration(
    path: &Path,
    chart: &HashMap<String, plan_de_cuentas::AccountSettings>,
    names: &HashMap<String, String>,
) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let settings = load_account_level_settings(path)?;
    let mut selected = BTreeMap::new();
    for (index, setting) in settings.into_iter().enumerate() {
        let row_number = index + 2;
        let (account, name) = validate_account_level_setting(&setting, chart, names)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if selected
            .insert(
                setting.account.clone(),
                Account {
                    name: name.clone(),
                    annex_type: account.annex_type.clone(),
                    level: setting.level,
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate account {}", setting.account).into());
        }
    }
    if selected.is_empty() {
        return Err("at least one deferred-gains account is required".into());
    }
    Ok(selected)
}

fn load_account_level_settings(path: &Path) -> Result<Vec<AccountLevelSetting>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("deferred-gains configuration has empty or duplicate columns".into());
    }
    let account_column = column(&headers, "account")?;
    let level_column = column(&headers, "level")?;
    let mut settings = Vec::new();
    let mut seen_accounts = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: unexpected number of fields").into());
        }
        let account = row[account_column].trim();
        if account.is_empty() {
            return Err(format!("row {row_number}: account is required").into());
        }
        let level = parse_account_level(row[level_column].trim())
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if !seen_accounts.insert(account.to_owned()) {
            return Err(format!("row {row_number}: duplicate account {account}").into());
        }
        settings.push(AccountLevelSetting {
            account: account.to_owned(),
            level,
        });
    }
    Ok(settings)
}

fn new_account_level_setting(
    account: &str,
    level: &str,
) -> Result<AccountLevelSetting, Box<dyn Error>> {
    let account = account.trim();
    if account.is_empty() {
        return Err("account is required".into());
    }
    Ok(AccountLevelSetting {
        account: account.to_owned(),
        level: parse_account_level(level)?,
    })
}

fn parse_account_level(level: &str) -> Result<u8, Box<dyn Error>> {
    match level {
        "2" => Ok(2),
        "3" => Ok(3),
        _ => Err("level must be 2 or 3".into()),
    }
}

fn validate_account_level_settings(
    settings: &[AccountLevelSetting],
    accounts_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let account_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&account_data)?;
    let names = load_account_names(&account_data)?;
    for setting in settings {
        validate_account_level_setting(setting, &chart, &names)?;
    }
    Ok(())
}

fn validate_account_level_setting<'a>(
    setting: &AccountLevelSetting,
    chart: &'a HashMap<String, plan_de_cuentas::AccountSettings>,
    names: &'a HashMap<String, String>,
) -> Result<(&'a plan_de_cuentas::AccountSettings, &'a String), Box<dyn Error>> {
    let code = setting.account.as_str();
    let account = chart
        .get(code)
        .ok_or_else(|| format!("unknown account {code}"))?;
    if account.kind == "X" {
        return Err(format!("account {code} is a title account").into());
    }
    if !code.starts_with("49") {
        return Err(format!("account {code} is not in account 49").into());
    }
    let name = names
        .get(code)
        .ok_or_else(|| format!("account {code} has no name"))?;
    if setting.level == 3 && account.annex_type.is_empty() {
        return Err(format!("level 3 account {code} needs an annex type").into());
    }
    Ok((account, name))
}

fn write_configuration(
    settings: &[AccountLevelSetting],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(CONFIGURATION_HEADERS)?;
    for setting in settings {
        writer.write_record([&setting.account, &setting.level.to_string()])?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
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

fn add(totals: &mut Totals, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
    let total = match side {
        "D" | "+" => &mut totals.debit,
        "H" | "-" => &mut totals.credit,
        _ => return Err("invalid debit/credit side".into()),
    };
    *total = total.checked_add(amount).ok_or("balance overflow")?;
    Ok(())
}

fn add_totals(target: &mut Totals, value: Totals) -> Result<(), Box<dyn Error>> {
    target.debit = target
        .debit
        .checked_add(value.debit)
        .ok_or("debit total overflow")?;
    target.credit = target
        .credit
        .checked_add(value.credit)
        .ok_or("credit total overflow")?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_balance(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    month: &str,
    level: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex_code: &str,
    annex_name: &str,
    document_type: &str,
    document_number: &str,
    currency: &str,
    totals: Totals,
) -> Result<(), Box<dyn Error>> {
    let signed = totals
        .debit
        .checked_sub(totals.credit)
        .ok_or("signed balance overflow")?;
    writer.write_record([
        record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        level.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
        annex_type.to_owned(),
        annex_code.to_owned(),
        annex_name.to_owned(),
        document_type.to_owned(),
        document_number.to_owned(),
        currency.to_owned(),
        money(totals.debit),
        money(totals.credit),
        money(signed),
        String::new(),
        String::new(),
        String::new(),
    ])?;
    Ok(())
}
