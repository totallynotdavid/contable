use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 13] = [
    "record_type",
    "date_start",
    "date_end",
    "area_start",
    "area_end",
    "currency",
    "area",
    "area_name",
    "account",
    "account_name",
    "debit_total",
    "credit_total",
    "scope",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub area_start: &'a str,
    pub area_end: &'a str,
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
            .ok_or("area-account debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("area-account credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    area_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    validate_area_range(&area_names, selection.area_start, selection.area_end)?;
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let totals = accumulate(&fs::read(journal)?, &area_names, &account_names, &selection)?;
    write_report(out, &area_names, &account_names, &totals, &selection)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    if selection.area_start > selection.area_end {
        return Err("area start must not be greater than area end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn validate_area_range(
    area_names: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<(), Box<dyn Error>> {
    for code in [start, end] {
        if !area_names.contains_key(code) {
            return Err(format!("unknown area {code}").into());
        }
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    plan_de_cuentas::load_active_account_names(data)
}

fn accumulate(
    journal: &[u8],
    area_names: &BTreeMap<String, String>,
    account_names: &HashMap<String, String>,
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
        if row_date < selection.date_start || row_date > selection.date_end {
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
        let area_code = &row[area];
        if area_code < selection.area_start || area_code > selection.area_end {
            continue;
        }
        if !area_names.contains_key(area_code) {
            return Err(format!("row {row_number}: unknown area {area_code}").into());
        }
        let account_code = &row[account];
        if !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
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
    area_names: &BTreeMap<String, String>,
    account_names: &HashMap<String, String>,
    totals: &BTreeMap<(String, String), Totals>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.date_start,
        selection.date_end,
        selection.area_start,
        selection.area_end,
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
    let mut grand_total = Totals::default();
    for ((area_code, account_code), account_total) in totals {
        let area_name = area_names
            .get(area_code)
            .ok_or_else(|| format!("unknown area {area_code}"))?;
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        area_totals
            .entry(area_code.clone())
            .or_default()
            .add(account_total.debit, account_total.credit)?;
        grand_total.add(account_total.debit, account_total.credit)?;
        writer.write_record([
            "account_total",
            selection.date_start,
            selection.date_end,
            selection.area_start,
            selection.area_end,
            selection.currency,
            area_code,
            area_name,
            account_code,
            account_name,
            &money(account_total.debit),
            &money(account_total.credit),
            "partial",
        ])?;
    }
    for (area_code, area_total) in area_totals {
        writer.write_record([
            "area_total",
            selection.date_start,
            selection.date_end,
            selection.area_start,
            selection.area_end,
            selection.currency,
            &area_code,
            area_names
                .get(&area_code)
                .ok_or_else(|| format!("unknown area {area_code}"))?,
            "",
            "",
            &money(area_total.debit),
            &money(area_total.credit),
            "partial",
        ])?;
    }
    writer.write_record([
        "grand_total",
        selection.date_start,
        selection.date_end,
        selection.area_start,
        selection.area_end,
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
