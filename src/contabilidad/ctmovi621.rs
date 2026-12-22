use crate::contabilidad::plan_de_cuentas;
use crate::vouchers::{column, deleted};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};
use time::OffsetDateTime;

const TABLE_CODE: &str = "56";
const SETTINGS: [(&str, &str, &str); 3] = [
    ("VEN01", "receivable_mn", "Cuentas por Cobrar Soles"),
    ("VEN02", "receivable_us", "Cuentas por Cobrar Dolares"),
    ("VEN03", "sales_income", "Cuenta de Ingresos Ventas"),
];

struct GeneralTable {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    deleted: Option<usize>,
    table_code: usize,
    key: usize,
    description: usize,
}

fn read(path: &Path) -> Result<GeneralTable, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = ReaderBuilder::new()
        .flexible(true)
        .from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CTTABL CSV has empty or duplicate columns".into());
    }
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let table_code = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut rows = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("CTTABL row {} has the wrong number of columns", index + 2).into());
        }
        if let Some(deleted_column) = deleted_column {
            deleted(&row[deleted_column])
                .map_err(|error| format!("CTTABL row {}: {error}", index + 2))?;
        }
        rows.push(row);
    }
    Ok(GeneralTable {
        headers,
        rows,
        deleted: deleted_column,
        table_code,
        key,
        description,
    })
}

fn active(row: &StringRecord, deleted_column: Option<usize>) -> Result<bool, Box<dyn Error>> {
    match deleted_column {
        Some(index) => Ok(!deleted(&row[index])?),
        None => Ok(true),
    }
}

fn setting_indexes(table: &GeneralTable, key: &str) -> Result<Vec<usize>, Box<dyn Error>> {
    let mut indexes = Vec::new();
    for (index, row) in table.rows.iter().enumerate() {
        if row[table.table_code].trim() == TABLE_CODE
            && row[table.key].trim_end() == key
            && active(row, table.deleted)?
        {
            indexes.push(index);
        }
    }
    Ok(indexes)
}

fn setting_row<'a>(
    table: &'a GeneralTable,
    key: &str,
) -> Result<Option<&'a StringRecord>, Box<dyn Error>> {
    let indexes = setting_indexes(table, key)?;
    match indexes.as_slice() {
        [] => Ok(None),
        [index] => Ok(Some(&table.rows[*index])),
        _ => Err(format!("duplicate active Table 56 setting {key}").into()),
    }
}

fn account_code(description: &str) -> String {
    let code: String = description.trim().chars().take(8).collect();
    let code = code.trim();
    if !code.is_empty() && code.len() <= 8 && code.bytes().all(|byte| byte.is_ascii_digit()) {
        code.to_owned()
    } else {
        String::new()
    }
}

fn validate_audit_values(date: &str, time: &str) -> Result<(), Box<dyn Error>> {
    let date_bytes = date.as_bytes();
    if date_bytes.len() != 10
        || date_bytes[2] != b'/'
        || date_bytes[5] != b'/'
        || !date_bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 2 || index == 5 || byte.is_ascii_digit())
    {
        return Err("CTMOVI621 audit date must use dd/MM/yyyy".into());
    }
    let iso_date = format!("{}-{}-{}", &date[6..10], &date[3..5], &date[..2]);
    if !crate::contabilidad::comprobantes::valid_date(&iso_date) {
        return Err("CTMOVI621 audit date must be a valid calendar date".into());
    }

    let time_bytes = time.as_bytes();
    if time_bytes.len() != 6
        || time_bytes[2] != b':'
        || time_bytes[5] != b':'
        || !time_bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 2 || index == 5 || byte.is_ascii_digit())
    {
        return Err("CTMOVI621 audit time must use hh:mm:".into());
    }
    let hour = time[..2].parse::<u8>()?;
    let minute = time[3..5].parse::<u8>()?;
    if !(1..=12).contains(&hour) || minute > 59 {
        return Err("CTMOVI621 audit time must use a valid 12-hour clock value".into());
    }
    Ok(())
}

