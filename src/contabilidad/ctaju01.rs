use crate::{
    contabilidad::{comprobantes::valid_date, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::OffsetDateTime;

const HEADERS: [&str; 5] = [
    "account_type",
    "account_to_adjust",
    "adjustment_account",
    "created_on",
    "created_by",
];
const ENTRY_HEADERS: [&str; 3] = ["account_type", "account_to_adjust", "adjustment_account"];

#[derive(Clone)]
struct AccountAdjustment {
    account_type: String,
    account_to_adjust: String,
    adjustment_account: String,
    created_on: String,
    created_by: String,
}

type AccountAdjustments = BTreeMap<(String, String), AccountAdjustment>;

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&AccountAdjustments::new(), out)
}

pub fn importar(
    legacy_path: &Path,
    accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts = load_accounts(accounts_path)?;
    let mut reader = csv::Reader::from_path(legacy_path)?;
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let account_to_adjust = column(&headers, "AJ_CTAAJU")?;
    let adjustment_account = column(&headers, "AJ_CTAAST")?;
    let created_on = column(&headers, "AJ_FECREG")?;
    let created_by = column(&headers, "AJ_USER")?;
    let account_type = column(&headers, "AJ_TIPCTA")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut entries = AccountAdjustments::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!(
                "row {row_number}: adjustment row has the wrong number of columns"
            )
            .into());
        }
        if let Some(column) = deleted_column {
            if deleted(&record[column])? {
                continue;
            }
        }
        let entry = AccountAdjustment {
            account_type: record[account_type].trim().to_owned(),
            account_to_adjust: record[account_to_adjust].trim().to_owned(),
            adjustment_account: record[adjustment_account].trim().to_owned(),
            created_on: legacy_date(&record[created_on])
                .map_err(|error| format!("row {row_number}: {error}"))?,
            created_by: record[created_by].trim().to_owned(),
        };
        validate_entry(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_accounts(&entry, &accounts)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let key = entry.key();
        if entries.insert(key, entry).is_some() {
            return Err(format!("row {row_number}: duplicate adjustment account key").into());
        }
    }
    write_entries(&entries, out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&parse_entries(&fs::read(path)?)?, out)
}

pub fn consultar(
    path: &Path,
    account_type: &str,
    account_to_adjust: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let entries = parse_entries(&fs::read(path)?)?;
    let key = checked_key(account_type, account_to_adjust)?;
    let entry = entries.get(&key).ok_or_else(|| {
        format!("adjustment account {account_type}/{account_to_adjust} not found")
    })?;
    write_entries(&AccountAdjustments::from([(key, entry.clone())]), out)
}

pub fn agregar(
    path: &Path,
    accounts_path: &Path,
    entry_path: &Path,
    audit_user: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let mut entry = read_entry(entry_path)?;
    stamp_audit(&mut entry, audit_user)?;
    validate_accounts(&entry, &load_accounts(accounts_path)?)?;
    let key = entry.key();
    if entries.contains_key(&key) {
        return Err(format!("adjustment account {}/{} already exists", key.0, key.1).into());
    }
    entries.insert(key, entry);
    write_entries(&entries, out)
}

pub fn modificar(
    path: &Path,
    accounts_path: &Path,
    account_type: &str,
    account_to_adjust: &str,
    entry_path: &Path,
    audit_user: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let old_key = checked_key(account_type, account_to_adjust)?;
    if !entries.contains_key(&old_key) {
        return Err(
            format!("adjustment account {account_type}/{account_to_adjust} not found").into(),
        );
    }
    let mut entry = read_entry(entry_path)?;
    stamp_audit(&mut entry, audit_user)?;
    validate_accounts(&entry, &load_accounts(accounts_path)?)?;
    let new_key = entry.key();
    if new_key != old_key && entries.contains_key(&new_key) {
        return Err(format!(
            "adjustment account {}/{} already exists",
            new_key.0, new_key.1
        )
        .into());
    }
    entries.remove(&old_key);
    entries.insert(new_key, entry);
    write_entries(&entries, out)
}

pub fn eliminar(
    path: &Path,
    account_type: &str,
    account_to_adjust: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let key = checked_key(account_type, account_to_adjust)?;
    if entries.remove(&key).is_none() {
        return Err(
            format!("adjustment account {account_type}/{account_to_adjust} not found").into(),
        );
    }
    write_entries(&entries, out)
}

impl AccountAdjustment {
    fn key(&self) -> (String, String) {
        (self.account_type.clone(), self.account_to_adjust.clone())
    }
}

