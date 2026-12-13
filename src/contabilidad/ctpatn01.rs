use crate::vouchers::column;
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 7] = [
    "rubric_code",
    "description",
    "account_code",
    "created_on",
    "modified_on",
    "created_by",
    "modified_by",
];
type Key = (String, String);

#[derive(Clone)]
pub(crate) struct Item {
    pub(crate) rubric_code: String,
    pub(crate) description: String,
    pub(crate) account_code: String,
    pub(crate) created_on: String,
    pub(crate) modified_on: String,
    pub(crate) created_by: String,
    pub(crate) modified_by: String,
}

type Items = BTreeMap<Key, Item>;

pub(crate) fn load_items(path: &Path) -> Result<Vec<Item>, Box<dyn Error>> {
    Ok(read_items(&fs::read(path)?)?.into_values().collect())
}

pub(crate) fn validate_template(data: &[u8], accounts_data: &[u8]) -> Result<(), Box<dyn Error>> {
    let accounts = load_accounts(accounts_data)?;
    let items = read_items(data)?;
    for item in items.values() {
        validate_item(item, &accounts)?;
    }
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_items(&Items::new(), out)
}

pub fn importar(
    legacy_path: &Path,
    accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let mut reader = csv::Reader::from_path(legacy_path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let code_column = column(&headers, "CN_CCODRUB")?;
    let account_column = column(&headers, "CN_CCTAPAT")?;
    let description_column = column(&headers, "CN_CDESRUB")?;
    let created_on_column = column(&headers, "CN_DFECCRE")?;
    let modified_on_column = column(&headers, "CN_DFECMOD")?;
    let created_by_column = column(&headers, "CN_CUSUCRE")?;
    let modified_by_column = column(&headers, "CN_CUSUMOD")?;
    let mut items = Items::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        match &row[deleted_column] {
            "true" => continue,
            "false" => (),
            _ => return Err(format!("row {}: invalid _deleted value", index + 2).into()),
        }
        let item = Item {
            rubric_code: row[code_column].trim().to_owned(),
            description: row[description_column].trim().to_owned(),
            account_code: row[account_column].trim().to_owned(),
            created_on: row[created_on_column].trim().to_owned(),
            modified_on: row[modified_on_column].trim().to_owned(),
            created_by: row[created_by_column].trim().to_owned(),
            modified_by: row[modified_by_column].trim().to_owned(),
        };
        validate_item(&item, &accounts).map_err(|error| format!("row {}: {error}", index + 2))?;
        let key = (item.rubric_code.clone(), item.account_code.clone());
        if items.insert(key, item.clone()).is_some() {
            return Err(format!(
                "row {}: duplicate equity rubric/account {} / {}",
                index + 2,
                item.rubric_code,
                item.account_code
            )
            .into());
        }
    }
    write_items(&items, out)
}

pub fn agregar(
    path: &Path,
    accounts_path: &Path,
    rubric_code: &str,
    description: &str,
    account_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let mut items = read_items(&fs::read(path)?)?;
    let item = Item {
        rubric_code: rubric_code.trim().to_owned(),
        description: description.trim().to_owned(),
        account_code: account_code.trim().to_owned(),
        created_on: String::new(),
        modified_on: String::new(),
        created_by: String::new(),
        modified_by: String::new(),
    };
    validate_item(&item, &accounts)?;
    let key = (item.rubric_code.clone(), item.account_code.clone());
    if items.insert(key, item).is_some() {
        return Err(format!(
            "equity rubric/account {}/{} already exists",
            rubric_code, account_code
        )
        .into());
    }
    write_items(&items, out)
}

pub fn modificar(
    path: &Path,
    accounts_path: &Path,
    rubric_code: &str,
    old_account_code: &str,
    description: &str,
    new_account_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let mut items = read_items(&fs::read(path)?)?;
    let old_key = (
        rubric_code.trim().to_owned(),
        old_account_code.trim().to_owned(),
    );
    let mut item = items.remove(&old_key).ok_or_else(|| {
        format!(
            "equity rubric/account {}/{} not found",
            old_key.0, old_key.1
        )
    })?;
    item.description = description.trim().to_owned();
    item.account_code = new_account_code.trim().to_owned();
    validate_item(&item, &accounts)?;
    let new_key = (item.rubric_code.clone(), item.account_code.clone());
    if items.contains_key(&new_key) {
        items.insert(old_key, item);
        return Err(format!(
            "equity rubric/account {}/{} already exists",
            rubric_code, new_account_code
        )
        .into());
    }
    items.insert(new_key, item);
    write_items(&items, out)
}

