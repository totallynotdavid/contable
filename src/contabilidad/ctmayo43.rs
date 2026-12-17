use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        ctmayo44,
        libro_mayor_bimoneda::{self, Selection},
    },
    vouchers::column,
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

const FIXED_HEADERS: [&str; 7] = [
    "record_type",
    "parity",
    "currency",
    "period_start",
    "period_end",
    "include_order_accounts",
    "glosa",
];

struct Movement {
    fields: HashMap<&'static str, String>,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: Option<&Path>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    currency: &str,
    period_start: &str,
    period_end: &str,
    glosa: &str,
    include_order_accounts: bool,
    fields_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(currency, period_start, period_end, glosa)?;
    let accounts_data = fs::read(accounts)?;
    let (account_start, account_end, account_types) = account_range(&accounts_data)?;
    let fields = ctmayo44::selected(fields_path)?;

    let mut ledger = Vec::new();
    libro_mayor_bimoneda::emitir(
        journal,
        accounts,
        states,
        cost_centers,
        annexes,
        document_types,
        Selection {
            account_start: &account_start,
            account_end: &account_end,
            glosa,
            print_date: "N",
            report_date: "-",
        },
        &mut ledger,
    )?;

    let movements = read_movements(
        &ledger,
        currency,
        period_start,
        period_end,
        include_order_accounts,
        &account_types,
    )?;
    write_workpaper(
        &movements,
        &fields,
        currency,
        period_start,
        period_end,
        include_order_accounts,
        glosa,
        &mut out,
    )
}

fn validate_selection(
    currency: &str,
    period_start: &str,
    period_end: &str,
    glosa: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !valid_month(period_start) || !valid_month(period_end) || period_start > period_end {
        return Err("period range must be ordered YYYY-MM months".into());
    }
    if !matches!(glosa, "principal" | "movimientos") {
        return Err("glosa must be principal or movimientos".into());
    }
    Ok(())
}

fn valid_month(value: &str) -> bool {
    let Some((year, month)) = value.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && month.len() == 2
        && month
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

fn account_range(data: &[u8]) -> Result<(String, String, HashMap<String, String>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let kind = column(&headers, "type")?;
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut account_types = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(column) = deleted {
            let is_deleted = crate::vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?;
            if is_deleted {
                continue;
            }
        }
        let account = row[code].trim();
        if account.is_empty() {
            return Err(format!("account row {} has no code", index + 2).into());
        }
        let account_type = row[kind].trim();
        if !matches!(account_type, "A" | "P" | "G" | "V" | "O" | "M" | "X") {
            return Err(format!("account row {} has an invalid type", index + 2).into());
        }
        if account_types
            .insert(account.to_owned(), account_type.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    let mut codes = account_types.keys().cloned().collect::<Vec<_>>();
    codes.sort();
    let account_start = codes.first().cloned().ok_or("account catalog is empty")?;
    let account_end = codes.last().cloned().ok_or("account catalog is empty")?;
    Ok((account_start, account_end, account_types))
}

fn read_movements(
    data: &[u8],
    currency: &str,
    period_start: &str,
    period_end: &str,
    include_order_accounts: bool,
    account_types: &HashMap<String, String>,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let row_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "account_name")?;
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let memo = column(&headers, "memo")?;
    let (debit, credit) = if currency == "MN" {
        (
            column(&headers, "mn_debit")?,
            column(&headers, "mn_credit")?,
        )
    } else {
        (
            column(&headers, "us_debit")?,
            column(&headers, "us_credit")?,
        )
    };

    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("ledger row {} has the wrong number of columns", index + 2).into());
        }
        if &row[record_type] != "movement" || row[row_currency].trim() != currency {
            continue;
        }
        let date_value = row[date].trim();
        if !crate::contabilidad::comprobantes::valid_date(date_value) {
            return Err(format!("ledger row {} has an invalid date", index + 2).into());
        }
        let month = &date_value[..7];
        if month < period_start || month > period_end {
            continue;
        }
        let account_code = row[account].trim();
        let kind = account_types
            .get(account_code)
            .ok_or_else(|| format!("ledger account {account_code} is missing from the chart"))?;
        if !include_order_accounts && kind == "O" {
            continue;
        }
        let mut values = HashMap::new();
        values.insert("account", account_code.to_owned());
        values.insert("account_name", row[account_name].trim().to_owned());
        values.insert("date", date_value.to_owned());
        values.insert("subjournal", row[subjournal].trim().to_owned());
        values.insert("voucher", row[voucher].trim().to_owned());
        values.insert("memo", row[memo].to_owned());
        values.insert("currency", currency.to_owned());
        values.insert("debit", money(cents(&row[debit])?));
        values.insert("credit", money(cents(&row[credit])?));
        movements.push(Movement { fields: values });
    }
    Ok(movements)
}

fn write_workpaper(
    movements: &[Movement],
    fields: &[String],
    currency: &str,
    period_start: &str,
    period_end: &str,
    include_order_accounts: bool,
    glosa: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut headers = FIXED_HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .collect::<Vec<_>>();
    headers.extend(fields.iter().cloned());
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    let include_order = if include_order_accounts { "S" } else { "N" };
    let mut criteria = FIXED_HEADERS
        .iter()
        .map(|_| String::new())
        .collect::<Vec<_>>();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = currency.to_owned();
    criteria[3] = period_start.to_owned();
    criteria[4] = period_end.to_owned();
    criteria[5] = include_order.to_owned();
    criteria[6] = glosa.to_owned();
    criteria.extend(fields.iter().map(|_| String::new()));
    writer.write_record(criteria)?;

    for movement in movements {
        let mut row = FIXED_HEADERS
            .iter()
            .map(|_| String::new())
            .collect::<Vec<_>>();
        row[0] = "movement".to_owned();
        row[1] = "partial".to_owned();
        row[2] = currency.to_owned();
        row[3] = period_start.to_owned();
        row[4] = period_end.to_owned();
        row[5] = include_order.to_owned();
        row[6] = glosa.to_owned();
        row.extend(
            fields
                .iter()
                .map(|field| movement.fields[field.as_str()].clone()),
        );
        writer.write_record(row)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
