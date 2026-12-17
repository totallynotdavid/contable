use crate::{
    contabilidad::centros_costo,
    contabilidad::importes::{cents, money},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 7] = [
    "period",
    "currency",
    "basis",
    "cost_center",
    "statement",
    "account",
    "amount",
];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Key {
    period: String,
    currency: String,
    basis: String,
    cost_center: String,
    statement: String,
    account: String,
}

#[derive(Clone)]
struct Budget {
    key: Key,
    amount: i128,
}

pub(crate) struct ReportRow {
    pub period: String,
    pub currency: String,
    pub basis: String,
    pub cost_center: String,
    pub statement: String,
    pub account: String,
    pub amount: i128,
}

#[derive(Default)]
struct Account {
    is_title: bool,
    requires_cost_center: bool,
    function: String,
    nature: String,
    alternate_function: String,
    alternate_nature: String,
}

#[derive(Clone, Copy)]
enum ImportPolicy {
    Overwrite,
    NewOnly,
}

impl ImportPolicy {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "overwrite" => Ok(Self::Overwrite),
            "new-only" => Ok(Self::NewOnly),
            _ => Err("import policy must be overwrite or new-only".into()),
        }
    }
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_budget(&BTreeMap::new(), out)
}

pub fn exportar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_budget(&load(&fs::read(path)?)?, out)
}

pub(crate) fn validar_moneda(data: &[u8], expected: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(expected, "MN" | "US") {
        return Err("expected budget currency must be MN or US".into());
    }
    for budget in load(data)?.values() {
        if budget.key.currency != expected {
            return Err(format!(
                "budget currency {} does not match Table 93 MONPRE {expected}",
                budget.key.currency
            )
            .into());
        }
    }
    Ok(())
}

pub fn listar(
    path: &Path,
    period: Option<&str>,
    basis: Option<&str>,
    cost_center: Option<&str>,
    account: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let records = load(&fs::read(path)?)?;
    let filtered = records
        .into_iter()
        .filter(|(key, _)| {
            period.is_none_or(|value| value == key.period)
                && basis.is_none_or(|value| value == key.basis)
                && cost_center.is_none_or(|value| value == key.cost_center)
                && account.is_none_or(|value| value == key.account)
        })
        .collect();
    write_budget(&filtered, out)
}

pub fn agregar(
    path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    key: KeyInput<'_>,
    amount: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut budgets = load(&fs::read(path)?)?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    let entry = build_entry(key, amount, &accounts, &centers)?;
    if budgets.contains_key(&entry.key) {
        return Err("budget entry already exists; use modificar or importar overwrite".into());
    }
    ensure_currency(&budgets, &entry.key.currency)?;
    budgets.insert(entry.key.clone(), entry);
    validate_income_scope(&budgets)?;
    write_budget(&budgets, out)
}

pub fn modificar(
    path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    key: KeyInput<'_>,
    amount: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut budgets = load(&fs::read(path)?)?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    let entry = build_entry(key, amount, &accounts, &centers)?;
    if !budgets.contains_key(&entry.key) {
        return Err("budget entry not found".into());
    }
    ensure_currency(&budgets, &entry.key.currency)?;
    budgets.insert(entry.key.clone(), entry);
    validate_income_scope(&budgets)?;
    write_budget(&budgets, out)
}

pub fn eliminar(path: &Path, key: KeyInput<'_>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut budgets = load(&fs::read(path)?)?;
    let key = parse_key(key)?;
    if budgets.remove(&key).is_none() {
        return Err("budget entry not found".into());
    }
    write_budget(&budgets, out)
}

pub fn importar(
    budget_path: &Path,
    input_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    policy: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let policy = ImportPolicy::parse(policy)?;
    let mut budgets = load(&fs::read(budget_path)?)?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    let incoming = read_budget(&fs::read(input_path)?, &accounts, &centers)?;
    if let Some(currency) = incoming
        .values()
        .next()
        .map(|entry| entry.key.currency.as_str())
    {
        ensure_currency(&budgets, currency)?;
    }

    for (key, entry) in incoming {
        if matches!(policy, ImportPolicy::NewOnly) && budgets.contains_key(&key) {
            continue;
        }
        budgets.insert(key, entry);
    }
    validate_income_scope(&budgets)?;
    write_budget(&budgets, out)
}

pub struct KeyInput<'a> {
    pub period: &'a str,
    pub currency: &'a str,
    pub basis: &'a str,
    pub cost_center: &'a str,
    pub statement: &'a str,
    pub account: &'a str,
}