pub fn eliminar(
    path: &Path,
    rubric_code: &str,
    account_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut items = read_items(&fs::read(path)?)?;
    let key = (
        rubric_code.trim().to_owned(),
        account_code.trim().to_owned(),
    );
    if items.remove(&key).is_none() {
        return Err(format!("equity rubric/account {}/{} not found", key.0, key.1).into());
    }
    write_items(&items, out)
}

pub fn consultar(path: &Path, rubric_code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let items = read_items(&fs::read(path)?)?;
    let selected = items
        .values()
        .filter(|item| item.rubric_code == rubric_code.trim())
        .cloned()
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(format!("equity rubric {} not found", rubric_code.trim()).into());
    }
    write_selected(&selected, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let items = read_items(&fs::read(path)?)?;
    let query = query.trim().to_lowercase();
    let selected = items
        .values()
        .filter(|item| {
            query.is_empty()
                || item.rubric_code.to_lowercase().contains(&query)
                || item.description.to_lowercase().contains(&query)
                || item.account_code.to_lowercase().contains(&query)
        })
        .cloned()
        .collect::<Vec<_>>();
    write_selected(&selected, out)
}

struct Account {
    annex_type: String,
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code_column = column(&headers, "code")?;
    let annex_type_column = column(&headers, "annex_type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column {
            match &row[deleted_column] {
                "true" => continue,
                "false" => (),
                value => {
                    return Err(format!("row {}: invalid _deleted value {value}", index + 2).into());
                }
            }
        }
        let code = row[code_column].trim();
        if code.is_empty() {
            return Err(format!("row {}: account code is required", index + 2).into());
        }
        if accounts
            .insert(
                code.to_owned(),
                Account {
                    annex_type: row[annex_type_column].trim().to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("row {}: duplicate account {code}", index + 2).into());
        }
    }
    Ok(accounts)
}

fn validate_item(item: &Item, accounts: &HashMap<String, Account>) -> Result<(), Box<dyn Error>> {
    validate_text(&item.rubric_code, "rubric code", 12)?;
    validate_text(&item.description, "description", 50)?;
    validate_text(&item.account_code, "account code", 8)?;
    let account = accounts
        .get(&item.account_code)
        .ok_or_else(|| format!("unknown chart account {}", item.account_code))?;
    if !item.account_code.starts_with('5') || account.annex_type != "N" {
        return Err(format!(
            "equity account {} must be in element 5 and use annex type N",
            item.account_code
        )
        .into());
    }
    Ok(())
}

fn validate_text(value: &str, label: &str, max: usize) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() || value.chars().count() > max || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{label} must contain 1 to {max} characters without control characters"
        )
        .into());
    }
    Ok(())
}

fn read_items(data: &[u8]) -> Result<Items, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("equity item columns must be rubric_code,description,account_code".into());
    }
    let mut items = Items::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let item = Item {
            rubric_code: row[0].trim().to_owned(),
            description: row[1].trim().to_owned(),
            account_code: row[2].trim().to_owned(),
            created_on: row[3].to_owned(),
            modified_on: row[4].to_owned(),
            created_by: row[5].to_owned(),
            modified_by: row[6].to_owned(),
        };
        validate_text(&item.rubric_code, "rubric code", 12)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(&item.description, "description", 50)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(&item.account_code, "account code", 8)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let key = (item.rubric_code.clone(), item.account_code.clone());
        if items.insert(key, item.clone()).is_some() {
            return Err(format!(
                "row {row_number}: duplicate equity rubric/account {} / {}",
                item.rubric_code, item.account_code
            )
            .into());
        }
    }
    Ok(items)
}

fn write_items(items: &Items, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for item in items.values() {
        writer.write_record([
            item.rubric_code.as_str(),
            item.description.as_str(),
            item.account_code.as_str(),
            item.created_on.as_str(),
            item.modified_on.as_str(),
            item.created_by.as_str(),
            item.modified_by.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn write_selected(items: &[Item], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for item in items {
        writer.write_record([
            item.rubric_code.as_str(),
            item.description.as_str(),
            item.account_code.as_str(),
            item.created_on.as_str(),
            item.modified_on.as_str(),
            item.created_by.as_str(),
            item.modified_by.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
