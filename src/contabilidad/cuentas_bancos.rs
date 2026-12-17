use crate::{
    contabilidad::plan_de_cuentas,
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 9] = [
    "code",
    "description",
    "bank_name",
    "account_number",
    "currency",
    "financial_entity",
    "report_account_type",
    "report_order",
    "ledger_account",
];

const LEGACY_FIELDS: [(&str, &str); 6] = [
    ("CT_CNUMCTA", "code"),
    ("CT_CDESCTA", "description"),
    ("CT_CCODMON", "currency"),
    ("CT_CENTFIN", "financial_entity"),
    ("CT_CTIPCTA", "report_account_type"),
    ("CT_CCUENTA", "ledger_account"),
];

#[derive(Clone)]
struct BankAccount {
    values: [String; 9],
    legacy: Vec<String>,
}

struct BankAccounts {
    legacy_headers: Vec<String>,
    rows: BTreeMap<String, BankAccount>,
}

pub(crate) struct BankAccountDetails {
    pub(crate) code: String,
    pub(crate) description: String,
    pub(crate) bank_name: String,
    pub(crate) account_number: String,
    pub(crate) currency: String,
    pub(crate) financial_entity: String,
    pub(crate) ledger_account: String,
    pub(crate) status: String,
}

pub(crate) struct BankAccountEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

fn parse(data: &[u8]) -> Result<BankAccounts, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().take(HEADERS.len()).ne(HEADERS) {
        return Err("bank account CSV must start with code,description,bank_name,account_number,currency,financial_entity,report_account_type,report_order,ledger_account".into());
    }
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("bank account CSV has empty or duplicate columns".into());
    }
    let legacy_headers: Vec<_> = headers
        .iter()
        .skip(HEADERS.len())
        .map(str::to_owned)
        .collect();
    if legacy_headers
        .iter()
        .any(|header| !header.starts_with("legacy_"))
    {
        return Err("extra bank account columns must use the legacy_ prefix".into());
    }

    let mut rows = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let values: [String; 9] = std::array::from_fn(|column| record[column].to_owned());
        let code = values[0].clone();
        validate_code(&code).map_err(|error| format!("row {}: {error}", index + 2))?;
        let legacy = record
            .iter()
            .skip(HEADERS.len())
            .map(str::to_owned)
            .collect();
        if rows
            .insert(code.clone(), BankAccount { values, legacy })
            .is_some()
        {
            return Err(format!("duplicate bank account {code}").into());
        }
    }
    Ok(BankAccounts {
        legacy_headers,
        rows,
    })
}

pub(crate) fn validate_csv(data: &[u8]) -> Result<(), Box<dyn Error>> {
    parse(data).map(|_| ())
}

fn read(path: &Path) -> Result<BankAccounts, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

pub(crate) fn load_currencies(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let accounts = read(path)?;
    Ok(accounts
        .rows
        .into_iter()
        .map(|(code, account)| (code, account.values[4].clone()))
        .collect())
}

pub(crate) fn load_report_accounts(path: &Path) -> Result<Vec<BankAccountDetails>, Box<dyn Error>> {
    load_report_accounts_from_data(&fs::read(path)?)
}

pub(crate) fn load_report_accounts_from_data(
    data: &[u8],
) -> Result<Vec<BankAccountDetails>, Box<dyn Error>> {
    let accounts = parse(data)?;
    let status_index = accounts
        .legacy_headers
        .iter()
        .position(|header| header == "legacy_CT_CESTADO");
    Ok(accounts
        .rows
        .into_values()
        .map(|account| BankAccountDetails {
            code: account.values[0].clone(),
            description: account.values[1].clone(),
            bank_name: account.values[2].clone(),
            account_number: account.values[3].clone(),
            currency: account.values[4].clone(),
            financial_entity: account.values[5].clone(),
            ledger_account: account.values[8].clone(),
            status: status_index
                .and_then(|index| account.legacy.get(index))
                .cloned()
                .unwrap_or_default(),
        })
        .collect())
}

pub(crate) fn ledger_account(
    path: &Path,
    code: &str,
) -> Result<Option<(String, String)>, Box<dyn Error>> {
    Ok(read(path)?
        .rows
        .remove(code)
        .map(|account| (account.values[8].clone(), account.values[4].clone())))
}

pub(crate) fn load_by_ledger_account(
    path: &Path,
) -> Result<BTreeMap<String, Vec<(String, String)>>, Box<dyn Error>> {
    let accounts = read(path)?;
    let mut by_ledger_account: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for (code, account) in accounts.rows {
        let ledger_account = account.values[8].clone();
        if ledger_account.is_empty() {
            continue;
        }
        let currency = account.values[4].clone();
        by_ledger_account
            .entry(ledger_account)
            .or_default()
            .push((code, currency));
    }
    Ok(by_ledger_account)
}

fn validate_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("bank account code must contain one to eight letters or digits".into());
    }
    Ok(())
}

