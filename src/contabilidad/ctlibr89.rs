use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, balance_comprobacion, comprobantes, plan_de_cuentas},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const BOOK_ACCOUNT_HEADERS: [&str; 2] = ["column", "account"];

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "period",
    "annex_code",
    "start_date",
    "description",
    "intangible_type",
    "intangible_type_name",
    "currency",
    "book_value",
    "accumulated_amortization",
    "net_book_value",
    "filter_annex_start",
    "filter_annex_end",
    "filter_currency",
];

struct BookAccounts {
    cost: String,
    amortization: String,
}

#[derive(Clone)]
struct BookAccountSetting {
    column: String,
    account: String,
}

struct Intangible {
    start_date: String,
    name: String,
    kind: String,
    kind_name: String,
}

#[derive(Clone, Default)]
struct Values {
    cost: i128,
    amortization: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    book_accounts: &Path,
    intangible_types: &Path,
    intangibles: &Path,
    month: &str,
    annex_start: &str,
    annex_end: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: &Path,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    if annex_start.is_empty() || annex_end.is_empty() || annex_start > annex_end {
        return Err("annex range must be non-empty and ordered".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let account_data = fs::read(accounts)?;
    let chart = plan_de_cuentas::load_account_settings(&account_data)?;
    let book_accounts = load_book_accounts(book_accounts)?;
    validate_book_account(&chart, &book_accounts.cost, "01 VALOR CONTABLE")?;
    validate_book_account(
        &chart,
        &book_accounts.amortization,
        "02 AMORTIZACIÓN CONTABLE",
    )?;
    if book_accounts.cost == book_accounts.amortization {
        return Err("book value and accumulated amortization accounts must differ".into());
    }

    let types = load_intangible_types(intangible_types)?;
    let annex_data = fs::read(annexes)?;
    let annex_identities = anexos::load_report_identities(&annex_data)?;
    let intangibles = load_intangibles(intangibles, &types, &annex_identities)?;
    let selected = intangibles
        .into_iter()
        .filter(|(code, _)| code.as_str() >= annex_start && code.as_str() <= annex_end)
        .collect::<BTreeMap<_, _>>();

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

    let values = load_values(
        journal,
        month,
        currency,
        &book_accounts,
        &selected,
        annex_start,
        annex_end,
    )?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[12] = annex_start.to_owned();
    criteria[13] = annex_end.to_owned();
    criteria[14] = currency.to_owned();
    writer.write_record(criteria)?;

    let mut total_cost = 0_i128;
    let mut total_amortization = 0_i128;
    let mut total_net = 0_i128;
    for (code, intangible) in &selected {
        let amount = values.get(code).cloned().unwrap_or_default();
        let net = amount
            .cost
            .checked_sub(amount.amortization)
            .ok_or("net book value overflow")?;
        writer.write_record([
            "intangible".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            code.clone(),
            intangible.start_date.clone(),
            intangible.name.clone(),
            intangible.kind.clone(),
            intangible.kind_name.clone(),
            currency.to_owned(),
            money(amount.cost),
            money(amount.amortization),
            money(net),
            String::new(),
            String::new(),
            String::new(),
        ])?;
        total_cost = total_cost
            .checked_add(amount.cost)
            .ok_or("total book value overflow")?;
        total_amortization = total_amortization
            .checked_add(amount.amortization)
            .ok_or("total amortization overflow")?;
        total_net = total_net
            .checked_add(net)
            .ok_or("total net book value overflow")?;
    }
    write_totals(
        &mut writer,
        month,
        currency,
        total_cost,
        total_amortization,
        total_net,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn crear_cuentas(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(BOOK_ACCOUNT_HEADERS)?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn listar_cuentas(
    path: &Path,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = load_book_account_settings(path)?;
    validate_book_account_settings(&settings, accounts_path)?;
    write_book_account_settings(&settings, &mut out)
}

pub fn consultar_cuenta(
    path: &Path,
    column: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_book_column(column)?;
    let settings = load_book_account_settings(path)?;
    let selected = settings
        .iter()
        .find(|setting| setting.column == column)
        .ok_or_else(|| format!("intangible book column {column} is not configured"))?;
    validate_book_account_path(accounts_path, &selected.account, column_label(column))?;
    write_book_account_settings(std::slice::from_ref(selected), &mut out)
}

pub fn agregar_cuenta(
    path: &Path,
    column: &str,
    account: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_book_column(column)?;
    validate_book_account_path(accounts_path, account, column_label(column))?;
    let mut settings = load_book_account_settings(path)?;
    if settings.iter().any(|setting| setting.column == column) {
        return Err(format!("intangible book column {column} is already configured").into());
    }
    settings.push(BookAccountSetting {
        column: column.to_owned(),
        account: account.trim().to_owned(),
    });
    write_book_account_settings(&settings, &mut out)
}

pub fn modificar_cuenta(
    path: &Path,
    column: &str,
    account: &str,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_book_column(column)?;
    validate_book_account_path(accounts_path, account, column_label(column))?;
    let mut settings = load_book_account_settings(path)?;
    let setting = settings
        .iter_mut()
        .find(|setting| setting.column == column)
        .ok_or_else(|| format!("intangible book column {column} is not configured"))?;
    setting.account = account.trim().to_owned();
    write_book_account_settings(&settings, &mut out)
}

pub fn eliminar_cuenta(
    path: &Path,
    column: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_book_column(column)?;
    let mut settings = load_book_account_settings(path)?;
    let before = settings.len();
    settings.retain(|setting| setting.column != column);
    if settings.len() == before {
        return Err(format!("intangible book column {column} is not configured").into());
    }
    write_book_account_settings(&settings, &mut out)
}

fn load_book_accounts(path: &Path) -> Result<BookAccounts, Box<dyn Error>> {
    let mut configured = load_book_account_settings(path)?
        .into_iter()
        .map(|setting| (setting.column, setting.account))
        .collect::<HashMap<_, _>>();
    let cost = configured
        .remove("01")
        .ok_or("intangible book column 01 VALOR CONTABLE is not configured")?;
    let amortization = configured
        .remove("02")
        .ok_or("intangible book column 02 AMORTIZACIÓN CONTABLE is not configured")?;
    Ok(BookAccounts { cost, amortization })
}

fn load_book_account_settings(path: &Path) -> Result<Vec<BookAccountSetting>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("intangible book account CSV has empty or duplicate columns".into());
    }
    let column_code = column(&headers, "column")?;
    let account_code = column(&headers, "account")?;
    let mut settings = Vec::new();
    let mut seen_columns = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: unexpected number of fields").into());
        }
        let column = row[column_code].trim();
        validate_book_column(column).map_err(|error| format!("row {row_number}: {error}"))?;
        let account = row[account_code].trim();
        if account.is_empty() {
            return Err(format!("row {row_number}: account is required").into());
        }
        if !seen_columns.insert(column.to_owned()) {
            return Err(format!("duplicate intangible book column {column}").into());
        }
        settings.push(BookAccountSetting {
            column: column.to_owned(),
            account: account.to_owned(),
        });
    }
    Ok(settings)
}

fn validate_book_account_settings(
    settings: &[BookAccountSetting],
    accounts_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let account_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&account_data)?;
    for setting in settings {
        validate_book_account(&chart, &setting.account, column_label(&setting.column))?;
    }
    Ok(())
}

