use crate::{
    contabilidad::balance_comprobacion,
    contabilidad::importes::{cents, money},
    contabilidad::lado_asiento::LadoAsiento,
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

struct Account {
    name: String,
    kind: String,
    format_code: String,
}

#[derive(Default)]
struct AccountMonths {
    opening: i128,
    movement: [i128; 12],
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    measure: &str,
    form: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "10" | "20") {
        return Err("balance format table must be 10 or 20".into());
    }
    if !matches!(measure, "S" | "M") {
        return Err("balance measure must be S (monthly balance) or M (monthly movement)".into());
    }
    if !matches!(form, "80" | "132") {
        return Err("form must be 80 or 132 columns".into());
    }
    let selected_month = parse_month(month)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let account_map = load_accounts(&account_data, format_table)?;
    let format_names = load_format_names(formats, format_table)?;
    let month_data =
        accumulate_months(journal, &month[..4], selected_month, currency, &account_map)?;
    let measure_name = if measure == "S" {
        "saldo_del_mes"
    } else {
        "movimiento_mensual"
    };

    let mut writer = csv::Writer::from_writer(out);
    let mut header = vec![
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
        "measure",
        "initial_balance",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    for number in 1..=selected_month {
        header.push(format!("month_{number:02}"));
    }
    writer.write_record(header)?;

    let mut output_rows = Vec::new();
    for (code, values) in month_data {
        let account = account_map
            .get(&code)
            .ok_or_else(|| format!("account {code} is missing from the chart"))?;
        let Some(format_name) = format_names.get(&account.format_code) else {
            continue;
        };

        output_rows.push((
            account.format_code.clone(),
            code,
            account,
            format_name,
            values,
        ));
    }
    output_rows.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));

    for (_, code, account, format_name, values) in output_rows {
        let mut record = vec![
            format_table.to_owned(),
            account.format_code.clone(),
            format_name.clone(),
            code,
            account.name.clone(),
            account.kind.clone(),
            currency.to_owned(),
            measure_name.to_owned(),
            money(values.opening),
        ];
        let mut balance = values.opening;
        for movement in values.movement.iter().take(selected_month) {
            if measure == "S" {
                balance = balance
                    .checked_add(*movement)
                    .ok_or("monthly balance overflow")?;
                record.push(money(balance));
            } else {
                record.push(money(*movement));
            }
        }
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}

fn parse_month(month: &str) -> Result<usize, Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must be YYYY-MM".into());
    }
    let month_number = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&month_number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok(month_number)
}

fn accumulate_months(
    journal: &Path,
    selected_year: &str,
    selected_month: usize,
    currency: &str,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<String, AccountMonths>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let source_currency = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<String, AccountMonths>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date = &row[date];
        let period = date.get(..7).ok_or("journal date must use YYYY-MM-DD")?;
        let (year, month_number) = parse_period(period)?;
        if year != selected_year || month_number > selected_month {
            continue;
        }
        if &row[source_currency] != currency {
            continue;
        }
        let code = &row[account_column];
        let Some(account) = accounts.get(code) else {
            return Err(format!("unknown account {code}").into());
        };
        if !matches!(account.kind.as_str(), "A" | "P") || account.format_code.is_empty() {
            continue;
        }

        let amount = cents(&row[amount])?;
        let side = LadoAsiento::from_detail_code(&row[side]).ok_or("invalid debit/credit side")?;
        let signed = if side.is_debit() {
            amount
        } else {
            amount.checked_neg().ok_or("monthly movement overflow")?
        };
        let account_months = totals.entry(code.to_owned()).or_default();
        if month_number == 1 && &row[subjournal] == "00" {
            account_months.opening = account_months
                .opening
                .checked_add(signed)
                .ok_or("opening balance overflow")?;
        } else {
            let movement = &mut account_months.movement[month_number - 1];
            *movement = movement
                .checked_add(signed)
                .ok_or("monthly movement overflow")?;
        }
    }
    Ok(totals)
}

fn parse_period(period: &str) -> Result<(&str, usize), Box<dyn Error>> {
    let bytes = period.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("journal date must use YYYY-MM-DD".into());
    }
    let year = &period[..4];
    let month = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&month) {
        return Err("invalid journal period".into());
    }
    Ok((year, month))
}

fn load_accounts(
    data: &[u8],
    format_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let format = column(
        &headers,
        if format_table == "10" {
            "balance_sheet_format"
        } else {
            "alternate_balance_sheet_format"
        },
    )?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account = row[code].to_owned();
        let details = Account {
            name: row[name].to_owned(),
            kind: row[kind].trim().to_owned(),
            format_code: row[format].trim().to_owned(),
        };
        if accounts.insert(account.clone(), details).is_some() {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(
    path: &Path,
    format_table: &str,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut formats = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != format_table {
            continue;
        }
        let format_code = row[code].trim().to_owned();
        if format_code.is_empty() {
            return Err(format!("Table {format_table} format code is required").into());
        }
        if formats
            .insert(format_code.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(
                format!("duplicate Table {format_table} balance format {format_code}").into(),
            );
        }
    }
    Ok(formats)
}