fn validate_new(values: &[String; 9], chart_path: &Path) -> Result<(), Box<dyn Error>> {
    validate_code(&values[0])?;
    for (label, value) in [
        ("description", values[1].as_str()),
        ("bank name", values[2].as_str()),
        ("bank account number", values[3].as_str()),
        ("financial entity", values[5].as_str()),
        ("report account type", values[6].as_str()),
        ("ledger account", values[8].as_str()),
    ] {
        if value.trim().is_empty() {
            return Err(format!("{label} is required").into());
        }
    }
    if !matches!(values[4].as_str(), "MN" | "US") {
        return Err("bank account currency must be MN or US".into());
    }
    let chart = plan_de_cuentas::load_account_settings(&fs::read(chart_path)?)?;
    let ledger = chart
        .get(&values[8])
        .ok_or_else(|| format!("unknown ledger account {}", values[8]))?;
    if ledger.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(format!("ledger account {} is a title account", values[8]).into());
    }
    Ok(())
}

fn write(accounts: BankAccounts, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut headers: Vec<_> = HEADERS.iter().map(|header| (*header).to_owned()).collect();
    headers.extend(accounts.legacy_headers.clone());
    writer.write_record(headers)?;
    for account in accounts.rows.into_values() {
        let mut row = account.values.to_vec();
        row.extend(account.legacy);
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(
        BankAccounts {
            legacy_headers: Vec::new(),
            rows: BTreeMap::new(),
        },
        out,
    )
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let mapped: Vec<_> = LEGACY_FIELDS
        .iter()
        .map(|(legacy, _)| column(&headers, legacy))
        .collect::<Result<_, _>>()?;
    let mapped_set: HashSet<_> = mapped.iter().copied().collect();
    let extra: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != is_deleted && !mapped_set.contains(index))
        .collect();
    let legacy_headers: Vec<_> = extra
        .iter()
        .map(|(_, header)| format!("legacy_{header}"))
        .collect();
    let mut rows = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[is_deleted])? {
            continue;
        }
        let mut values: [String; 9] = std::array::from_fn(|_| String::new());
        for (legacy_index, (_, native)) in LEGACY_FIELDS.iter().enumerate() {
            let native_index = HEADERS.iter().position(|header| header == native).unwrap();
            values[native_index] = record[mapped[legacy_index]].to_owned();
        }
        let code = values[0].clone();
        validate_code(&code).map_err(|error| format!("row {}: {error}", index + 2))?;
        let legacy = extra
            .iter()
            .map(|(index, _)| record[*index].to_owned())
            .collect();
        if rows
            .insert(code.clone(), BankAccount { values, legacy })
            .is_some()
        {
            return Err(format!("duplicate bank account {code}").into());
        }
    }
    write(
        BankAccounts {
            legacy_headers,
            rows,
        },
        out,
    )
}

pub(crate) fn aplicar_equivalencias(
    bank_accounts_path: &Path,
    updates: &[BankAccountEquivalenceUpdate],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(bank_accounts_path)?;
    for update in updates {
        if update.field != "ledger_account" {
            return Err(format!(
                "row {}: unsupported bank account field {}",
                update.line, update.field
            )
            .into());
        }
        let account = accounts.rows.get_mut(&update.record_key).ok_or_else(|| {
            format!(
                "row {}: bank account {} not found",
                update.line, update.record_key
            )
        })?;
        if account.values[8] != update.source_account {
            return Err(format!(
                "row {}: source_account does not match bank account {} ledger_account",
                update.line, update.record_key
            )
            .into());
        }
        account.values[8] = update.target_account.clone();
    }
    write(accounts, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let accounts = read(path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    let mut headers: Vec<_> = HEADERS.iter().map(|header| (*header).to_owned()).collect();
    headers.extend(accounts.legacy_headers);
    writer.write_record(headers)?;
    for account in accounts.rows.into_values() {
        if query.is_empty()
            || account
                .values
                .iter()
                .any(|value| value.to_lowercase().contains(&query))
        {
            let mut row = account.values.to_vec();
            row.extend(account.legacy);
            writer.write_record(row)?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    chart_path: &Path,
    code: &str,
    description: &str,
    bank_name: &str,
    account_number: &str,
    currency: &str,
    financial_entity: &str,
    report_account_type: &str,
    report_order: &str,
    ledger_account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(path)?;
    if accounts.rows.contains_key(code) {
        return Err(format!("duplicate bank account {code}").into());
    }
    let report_order = if report_order == "-" {
        ""
    } else {
        report_order
    };
    let values = [
        code,
        description,
        bank_name,
        account_number,
        currency,
        financial_entity,
        report_account_type,
        report_order,
        ledger_account,
    ]
    .map(str::to_owned);
    validate_new(&values, chart_path)?;
    let legacy = vec![String::new(); accounts.legacy_headers.len()];
    accounts
        .rows
        .insert(code.to_owned(), BankAccount { values, legacy });
    write(accounts, out)
}

pub fn modificar(
    path: &Path,
    chart_path: &Path,
    code: &str,
    description: &str,
    bank_name: &str,
    account_number: &str,
    currency: &str,
    financial_entity: &str,
    report_account_type: &str,
    report_order: &str,
    ledger_account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(path)?;
    let current = accounts
        .rows
        .get_mut(code)
        .ok_or("bank account not found")?;
    let report_order = if report_order == "-" {
        ""
    } else {
        report_order
    };
    let values = [
        code,
        description,
        bank_name,
        account_number,
        currency,
        financial_entity,
        report_account_type,
        report_order,
        ledger_account,
    ]
    .map(str::to_owned);
    validate_new(&values, chart_path)?;
    current.values = values;
    write(accounts, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(path)?;
    if accounts.rows.remove(code).is_none() {
        return Err("bank account not found".into());
    }
    write(accounts, out)
}
