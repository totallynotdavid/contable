use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 3] = ["code", "name", "indicator"];

#[derive(Clone, Debug, Eq, PartialEq)]
struct Account {
    code: String,
    name: String,
    indicator: String,
}

fn validate(account: &Account) -> Result<(), Box<dyn Error>> {
    if !(2..=4).contains(&account.code.len())
        || !account.code.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("SUNAT account code must contain two to four digits".into());
    }
    if account.name.trim().is_empty() || account.name.contains(['\n', '\r']) {
        return Err("SUNAT account name must be a non-empty single line".into());
    }
    if !matches!(account.indicator.as_str(), "1" | "2" | "3") {
        return Err("SUNAT account indicator must be 1, 2, or 3".into());
    }
    Ok(())
}

fn parse(data: &[u8]) -> Result<Vec<Account>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("SUNAT account columns must be {}", HEADERS.join(",")).into());
    }

    let mut accounts = Vec::new();
    let mut codes = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != HEADERS.len() {
            return Err(format!("row {row_number}: expected three fields").into());
        }
        let account = Account {
            code: row[0].to_owned(),
            name: row[1].to_owned(),
            indicator: row[2].to_owned(),
        };
        validate(&account).map_err(|error| format!("row {row_number}: {error}"))?;
        if !codes.insert(account.code.clone()) {
            return Err(
                format!("row {row_number}: duplicate SUNAT account {}", account.code).into(),
            );
        }
        accounts.push(account);
    }
    Ok(accounts)
}

fn read(path: &Path) -> Result<Vec<Account>, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

fn write(accounts: &[Account], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for account in accounts {
        writer.write_record([&account.code, &account.name, &account.indicator])?;
    }
    writer.flush()?;
    Ok(())
}

fn account(code: &str, name: &str, indicator: &str) -> Result<Account, Box<dyn Error>> {
    let account = Account {
        code: code.to_owned(),
        name: name.to_owned(),
        indicator: indicator.to_owned(),
    };
    validate(&account)?;
    Ok(account)
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&read(path)?, out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&read(path)?, out)
}

pub fn ordenar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(path)?;
    accounts.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.code.cmp(&right.code))
    });
    write(&accounts, out)
}

pub fn buscar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Err("search text is required".into());
    }
    let accounts = read(path)?;
    let matches: Vec<_> = accounts
        .into_iter()
        .filter(|account| {
            account.code.to_lowercase().contains(&query)
                || account.name.to_lowercase().contains(&query)
        })
        .collect();
    write(&matches, out)
}

pub fn consultar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let accounts = read(path)?;
    let matches: Vec<_> = accounts
        .into_iter()
        .filter(|account| account.code == code)
        .collect();
    if matches.is_empty() {
        return Err(format!("SUNAT account {code} not found").into());
    }
    write(&matches, out)
}

pub fn agregar(
    path: &Path,
    code: &str,
    name: &str,
    indicator: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let new_account = account(code, name, indicator)?;
    let mut accounts = read(path)?;
    if accounts
        .iter()
        .any(|account| account.code == new_account.code)
    {
        return Err(format!("duplicate SUNAT account {}", new_account.code).into());
    }
    accounts.push(new_account);
    write(&accounts, out)
}

pub fn modificar(
    path: &Path,
    old_code: &str,
    code: &str,
    name: &str,
    indicator: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let updated = account(code, name, indicator)?;
    let mut accounts = read(path)?;
    let Some(index) = accounts.iter().position(|account| account.code == old_code) else {
        return Err(format!("SUNAT account {old_code} not found").into());
    };
    if code != old_code && accounts.iter().any(|account| account.code == code) {
        return Err(format!("duplicate SUNAT account {code}").into());
    }
    accounts[index] = updated;
    write(&accounts, out)
}

pub fn eliminar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut accounts = read(path)?;
    let Some(index) = accounts.iter().position(|account| account.code == code) else {
        return Err(format!("SUNAT account {code} not found").into());
    };
    accounts.remove(index);
    write(&accounts, out)
}
