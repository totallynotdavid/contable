use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, comprobantes},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 11] = [
    "record_type",
    "year",
    "month",
    "currency",
    "area",
    "area_name",
    "account",
    "account_name",
    "debit_total",
    "credit_total",
    "scope",
];

struct Account {
    name: String,
    requires_area: bool,
}

pub struct Selection<'a> {
    pub period: &'a str,
    pub currency: &'a str,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("year-to-month area debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("year-to-month area credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    area_path: &Path,
    area_groups_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let area_catalog = areas::load_catalog(&fs::read(area_path)?)?;
    let group_names = match area_groups_path {
        Some(path) => areas::load_group_catalog(&fs::read(path)?)?,
        None => BTreeMap::new(),
    };
    if area_groups_path.is_some() {
        for (area_code, area) in &area_catalog {
            if !area.group_code.is_empty() && !group_names.contains_key(&area.group_code) {
                return Err(format!(
                    "area {area_code} references unknown Table 91 group {}",
                    area.group_code
                )
                .into());
            }
        }
    }
    let accounts = load_accounts(&fs::read(accounts)?)?;
    let totals = accumulate(&fs::read(journal)?, &area_catalog, &accounts, &selection)?;
    write_report(
        out,
        &area_catalog,
        &group_names,
        &accounts,
        &totals,
        &selection,
    )
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    let period = selection.period.as_bytes();
    if period.len() != 7
        || period[4] != b'-'
        || !period[..4].iter().all(u8::is_ascii_digit)
        || !period[5..].iter().all(u8::is_ascii_digit)
        || &selection.period[..4] == "0000"
    {
        return Err("period must use YYYY-MM with a nonzero year".into());
    }
    let month = selection.period[5..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be from 01 through 12".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let requires_area = column(&headers, "requires_area")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut names = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])?
        {
            continue;
        }
        if row[code].is_empty() || row[name].trim().is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        let requires_area = match row[requires_area].trim() {
            "S" => true,
            "" | "N" => false,
            _ => {
                return Err(format!(
                    "row {row_number}: invalid area setting for account {}",
                    &row[code]
                )
                .into());
            }
        };
        if names
            .insert(
                row[code].to_owned(),
                Account {
                    name: row[name].to_owned(),
                    requires_area,
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn accumulate(
    journal: &[u8],
    area_catalog: &BTreeMap<String, areas::Area>,
    accounts: &HashMap<String, Account>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut totals = BTreeMap::<(String, String), Totals>::new();
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let document_date = column(&headers, "document_date")?;
    let area = column(&headers, "area")?;
    let account = column(&headers, "account")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let side = column(&headers, "side")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[document_date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        if &row_date[..4] != &selection.period[..4] || &row_date[5..7] > &selection.period[5..] {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            let row_currency = &row[currency];
            if !matches!(row_currency, "MN" | "US") {
                return Err(
                    format!("row {row_number}: unsupported currency {row_currency}").into(),
                );
            }
            if row_currency != selection.currency {
                continue;
            }
        } else {
            return Err(
                format!("journal row {row_number}: journal detail has no currency amount").into(),
            );
        }
        let account_code = &row[account];
        let Some(account_settings) = accounts.get(account_code) else {
            continue;
        };
        if !account_settings.requires_area {
            continue;
        }
        let area_code = &row[area];
        if area_code.is_empty() {
            continue;
        }
        if !area_catalog.contains_key(area_code) {
            return Err(format!("row {row_number}: unknown area {area_code}").into());
        }
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        totals
            .entry((area_code.to_owned(), account_code.to_owned()))
            .or_default()
            .add(debit, credit)?;
    }
    Ok(totals)
}

fn write_report(
    out: impl Write,
    area_catalog: &BTreeMap<String, areas::Area>,
    group_names: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
    totals: &BTreeMap<(String, String), Totals>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        &selection.period[..4],
        &selection.period[5..],
        selection.currency,
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;

    let mut area_totals = BTreeMap::<String, Totals>::new();
    let mut group_totals = BTreeMap::<String, Totals>::new();
    let mut grand_total = Totals::default();
    for ((area_code, account_code), account_total) in totals {
        let area = area_catalog
            .get(area_code)
            .ok_or_else(|| format!("unknown area {area_code}"))?;
        let account_name = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?
            .name
            .as_str();
        area_totals
            .entry(area_code.clone())
            .or_default()
            .add(account_total.debit, account_total.credit)?;
        if !area.group_code.is_empty() {
            group_totals
                .entry(area.group_code.clone())
                .or_default()
                .add(account_total.debit, account_total.credit)?;
        }
        grand_total.add(account_total.debit, account_total.credit)?;
        writer.write_record([
            "account_total",
            &selection.period[..4],
            &selection.period[5..],
            selection.currency,
            area_code,
            &area.name,
            account_code,
            account_name,
            &money(account_total.debit),
            &money(account_total.credit),
            "partial",
        ])?;
    }
    for (group_code, group_total) in group_totals {
        writer.write_record([
            "group_total",
            &selection.period[..4],
            &selection.period[5..],
            selection.currency,
            &group_code,
            group_names
                .get(&group_code)
                .map(String::as_str)
                .unwrap_or_default(),
            "",
            "",
            &money(group_total.debit),
            &money(group_total.credit),
            "partial",
        ])?;
    }
    for (area_code, area_total) in area_totals {
        let area = area_catalog
            .get(&area_code)
            .ok_or_else(|| format!("unknown area {area_code}"))?;
        writer.write_record([
            "area_total",
            &selection.period[..4],
            &selection.period[5..],
            selection.currency,
            &area_code,
            &area.name,
            "",
            "",
            &money(area_total.debit),
            &money(area_total.credit),
            "partial",
        ])?;
    }
    writer.write_record([
        "grand_total",
        &selection.period[..4],
        &selection.period[5..],
        selection.currency,
        "",
        "",
        "",
        "",
        &money(grand_total.debit),
        &money(grand_total.credit),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}