pub(crate) fn checked_key(
    account_type: &str,
    account_to_adjust: &str,
) -> Result<(String, String), Box<dyn Error>> {
    let account_type = account_type.trim();
    let account_to_adjust = account_to_adjust.trim();
    if !matches!(account_type, "B" | "N" | "F") {
        return Err("account type must be B, N, or F".into());
    }
    if !valid_account_code(account_to_adjust) {
        return Err("account to adjust must contain one to eight digits".into());
    }
    Ok((account_type.to_owned(), account_to_adjust.to_owned()))
}

fn read_entry(path: &Path) -> Result<AccountAdjustment, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(ENTRY_HEADERS) {
        return Err(format!(
            "adjustment entry columns must be {}",
            ENTRY_HEADERS.join(",")
        )
        .into());
    }
    let mut records = reader.records();
    let record = records
        .next()
        .ok_or("adjustment entry must contain exactly one row")??;
    if record.len() != ENTRY_HEADERS.len() || records.next().is_some() {
        return Err("adjustment entry must contain exactly one row".into());
    }
    let entry = AccountAdjustment {
        account_type: record[0].trim().to_owned(),
        account_to_adjust: record[1].trim().to_owned(),
        adjustment_account: record[2].trim().to_owned(),
        created_on: String::new(),
        created_by: String::new(),
    };
    validate_entry(&entry)?;
    Ok(entry)
}

fn stamp_audit(entry: &mut AccountAdjustment, audit_user: &str) -> Result<(), Box<dyn Error>> {
    let audit_user = audit_user.trim();
    if audit_user.is_empty()
        || audit_user.len() > 10
        || !audit_user.is_ascii()
        || audit_user.chars().any(char::is_control)
    {
        return Err("audit user must contain one to ten ASCII bytes".into());
    }
    entry.created_on = OffsetDateTime::now_local()?.date().to_string();
    entry.created_by = audit_user.to_owned();
    Ok(())
}

fn parse_entries(data: &[u8]) -> Result<AccountAdjustments, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("adjustment columns must be {}", HEADERS.join(",")).into());
    }
    let mut entries = AccountAdjustments::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != HEADERS.len() {
            return Err(format!("row {row_number}: expected five adjustment fields").into());
        }
        let entry = AccountAdjustment {
            account_type: record[0].trim().to_owned(),
            account_to_adjust: record[1].trim().to_owned(),
            adjustment_account: record[2].trim().to_owned(),
            created_on: record[3].trim().to_owned(),
            created_by: record[4].trim().to_owned(),
        };
        validate_entry(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        if entries.insert(entry.key(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate adjustment account key").into());
        }
    }
    Ok(entries)
}

fn validate_entry(entry: &AccountAdjustment) -> Result<(), Box<dyn Error>> {
    checked_key(&entry.account_type, &entry.account_to_adjust)?;
    if !valid_account_code(&entry.adjustment_account) {
        return Err("adjustment account must contain one to eight digits".into());
    }
    if !entry.created_on.is_empty() && !valid_date(&entry.created_on) {
        return Err("created_on must be YYYY-MM-DD".into());
    }
    if entry.created_by.len() > 10
        || !entry.created_by.is_ascii()
        || entry.created_by.chars().any(char::is_control)
    {
        return Err("created_by must contain at most ten ASCII bytes".into());
    }
    Ok(())
}

fn validate_accounts(
    entry: &AccountAdjustment,
    accounts: &HashMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for account in [&entry.account_to_adjust, &entry.adjustment_account] {
        if !accounts.contains_key(account) {
            return Err(format!("account {account} is not in the active chart").into());
        }
    }
    Ok(())
}

pub(crate) fn load_mappings(
    path: &Path,
) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    Ok(parse_entries(&fs::read(path)?)?
        .into_iter()
        .map(|(key, entry)| (key, entry.adjustment_account))
        .collect())
}

fn load_accounts(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    plan_de_cuentas::load_active_account_names(&fs::read(path)?)
}

fn valid_account_code(account: &str) -> bool {
    !account.is_empty() && account.len() <= 8 && account.bytes().all(|byte| byte.is_ascii_digit())
}

fn legacy_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() == 10 && valid_date(value) {
        return Ok(value.to_owned());
    }
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("legacy registration date must contain YYYYMMDD".into());
    }
    let date = format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..]);
    if !valid_date(&date) {
        return Err("invalid legacy registration date".into());
    }
    Ok(date)
}

fn write_entries(entries: &AccountAdjustments, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for entry in entries.values() {
        writer.write_record([
            &entry.account_type,
            &entry.account_to_adjust,
            &entry.adjustment_account,
            &entry.created_on,
            &entry.created_by,
        ])?;
    }
    writer.flush()?;
    Ok(())
}
