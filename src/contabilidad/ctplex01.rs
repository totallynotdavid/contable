use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 3] = ["code", "description", "account_type"];

#[derive(Clone)]
pub(crate) struct ExternalAccount {
    pub(crate) description: String,
    pub(crate) account_type: String,
}

pub(crate) type Accounts = BTreeMap<String, ExternalAccount>;

pub(crate) fn load_file(path: &Path) -> Result<Accounts, Box<dyn Error>> {
    load(&fs::read(path)?)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_accounts(&Accounts::new(), out)
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let deleted_column = column(&headers, "_deleted")?;
    let code = column(&headers, "EX_CUENTA")?;
    let description = column(&headers, "EX_DESCRI")?;
    let account_type = column(&headers, "EX_VTIPCTA")?;
    let mut accounts = Accounts::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: legacy row has the wrong number of columns").into(),
            );
        }
        if deleted(&row[deleted_column])? {
            continue;
        }
        let code = row[code].trim_end().to_owned();
        let description = row[description].trim_end().to_owned();
        let account_type = row[account_type].trim_end().to_owned();
        validate(&code, &description, &account_type)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if accounts
            .insert(
                code.clone(),
                ExternalAccount {
                    description,
                    account_type,
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate external account {code}").into());
        }
    }

    write_accounts(&accounts, out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let accounts = load_file(path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, account) in accounts {
        if query.is_empty()
            || code.to_lowercase().contains(&query)
            || account.description.to_lowercase().contains(&query)
            || account.account_type.to_lowercase().contains(&query)
        {
            writer.write_record([code, account.description, account.account_type])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let accounts = load_file(path)?;
    let account = accounts
        .get(code)
        .ok_or_else(|| format!("unknown external account {code}"))?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([code, &account.description, &account.account_type])?;
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    code: &str,
    description: &str,
    account_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, description, account_type)?;
    let mut accounts = load_file(path)?;
    if accounts.contains_key(code) {
        return Err(format!("duplicate external account {code}").into());
    }
    accounts.insert(
        code.to_owned(),
        ExternalAccount {
            description: description.to_owned(),
            account_type: account_type.to_owned(),
        },
    );
    write_accounts(&accounts, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    description: &str,
    account_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(code, description, account_type)?;
    let mut accounts = load_file(path)?;
    let account = accounts
        .get_mut(code)
        .ok_or_else(|| format!("unknown external account {code}"))?;
    account.description = description.to_owned();
    account.account_type = account_type.to_owned();
    write_accounts(&accounts, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut accounts = load_file(path)?;
    if accounts.remove(code).is_none() {
        return Err(format!("unknown external account {code}").into());
    }
    write_accounts(&accounts, out)
}

fn load(data: &[u8]) -> Result<Accounts, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err("external account columns must be code,description,account_type".into());
    }
    let mut accounts = Accounts::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != HEADERS.len() {
            return Err(format!(
                "row {row_number}: external account has the wrong number of columns"
            )
            .into());
        }
        validate(&row[0], &row[1], &row[2])
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if accounts
            .insert(
                row[0].to_owned(),
                ExternalAccount {
                    description: row[1].to_owned(),
                    account_type: row[2].to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate external account {}", &row[0]).into());
        }
    }
    Ok(accounts)
}

fn validate(code: &str, description: &str, account_type: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.trim() != code || code.chars().count() > 12 {
        return Err(
            "external account code must contain 1 to 12 characters without surrounding whitespace"
                .into(),
        );
    }
    if description.chars().count() > 50 {
        return Err("external account description must contain at most 50 characters".into());
    }
    if account_type.chars().count() > 1 {
        return Err("external account type must contain at most one character".into());
    }
    Ok(())
}

fn write_accounts(accounts: &Accounts, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, account) in accounts {
        writer.write_record([code, &account.description, &account.account_type])?;
    }
    writer.flush()?;
    Ok(())
}