fn current_audit_values() -> Result<(String, String), Box<dyn Error>> {
    let now = OffsetDateTime::now_local()?;
    let date_format = time::format_description::parse_borrowed::<3>("[day]/[month]/[year]")?;
    let date = now.date().format(&date_format)?;
    let clock = now.time();
    let hour = match clock.hour() % 12 {
        0 => 12,
        hour => hour,
    };
    Ok((date, format!("{hour:02}:{:02}:", clock.minute())))
}

pub fn listar(
    table_path: &Path,
    accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = read(table_path)?;
    let accounts = plan_de_cuentas::load_catalog(accounts_path)?;
    let mut values = Vec::with_capacity(SETTINGS.len());
    for (key, role, _) in SETTINGS {
        let account = setting_row(&table, key)?
            .map(|row| account_code(&row[table.description]))
            .unwrap_or_default();
        let name = accounts
            .get(&account)
            .map(|label| label.name.as_str())
            .unwrap_or_default();
        values.push((key, role, account, name.to_owned()));
    }

    let mut writer = Writer::from_writer(out);
    writer.write_record(["key", "role", "account", "account_name", "parity"])?;
    for (key, role, account, name) in values {
        writer.write_record([key, role, &account, &name, "partial"])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn configurar(
    table_path: &Path,
    accounts_path: &Path,
    audit_date: &str,
    audit_time: &str,
    receivable_mn: &str,
    receivable_us: &str,
    sales_income: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_audit_values(audit_date, audit_time)?;
    let accounts = plan_de_cuentas::load_catalog(accounts_path)?;
    let requested = [receivable_mn, receivable_us, sales_income];
    for account in requested {
        if account.is_empty()
            || account.len() > 8
            || !account.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("CTMOVI621 account code must contain one to eight digits".into());
        }
        if !accounts.contains_key(account) {
            return Err(format!("CTMOVI621 account {account} is not in the chart").into());
        }
    }

    let mut table = read(table_path)?;
    let audit_date_column = column(&table.headers, "TDATE")?;
    let audit_time_column = column(&table.headers, "THORA")?;
    let mut indexes = Vec::with_capacity(SETTINGS.len());
    for (key, _, _) in SETTINGS {
        indexes.push(setting_indexes(&table, key)?);
    }
    if indexes.iter().any(|matches| matches.len() > 1) {
        let key = SETTINGS
            .iter()
            .zip(&indexes)
            .find(|(_, matches)| matches.len() > 1)
            .map(|((key, _, _), _)| *key)
            .unwrap_or("unknown");
        return Err(format!("duplicate active Table 56 setting {key}").into());
    }

    for (((key, _, label), account), matches) in SETTINGS.iter().zip(requested).zip(indexes) {
        let description = format!("         {:<14}{label}", account);
        if let Some(index) = matches.first() {
            let mut row: Vec<_> = table.rows[*index].iter().map(str::to_owned).collect();
            row[table.description] = description;
            row[audit_date_column] = audit_date.to_owned();
            row[audit_time_column] = audit_time.to_owned();
            table.rows[*index] = StringRecord::from(row);
        } else {
            let mut row = vec![String::new(); table.headers.len()];
            if let Some(deleted_column) = table.deleted {
                row[deleted_column] = "false".to_owned();
            }
            row[table.table_code] = TABLE_CODE.to_owned();
            row[table.key] = (*key).to_owned();
            row[table.description] = description;
            row[audit_date_column] = audit_date.to_owned();
            row[audit_time_column] = audit_time.to_owned();
            table.rows.push(StringRecord::from(row));
        }
    }

    let mut writer = Writer::from_writer(out);
    writer.write_record(&table.headers)?;
    for row in &table.rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn configurar_ahora(
    table_path: &Path,
    accounts_path: &Path,
    receivable_mn: &str,
    receivable_us: &str,
    sales_income: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (audit_date, audit_time) = current_audit_values()?;
    configurar(
        table_path,
        accounts_path,
        &audit_date,
        &audit_time,
        receivable_mn,
        receivable_us,
        sales_income,
        out,
    )
}