fn parse_key(input: KeyInput<'_>) -> Result<Key, Box<dyn Error>> {
    validate_period(input.period)?;
    if !matches!(input.currency, "MN" | "US") {
        return Err("budget currency must be MN or US".into());
    }
    if input.account.trim().is_empty() {
        return Err("budget account is required".into());
    }
    match input.basis {
        "cost-center" => {
            if input.cost_center.trim().is_empty() || input.cost_center == "-" {
                return Err("cost-center basis requires a cost center".into());
            }
            if !input.statement.is_empty() && input.statement != "-" {
                return Err("cost-center basis does not use a statement".into());
            }
        }
        "income" => {
            if !input.cost_center.is_empty() && input.cost_center != "-" {
                return Err("income basis must not have a cost center".into());
            }
            if !matches!(input.statement, "" | "-" | "11" | "13" | "21" | "23") {
                return Err("income statement format must be -, 11, 13, 21, or 23".into());
            }
        }
        _ => return Err("budget basis must be cost-center or income".into()),
    }
    Ok(Key {
        period: input.period.trim().to_owned(),
        currency: input.currency.trim().to_owned(),
        basis: input.basis.trim().to_owned(),
        cost_center: if input.cost_center == "-" {
            String::new()
        } else {
            input.cost_center.trim().to_owned()
        },
        statement: if input.statement == "-" {
            String::new()
        } else {
            input.statement.trim().to_owned()
        },
        account: input.account.trim().to_owned(),
    })
}

fn build_entry(
    key: KeyInput<'_>,
    amount: &str,
    accounts: &BTreeMap<String, Account>,
    centers: &BTreeMap<String, String>,
) -> Result<Budget, Box<dyn Error>> {
    let key = parse_key(key)?;
    let amount = cents(amount)?;
    if amount < 0 {
        return Err("budget amount must be nonnegative".into());
    }
    let account = accounts
        .get(&key.account)
        .ok_or_else(|| format!("unknown account {}", key.account))?;
    if account.is_title {
        return Err(format!("title account {} cannot be budgeted", key.account).into());
    }
    match key.basis.as_str() {
        "cost-center" => {
            if !account.requires_cost_center {
                return Err(
                    format!("account {} is not configured for cost centers", key.account).into(),
                );
            }
            if !centers.contains_key(&key.cost_center) {
                return Err(format!("unknown cost center {}", key.cost_center).into());
            }
        }
        "income" => {
            let formats = [
                ("11", account.function.as_str()),
                ("13", account.nature.as_str()),
                ("21", account.alternate_function.as_str()),
                ("23", account.alternate_nature.as_str()),
            ];
            if key.statement.is_empty() {
                if !formats.iter().any(|(_, code)| !code.trim().is_empty()) {
                    return Err(
                        format!("account {} has no income-statement format", key.account).into(),
                    );
                }
            } else {
                let format = formats
                    .iter()
                    .find(|(table, _)| *table == key.statement)
                    .map(|(_, code)| *code)
                    .expect("parse_key validates income statements");
                if format.trim().is_empty() {
                    return Err(format!(
                        "account {} has no Table {} budget format",
                        key.account, key.statement
                    )
                    .into());
                }
            }
        }
        _ => unreachable!("parse_key validates budget basis"),
    }
    Ok(Budget { key, amount })
}

fn read_budget(
    data: &[u8],
    accounts: &BTreeMap<String, Account>,
    centers: &BTreeMap<String, String>,
) -> Result<BTreeMap<Key, Budget>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("budget CSV columns must be {}", HEADERS.join(",")).into());
    }
    let mut budgets = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let entry = build_entry(
            KeyInput {
                period: &row[0],
                currency: &row[1],
                basis: &row[2],
                cost_center: &row[3],
                statement: &row[4],
                account: &row[5],
            },
            &row[6],
            accounts,
            centers,
        )
        .map_err(|error| format!("row {row_number}: {error}"))?;
        if budgets.insert(entry.key.clone(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate budget entry").into());
        }
    }
    if let Some(currency) = budgets
        .values()
        .next()
        .map(|entry| entry.key.currency.as_str())
    {
        ensure_currency(&budgets, currency)?;
    }
    validate_income_scope(&budgets)?;
    Ok(budgets)
}

fn validate_income_scope(budgets: &BTreeMap<Key, Budget>) -> Result<(), Box<dyn Error>> {
    let mut format_neutral = HashSet::new();
    let mut format_scoped = HashSet::new();
    for key in budgets.keys().filter(|key| key.basis == "income") {
        let identity = (
            key.period.as_str(),
            key.currency.as_str(),
            key.account.as_str(),
        );
        if key.statement.is_empty() {
            format_neutral.insert(identity);
        } else {
            format_scoped.insert(identity);
        }
    }
    if format_neutral
        .iter()
        .any(|identity| format_scoped.contains(identity))
    {
        return Err(
            "an income budget cannot mix format-neutral and format-scoped rows for one account and month"
                .into(),
        );
    }
    Ok(())
}