fn validate_book_account_path(
    accounts_path: &Path,
    account: &str,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    if account.trim().is_empty() {
        return Err("account is required".into());
    }
    let account_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&account_data)?;
    validate_book_account(&chart, account.trim(), label)
}

fn validate_book_column(column: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(column, "01" | "02") {
        return Err("column must be 01 or 02".into());
    }
    Ok(())
}

fn column_label(column: &str) -> &'static str {
    match column {
        "01" => "01 VALOR CONTABLE",
        "02" => "02 AMORTIZACIÓN CONTABLE",
        _ => "intangible book account",
    }
}

fn write_book_account_settings(
    settings: &[BookAccountSetting],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(BOOK_ACCOUNT_HEADERS)?;
    for setting in settings {
        writer.write_record([&setting.column, &setting.account])?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_book_account(
    chart: &HashMap<String, plan_de_cuentas::AccountSettings>,
    code: &str,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    let account = chart
        .get(code)
        .ok_or_else(|| format!("{label}: unknown account {code}"))?;
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("{label}: account {code} is a title account").into());
    }
    if account.annex_type != "I" {
        return Err(format!("{label}: account {code} must use annex type I").into());
    }
    Ok(())
}

fn load_intangible_types(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut types = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].trim().is_empty() {
            return Err(format!("intangible type row {} has no code or name", index + 2).into());
        }
        if types
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate intangible type {}", &row[code]).into());
        }
    }
    Ok(types)
}

