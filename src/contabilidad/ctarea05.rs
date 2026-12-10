use crate::{
    contabilidad::{areas, comprobantes, plan_de_cuentas},
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 10] = [
    "record_type",
    "year",
    "month_limit",
    "currency",
    "area",
    "area_name",
    "income_total",
    "expense_total",
    "net_total",
    "scope",
];

#[derive(Default)]
struct Totals {
    income: i128,
    expense: i128,
}

pub fn emitir(
    journal: &Path,
    accounts_path: Option<&Path>,
    area_path: &Path,
    year: &str,
    month_limit: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month_limit = validate_selection(year, month_limit, currency)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    let area_accounts = match accounts_path {
        Some(path) => plan_de_cuentas::load_area_account_codes(&fs::read(path)?)?,
        None => None,
    };
    let totals = accumulate(
        &fs::read(journal)?,
        &area_names,
        area_accounts.as_ref(),
        year,
        month_limit,
        currency,
    )?;
    write_workpaper(&totals, &area_names, year, month_limit, currency, out)
}

fn validate_selection(year: &str, month: &str, currency: &str) -> Result<u8, Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) || year == "0000" {
        return Err("year must be a four-digit calendar year".into());
    }
    if month.len() != 2 || !month.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("month limit must be two digits from 01 through 12".into());
    }
    let month = month.parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("month limit must be two digits from 01 through 12".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(month)
}

fn accumulate(
    journal: &[u8],
    area_names: &BTreeMap<String, String>,
    area_accounts: Option<&HashSet<String>>,
    year: &str,
    month_limit: u8,
    currency: &str,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let mut totals = area_names
        .keys()
        .map(|code| (code.clone(), Totals::default()))
        .collect::<BTreeMap<_, _>>();
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let area = column(&headers, "area")?;
    let row_currency = column(&headers, "currency")?;
    let account = area_accounts
        .map(|_| column(&headers, "account"))
        .transpose()?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let row_year = &row_date[..4];
        let row_month = row_date[5..7].parse::<u8>()?;
        if row_year != year || row_month > month_limit || &row[row_currency] != currency {
            continue;
        }
        if let (Some(area_accounts), Some(account_column)) = (area_accounts, account) {
            if !area_accounts.contains(&row[account_column]) {
                continue;
            }
        }

        let area_code = &row[area];
        if area_code.is_empty() {
            continue;
        }
        let area_total = totals.entry(area_code.to_owned()).or_default();
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let total = match &row[side] {
            "D" | "+" => &mut area_total.income,
            "H" | "-" => &mut area_total.expense,
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        *total = total
            .checked_add(value)
            .ok_or("annual area amount overflow")?;
    }
    Ok(totals)
}

fn write_workpaper(
    totals: &BTreeMap<String, Totals>,
    area_names: &BTreeMap<String, String>,
    year: &str,
    month_limit: u8,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        year,
        &format!("{month_limit:02}"),
        currency,
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;

    let mut grand_total = Totals::default();
    for (code, area_total) in totals {
        let name = area_names
            .get(code)
            .map(String::as_str)
            .unwrap_or("NO DEFINIDA EN TABLA 26");
        grand_total.income = grand_total
            .income
            .checked_add(area_total.income)
            .ok_or("annual area income total overflow")?;
        grand_total.expense = grand_total
            .expense
            .checked_add(area_total.expense)
            .ok_or("annual area expense total overflow")?;
        let net = area_total
            .income
            .checked_sub(area_total.expense)
            .ok_or("annual area net total overflow")?;
        writer.write_record([
            "area_total",
            year,
            &format!("{month_limit:02}"),
            currency,
            code,
            name,
            &money(area_total.income),
            &money(area_total.expense),
            &money(net),
            "partial",
        ])?;
    }
    let grand_net = grand_total
        .income
        .checked_sub(grand_total.expense)
        .ok_or("annual area grand net total overflow")?;
    writer.write_record([
        "grand_total",
        year,
        &format!("{month_limit:02}"),
        currency,
        "",
        "",
        &money(grand_total.income),
        &money(grand_total.expense),
        &money(grand_net),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}
