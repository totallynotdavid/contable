use crate::{
    contabilidad::balance_comprobacion,
    vouchers::{cents, column, money},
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
struct Totals {
    month_debit: i128,
    month_credit: i128,
    accumulated_debit: i128,
    accumulated_credit: i128,
}

#[derive(Clone, Copy)]
enum Columns {
    Month,
    Accumulated,
    Both,
}

impl Columns {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "mes" => Ok(Self::Month),
            "acumulado" => Ok(Self::Accumulated),
            "ambos" => Ok(Self::Both),
            _ => Err("columns must be mes, acumulado, or ambos".into()),
        }
    }

    fn includes_month(self) -> bool {
        matches!(self, Self::Month | Self::Both)
    }

    fn includes_accumulated(self) -> bool {
        matches!(self, Self::Accumulated | Self::Both)
    }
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
    columns: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "11" | "13" | "21" | "23") {
        return Err("profit and loss format table must be 11, 13, 21, or 23".into());
    }
    let columns = Columns::parse(columns)?;
    validate_month(month)?;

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
    let totals = accumulate(journal, month, currency, &account_map)?;

    let mut writer = csv::Writer::from_writer(out);
    let mut header = vec![
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
    ];
    if columns.includes_month() {
        header.extend(["month_debit", "month_credit"]);
    }
    if columns.includes_accumulated() {
        header.extend(["accumulated_debit", "accumulated_credit"]);
    }
    writer.write_record(header)?;

    let mut rows = Vec::new();
    for (code, totals) in totals {
        let account = account_map
            .get(&code)
            .ok_or_else(|| format!("account {code} is missing from the chart"))?;
        let Some(format_name) = format_names.get(&account.format_code) else {
            continue;
        };
        rows.push((
            account.format_code.clone(),
            code,
            account.name.clone(),
            account.kind.clone(),
            format_name.clone(),
            totals,
        ));
    }
    rows.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    for (format_code, code, account_name, kind, format_name, totals) in rows {
        let mut row = vec![
            format_table.to_owned(),
            format_code,
            format_name,
            code,
            account_name,
            kind,
            currency.to_owned(),
        ];
        if columns.includes_month() {
            row.extend([money(totals.month_debit), money(totals.month_credit)]);
        }
        if columns.includes_accumulated() {
            row.extend([
                money(totals.accumulated_debit),
                money(totals.accumulated_credit),
            ]);
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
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
    Ok(())
}

fn accumulate(
    journal: &Path,
    selected_month: &str,
    currency: &str,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let source_currency = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let selected_year = &selected_month[..4];
    let mut totals = BTreeMap::<String, Totals>::new();

    for row in reader.records() {
        let row = row?;
        let date = &row[date];
        let period = date.get(..7).ok_or("journal date must use YYYY-MM-DD")?;
        if period.len() != 7
            || &period[..4] != selected_year
            || period > selected_month
            || &row[source_currency] != currency
        {
            continue;
        }
        if date.len() < 10 || date.as_bytes().get(7) != Some(&b'-') {
            return Err("journal date must use YYYY-MM-DD".into());
        }
        let code = &row[account_column];
        let account = accounts
            .get(code)
            .ok_or_else(|| format!("unknown account {code}"))?;
        if account.kind != "G" || account.format_code.is_empty() {
            continue;
        }
        if period.ends_with("-01") && &row[subjournal] == "00" {
            continue;
        }

        let amount = cents(&row[amount])?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err("invalid debit/credit side".into()),
        };
        let entry = totals.entry(code.to_owned()).or_default();
        let (accumulated_debit, accumulated_credit) =
            (&mut entry.accumulated_debit, &mut entry.accumulated_credit);
        *accumulated_debit = accumulated_debit
            .checked_add(debit)
            .ok_or("accumulated debit overflow")?;
        *accumulated_credit = accumulated_credit
            .checked_add(credit)
            .ok_or("accumulated credit overflow")?;
        if period == selected_month {
            entry.month_debit = entry
                .month_debit
                .checked_add(debit)
                .ok_or("monthly debit overflow")?;
            entry.month_credit = entry
                .month_credit
                .checked_add(credit)
                .ok_or("monthly credit overflow")?;
        }
    }
    Ok(totals)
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
    let format_column = column(
        &headers,
        match format_table {
            "11" => "income_function_format",
            "13" => "income_nature_format",
            "21" => "alternate_income_function_format",
            "23" => "alternate_income_nature_format",
            _ => unreachable!(),
        },
    )?;
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            kind: row[kind].trim().to_owned(),
            format_code: row[format_column].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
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
            return Err(format!(
                "duplicate Table {format_table} profit and loss format {format_code}"
            )
            .into());
        }
    }
    Ok(formats)
}