fn load(data: &[u8]) -> Result<BTreeMap<Key, Budget>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("budget CSV columns must be {}", HEADERS.join(",")).into());
    }
    let mut budgets = BTreeMap::new();
    let mut currency: Option<String> = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let key = parse_key(KeyInput {
            period: &row[0],
            currency: &row[1],
            basis: &row[2],
            cost_center: &row[3],
            statement: &row[4],
            account: &row[5],
        })
        .map_err(|error| format!("row {row_number}: {error}"))?;
        let amount = cents(&row[6]).map_err(|error| format!("row {row_number}: {error}"))?;
        if amount < 0 {
            return Err(format!("row {row_number}: budget amount must be nonnegative").into());
        }
        if currency
            .as_deref()
            .is_some_and(|value| value != key.currency)
        {
            return Err(format!("row {row_number}: budget file cannot mix currencies").into());
        }
        currency = Some(key.currency.clone());
        if budgets
            .insert(key.clone(), Budget { key, amount })
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate budget entry").into());
        }
    }
    validate_income_scope(&budgets)?;
    Ok(budgets)
}

pub(crate) fn read_report_rows(data: &[u8]) -> Result<Vec<ReportRow>, Box<dyn Error>> {
    Ok(load(data)?
        .into_values()
        .map(|budget| ReportRow {
            period: budget.key.period,
            currency: budget.key.currency,
            basis: budget.key.basis,
            cost_center: budget.key.cost_center,
            statement: budget.key.statement,
            account: budget.key.account,
            amount: budget.amount,
        })
        .collect())
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let kind = headers.iter().position(|field| field == "type");
    let cost_center = headers
        .iter()
        .position(|field| field == "requires_cost_center");
    let function = headers
        .iter()
        .position(|field| field == "income_function_format");
    let nature = headers
        .iter()
        .position(|field| field == "income_nature_format");
    let alternate_function = headers
        .iter()
        .position(|field| field == "alternate_income_function_format");
    let alternate_nature = headers
        .iter()
        .position(|field| field == "alternate_income_nature_format");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let row_number = index + 2;
        let account_code = row[code].trim();
        if account_code.is_empty() {
            return Err(format!("account row {row_number} has no code").into());
        }
        let is_title = kind
            .and_then(|column| row.get(column))
            .is_some_and(|value| value.trim() == "X");
        let requires_cost_center = match cost_center.and_then(|column| row.get(column)) {
            Some("true" | "S") => true,
            Some("false" | "N" | "") | None => false,
            Some(_) => {
                return Err(
                    format!("account row {row_number} has invalid requires_cost_center").into(),
                );
            }
        };
        let text = |index: Option<usize>| {
            index
                .and_then(|column| row.get(column))
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        let account = Account {
            is_title,
            requires_cost_center,
            function: text(function),
            nature: text(nature),
            alternate_function: text(alternate_function),
            alternate_nature: text(alternate_nature),
        };
        if accounts.insert(account_code.to_owned(), account).is_some() {
            return Err(format!("account row {row_number} duplicates {account_code}").into());
        }
    }
    Ok(accounts)
}

pub(crate) fn validate_period(value: &str) -> Result<(), Box<dyn Error>> {
    let Some((year, month)) = value.split_once('-') else {
        return Err("budget period must be YYYY-MM".into());
    };
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || year == "0000"
        || month.len() != 2
        || !month.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&month.parse::<u8>().unwrap_or_default())
    {
        return Err("budget period must be a valid YYYY-MM".into());
    }
    Ok(())
}

fn ensure_currency(budgets: &BTreeMap<Key, Budget>, currency: &str) -> Result<(), Box<dyn Error>> {
    if budgets
        .values()
        .next()
        .is_some_and(|budget| budget.key.currency != currency)
    {
        return Err("budget currency must match the currency already in the file".into());
    }
    Ok(())
}

fn write_budget(budgets: &BTreeMap<Key, Budget>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for budget in budgets.values() {
        writer.write_record([
            budget.key.period.as_str(),
            budget.key.currency.as_str(),
            budget.key.basis.as_str(),
            budget.key.cost_center.as_str(),
            budget.key.statement.as_str(),
            budget.key.account.as_str(),
            &money(budget.amount),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
