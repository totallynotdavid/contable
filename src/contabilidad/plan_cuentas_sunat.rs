use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub mod previo;

const HEADERS: [&str; 3] = ["code", "name", "indicator"];
const ASSIGNMENT_HEADERS: [&str; 2] = ["company_account", "sunat_account"];
const ASSIGNMENT_REPORT_HEADERS: [&str; 4] = [
    "company_account",
    "company_name",
    "sunat_account",
    "sunat_name",
];

#[derive(Clone, Debug, Eq, PartialEq)]
struct Assignment {
    company_account: String,
    sunat_account: String,
}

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

pub fn inicializar_asignaciones(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ASSIGNMENT_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn asignar(
    company_accounts: &Path,
    sunat_accounts: &Path,
    assignments: &Path,
    company_code: &str,
    sunat_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let company_names = read_company_accounts(company_accounts)?;
    let sunat_names = read(sunat_accounts)?
        .into_iter()
        .map(|account| (account.code, account.name))
        .collect::<HashMap<_, _>>();
    let company_code = company_code.trim();
    let sunat_code = sunat_code.trim();
    if !company_names.contains_key(company_code) {
        return Err(format!("company account {company_code} not found").into());
    }
    if !sunat_names.contains_key(sunat_code) {
        return Err(format!("SUNAT account {sunat_code} not found").into());
    }

    let mut rows = read_assignments(assignments)?;
    if let Some(existing) = rows
        .iter_mut()
        .find(|row| row.company_account == company_code)
    {
        existing.sunat_account = sunat_code.to_owned();
    } else {
        rows.push(Assignment {
            company_account: company_code.to_owned(),
            sunat_account: sunat_code.to_owned(),
        });
    }
    validate_assignment_references(&rows, &company_names, &sunat_names)?;
    write_assignments(&rows, out)
}

pub fn listar_asignaciones(
    company_accounts: &Path,
    sunat_accounts: &Path,
    assignments: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let company_names = read_company_accounts(company_accounts)?;
    let sunat_names = read(sunat_accounts)?
        .into_iter()
        .map(|account| (account.code, account.name))
        .collect::<HashMap<_, _>>();
    let rows = read_assignments(assignments)?;
    validate_assignment_references(&rows, &company_names, &sunat_names)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ASSIGNMENT_REPORT_HEADERS)?;
    for row in rows {
        writer.write_record([
            row.company_account.as_str(),
            company_names[&row.company_account].as_str(),
            row.sunat_account.as_str(),
            sunat_names[&row.sunat_account].as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn desasignar(
    assignments: &Path,
    company_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_assignments(assignments)?;
    let Some(index) = rows
        .iter()
        .position(|row| row.company_account == company_code.trim())
    else {
        return Err(format!(
            "company account {} has no SUNAT assignment",
            company_code.trim()
        )
        .into());
    };
    rows.remove(index);
    write_assignments(&rows, out)
}

fn read_company_accounts(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = crate::vouchers::column(&headers, "code")?;
    let name = crate::vouchers::column(&headers, "name")?;
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("company account CSV has empty or duplicate columns".into());
    }

    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("company account row {row_number}: wrong number of columns").into(),
            );
        }
        let account_code = row[code].trim();
        let account_name = row[name].trim();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(
                format!("company account row {row_number}: code and name are required").into(),
            );
        }
        if accounts
            .insert(account_code.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(
                format!("company account row {row_number}: duplicate code {account_code}").into(),
            );
        }
    }
    Ok(accounts)
}

fn read_assignments(path: &Path) -> Result<Vec<Assignment>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(ASSIGNMENT_HEADERS) {
        return Err(format!(
            "assignment columns must be {}",
            ASSIGNMENT_HEADERS.join(",")
        )
        .into());
    }

    let mut rows = Vec::new();
    let mut company_accounts = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != ASSIGNMENT_HEADERS.len() {
            return Err(format!("assignment row {row_number}: expected two fields").into());
        }
        let assignment = Assignment {
            company_account: row[0].to_owned(),
            sunat_account: row[1].to_owned(),
        };
        if assignment.company_account.is_empty() || assignment.sunat_account.is_empty() {
            return Err(
                format!("assignment row {row_number}: both account codes are required").into(),
            );
        }
        if !company_accounts.insert(assignment.company_account.clone()) {
            return Err(format!(
                "assignment row {row_number}: duplicate company account {}",
                assignment.company_account
            )
            .into());
        }
        rows.push(assignment);
    }
    Ok(rows)
}

fn validate_assignment_references(
    rows: &[Assignment],
    company_names: &HashMap<String, String>,
    sunat_names: &HashMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for row in rows {
        if !company_names.contains_key(&row.company_account) {
            return Err(format!("company account {} not found", row.company_account).into());
        }
        if !sunat_names.contains_key(&row.sunat_account) {
            return Err(format!("SUNAT account {} not found", row.sunat_account).into());
        }
    }
    Ok(())
}

fn write_assignments(rows: &[Assignment], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ASSIGNMENT_HEADERS)?;
    for row in rows {
        writer.write_record([row.company_account.as_str(), row.sunat_account.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}