fn load_intangibles(
    path: &Path,
    types: &HashMap<String, String>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<BTreeMap<String, Intangible>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let start_date = column(&headers, "start_date")?;
    let kind = column(&headers, "intangible_type")?;
    let mut intangibles = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row[code].is_empty() || row[name].trim().is_empty() {
            return Err(format!("intangible row {row_number} has no code or name").into());
        }
        if !comprobantes::valid_date(&row[start_date]) {
            return Err(format!("intangible row {row_number} has an invalid start date").into());
        }
        if !annexes.contains_key(&("I".to_owned(), row[code].to_owned())) {
            return Err(format!(
                "intangible row {row_number}: annex type I code {} is missing from annexes",
                &row[code]
            )
            .into());
        }
        let type_name = types
            .get(&row[kind])
            .ok_or_else(|| format!("intangible row {row_number}: unknown type {}", &row[kind]))?;
        let intangible = Intangible {
            start_date: row[start_date].to_owned(),
            name: row[name].to_owned(),
            kind: row[kind].to_owned(),
            kind_name: type_name.clone(),
        };
        if intangibles
            .insert(row[code].to_owned(), intangible)
            .is_some()
        {
            return Err(format!("duplicate intangible {}", &row[code]).into());
        }
    }
    Ok(intangibles)
}

fn load_values(
    journal: &Path,
    month: &str,
    currency: &str,
    accounts: &BookAccounts,
    intangibles: &BTreeMap<String, Intangible>,
    annex_start: &str,
    annex_end: &str,
) -> Result<BTreeMap<String, Values>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let annex = column(&headers, "annex")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut values = BTreeMap::<String, Values>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date_value = &row[date];
        if !comprobantes::valid_date(date_value) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &date_value[..7] > month || &row[row_currency] != currency {
            continue;
        }
        let account_kind = if &row[account] == accounts.cost {
            true
        } else if &row[account] == accounts.amortization {
            false
        } else {
            continue;
        };
        let code = &row[annex];
        if code < annex_start || code > annex_end {
            continue;
        }
        if !intangibles.contains_key(code) {
            return Err(format!(
                "row {}: intangible annex {code} is not configured",
                index + 2
            )
            .into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let signed = match (&row[side], account_kind) {
            ("D" | "+", true) | ("H" | "-", false) => value,
            ("H" | "-", true) | ("D" | "+", false) => {
                value.checked_neg().ok_or("intangible balance overflow")?
            }
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let amount = values.entry(code.to_owned()).or_default();
        if account_kind {
            amount.cost = amount
                .cost
                .checked_add(signed)
                .ok_or("intangible book value overflow")?;
        } else {
            amount.amortization = amount
                .amortization
                .checked_add(signed)
                .ok_or("intangible amortization overflow")?;
        }
    }
    Ok(values)
}

fn write_totals(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    currency: &str,
    cost: i128,
    amortization: i128,
    net: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "general_total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[8] = currency.to_owned();
    row[9] = money(cost);
    row[10] = money(amortization);
    row[11] = money(net);
    writer.write_record(row)?;
    Ok(())
}
