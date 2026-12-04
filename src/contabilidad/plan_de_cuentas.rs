use crate::vouchers::{column, deleted};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

pub fn import_accounts(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "PCUENTA")?;
    let name = column(&headers, "PDESCRI")?;
    let kind = column(&headers, "PVTIPCTA")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut seen = HashSet::new();
    for header in &headers {
        if header.is_empty() || !seen.insert(header) {
            return Err("empty or duplicate legacy column".into());
        }
    }
    let extra: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(i, _)| ![code, name, kind, is_deleted].contains(i))
        .collect();
    let mut output_headers = vec!["code".to_owned(), "name".to_owned(), "type".to_owned()];
    output_headers.extend(extra.iter().map(|(_, name)| format!("legacy_{name}")));
    let mut writer = csv::Writer::from_writer(out);
    let mut codes = HashSet::new();
    writer.write_record(output_headers)?;
    for row in reader.records() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        let mut fields = vec![&row[code], &row[name], &row[kind]];
        fields.extend(extra.iter().map(|(i, _)| &row[*i]));
        writer.write_record(fields)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut codes = HashSet::new();
    let mut accounts = Vec::new();
    let query = query.to_lowercase();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        if query.is_empty()
            || row[code].to_lowercase().contains(&query)
            || row[name].to_lowercase().contains(&query)
        {
            accounts.push((row[code].to_owned(), row[name].to_owned()));
        }
    }
    accounts.sort();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in accounts {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    account: &str,
    description: &str,
    kind: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if account.is_empty() || account.len() > 8 || !account.bytes().all(|b| b.is_ascii_digit()) {
        return Err("account code must contain one to eight digits".into());
    }
    if description.trim().is_empty() {
        return Err("account name is required".into());
    }
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "X") {
        return Err("invalid account type".into());
    }
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let typ = column(&headers, "type")?;
    let mut rows = Vec::new();
    let mut codes = HashSet::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        rows.push(row);
    }
    if codes.contains(account) {
        return Err(format!("duplicate account {account}").into());
    }
    let mut new_row = vec![""; headers.len()];
    new_row[code] = account;
    new_row[name] = description;
    new_row[typ] = kind;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.write_record(new_row)?;
    writer.flush()?;
    Ok(())
}

pub fn modificar(
    path: &Path,
    journal: &Path,
    account: &str,
    description: &str,
    kind: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if description.trim().is_empty() {
        return Err("account name is required".into());
    }
    if !matches!(kind, "A" | "P" | "G" | "V" | "O" | "X") {
        return Err("invalid account type".into());
    }
    if kind == "X" && referenced(journal, account)? {
        return Err("referenced account cannot become a title".into());
    }
    change(path, account, Some((description, kind)), out)
}

pub fn eliminar(
    path: &Path,
    journal: &Path,
    account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if referenced(journal, account)? {
        return Err("referenced account cannot be deleted".into());
    }
    change(path, account, None, out)
}

fn referenced(path: &Path, account: &str) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let index = column(reader.headers()?, "account")?;
    let mut found = false;
    for row in reader.records() {
        let row = row?;
        found |= &row[index] == account;
    }
    Ok(found)
}

fn change(
    path: &Path,
    account: &str,
    replacement: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let mut codes = HashSet::new();
    let mut found = false;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if !codes.insert(row[code].to_owned()) {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
        if &row[code] == account {
            found = true;
            if let Some((new_name, new_kind)) = replacement {
                let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
                fields[name] = new_name.to_owned();
                fields[kind] = new_kind.to_owned();
                rows.push(csv::StringRecord::from(fields));
            }
        } else {
            rows.push(row);
        }
    }
    if !found {
        return Err(format!("unknown account {account}").into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}
