use crate::{
    contabilidad::{centros_costo, plan_de_cuentas},
    vouchers::column,
};
use std::{error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 4] = ["cost_center", "debit_account", "credit_account", "factor"];

#[derive(Clone)]
struct Transferencia {
    cost_center: String,
    debit_account: String,
    credit_account: String,
    factor: u8,
}

fn parse(data: &[u8]) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err(
            "transfer table CSV columns must be cost_center,debit_account,credit_account,factor"
                .into(),
        );
    }
    let columns: Vec<_> = HEADERS
        .iter()
        .map(|header| column(&headers, header))
        .collect::<Result<_, _>>()?;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = Transferencia {
            cost_center: record[columns[0]].to_owned(),
            debit_account: record[columns[1]].to_owned(),
            credit_account: record[columns[2]].to_owned(),
            factor: parse_factor(&record[columns[3]], index + 2)?,
        };
        validate_row(&row, index + 2)?;
        rows.push(row);
    }
    Ok(rows)
}

fn parse_factor(value: &str, row: usize) -> Result<u8, Box<dyn Error>> {
    let factor = value
        .parse::<u8>()
        .map_err(|_| format!("row {row}: factor must be an integer from 0 to 100"))?;
    if factor > 100 {
        return Err(format!("row {row}: factor must be an integer from 0 to 100").into());
    }
    Ok(factor)
}

fn validate_row(row: &Transferencia, index: usize) -> Result<(), Box<dyn Error>> {
    for (field, value) in [
        ("cost center", &row.cost_center),
        ("debit account", &row.debit_account),
        ("credit account", &row.credit_account),
    ] {
        if value.is_empty() {
            return Err(format!("row {index}: {field} is required").into());
        }
    }
    Ok(())
}

fn validate_references(
    rows: &[Transferencia],
    centers: &[u8],
    accounts: &[u8],
    first_row_number: usize,
) -> Result<(), Box<dyn Error>> {
    let centers = centros_costo::load_centers(centers)?;
    let accounts = plan_de_cuentas::load_account_settings(accounts)?;
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + first_row_number;
        if !centers.contains_key(&row.cost_center) {
            return Err(
                format!("row {row_number}: unknown cost center {}", row.cost_center).into(),
            );
        }
        validate_account(&accounts, &row.debit_account, "debit", "9", row_number)?;
        validate_account(&accounts, &row.credit_account, "credit", "79", row_number)?;
    }
    Ok(())
}

fn validate_account(
    accounts: &std::collections::HashMap<String, plan_de_cuentas::AccountSettings>,
    code: &str,
    side: &str,
    prefix: &str,
    row: usize,
) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(
            format!("row {row}: {side} account code must contain one to eight digits").into(),
        );
    }
    let account = accounts
        .get(code)
        .ok_or_else(|| format!("row {row}: unknown {side} account {code}"))?;
    if account.kind == "X" {
        return Err(format!("row {row}: {side} account {code} is a title account").into());
    }
    if !code.starts_with(prefix) {
        let element = if prefix == "9" {
            "element 9"
        } else {
            "account 79"
        };
        return Err(format!("row {row}: {side} account {code} must belong to {element}").into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

fn read_and_validate(
    path: &Path,
    centers: &Path,
    accounts: &Path,
) -> Result<Vec<Transferencia>, Box<dyn Error>> {
    let rows = read(path)?;
    validate_references(&rows, &fs::read(centers)?, &fs::read(accounts)?, 2)?;
    Ok(rows)
}

pub fn consultar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read_and_validate(path, centers, accounts)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "row",
        "cost_center",
        "debit_account",
        "credit_account",
        "factor",
    ])?;
    for (index, row) in rows.iter().enumerate() {
        if query.is_empty()
            || row.cost_center.to_lowercase().contains(&query)
            || row.debit_account.to_lowercase().contains(&query)
            || row.credit_account.to_lowercase().contains(&query)
            || row.factor.to_string().contains(&query)
        {
            writer.write_record([
                (index + 1).to_string(),
                row.cost_center.clone(),
                row.debit_account.clone(),
                row.credit_account.clone(),
                row.factor.to_string(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_and_validate(path, centers, accounts)?;
    let row_number = rows.len() + 2;
    let row = new_row(
        cost_center,
        debit_account,
        credit_account,
        factor,
        row_number,
    )?;
    validate_references(
        &[row.clone()],
        &fs::read(centers)?,
        &fs::read(accounts)?,
        row_number,
    )?;
    rows.push(row);
    write(rows, out)
}

pub fn modificar(
    path: &Path,
    centers: &Path,
    accounts: &Path,
    row_number: &str,
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_and_validate(path, centers, accounts)?;
    let index = row_index(row_number, rows.len())?;
    let row = new_row(
        cost_center,
        debit_account,
        credit_account,
        factor,
        index + 2,
    )?;
    validate_references(
        &[row.clone()],
        &fs::read(centers)?,
        &fs::read(accounts)?,
        index + 2,
    )?;
    rows[index] = row;
    write(rows, out)
}

pub fn eliminar(path: &Path, row_number: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut rows = read(path)?;
    let index = row_index(row_number, rows.len())?;
    rows.remove(index);
    write(rows, out)
}

pub(crate) fn uses_center(path: &Path, cost_center: &str) -> Result<bool, Box<dyn Error>> {
    Ok(read(path)?.iter().any(|row| row.cost_center == cost_center))
}

fn new_row(
    cost_center: &str,
    debit_account: &str,
    credit_account: &str,
    factor: &str,
    row_number: usize,
) -> Result<Transferencia, Box<dyn Error>> {
    let row = Transferencia {
        cost_center: cost_center.to_owned(),
        debit_account: debit_account.to_owned(),
        credit_account: credit_account.to_owned(),
        factor: parse_factor(factor, row_number)?,
    };
    validate_row(&row, row_number)?;
    Ok(row)
}

fn row_index(row_number: &str, row_count: usize) -> Result<usize, Box<dyn Error>> {
    let row = row_number
        .parse::<usize>()
        .map_err(|_| "row number must be a positive integer")?;
    if row == 0 || row > row_count {
        return Err("row number is out of range".into());
    }
    Ok(row - 1)
}

fn write(rows: Vec<Transferencia>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in rows {
        writer.write_record([
            row.cost_center,
            row.debit_account,
            row.credit_account,
            row.factor.to_string(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
