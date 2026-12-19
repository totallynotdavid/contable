use crate::{
    contabilidad::comprobantes,
    contabilidad::importes::{cents, money},
    vouchers::{self, column},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 12] = [
    "record_type",
    "parity",
    "filter_month_start",
    "filter_month_end",
    "filter_currency",
    "month",
    "account",
    "account_name",
    "debit",
    "credit",
    "monthly_net",
    "running_net",
];

pub struct Selection<'a> {
    pub month_start: &'a str,
    pub month_end: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err(format!("invalid debit/credit side {side}").into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("CTAREA04 monthly total overflow")?;
        Ok(())
    }

    fn net(&self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "CTAREA04 monthly net overflow".into())
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let account_name = load_cash_account_name(&fs::read(accounts)?)?;
    let totals = accumulate(&fs::read(journal)?, &selection)?;
    write_report(out, &account_name, &totals, &selection)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    validate_month(selection.month_start)?;
    validate_month(selection.month_end)?;
    if selection.month_start > selection.month_end {
        return Err("month start must not be greater than month end".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn validate_month(value: &str) -> Result<(), Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || bytes[..4].iter().any(|byte| !byte.is_ascii_digit())
        || bytes[5..].iter().any(|byte| !byte.is_ascii_digit())
    {
        return Err("months must use YYYY-MM".into());
    }
    let year = value[..4].parse::<u16>()?;
    let month = value[5..].parse::<u8>()?;
    if year == 0 || !(1..=12).contains(&month) {
        return Err(format!("invalid month {value}").into());
    }
    Ok(())
}

fn load_cash_account_name(data: &[u8]) -> Result<String, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut cash_name = None;
    for record in reader.records() {
        let row = record?;
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(&row[deleted_column])?
        {
            continue;
        }
        if row.get(code) == Some("104") {
            if row[name].is_empty() {
                return Err("account 104 must have a name".into());
            }
            if cash_name.replace(row[name].to_owned()).is_some() {
                return Err("duplicate account 104".into());
            }
        }
    }
    cash_name.ok_or_else(|| "account 104 is required for CTAREA04".into())
}

fn accumulate(
    journal: &[u8],
    selection: &Selection<'_>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let mut totals = BTreeMap::<String, Totals>::new();
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let document_date = column(&headers, "document_date")?;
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
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)?
            || row.get(account) != Some("104")
        {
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
        let date = &row[document_date];
        if !comprobantes::valid_date(date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let month = &date[..7];
        if month < selection.month_start || month > selection.month_end {
            continue;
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
        totals
            .entry(month.to_owned())
            .or_default()
            .add(&row[side], value)
            .map_err(|error| format!("row {row_number}: {error}"))?;
    }
    Ok(totals)
}

fn months_between(start: &str, end: &str) -> Vec<String> {
    let mut year = start[..4].parse::<u16>().expect("validated year");
    let mut month = start[5..].parse::<u8>().expect("validated month");
    let end_year = end[..4].parse::<u16>().expect("validated year");
    let end_month = end[5..].parse::<u8>().expect("validated month");
    let mut months = Vec::new();
    loop {
        months.push(format!("{year:04}-{month:02}"));
        if year == end_year && month == end_month {
            return months;
        }
        if month == 12 {
            year += 1;
            month = 1;
        } else {
            month += 1;
        }
    }
}

fn write_report(
    out: impl Write,
    account_name: &str,
    totals: &BTreeMap<String, Totals>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.month_start,
        selection.month_end,
        selection.currency,
        "",
        "104",
        account_name,
        "",
        "",
        "",
        "",
    ])?;

    let mut running_net = 0_i128;
    for month in months_between(selection.month_start, selection.month_end) {
        let month_totals = totals.get(&month).cloned().unwrap_or_default();
        let monthly_net = month_totals.net()?;
        running_net = running_net
            .checked_add(monthly_net)
            .ok_or("CTAREA04 running net overflow")?;
        writer.write_record([
            "month_total",
            "partial",
            selection.month_start,
            selection.month_end,
            selection.currency,
            &month,
            "104",
            account_name,
            &money(month_totals.debit),
            &money(month_totals.credit),
            &money(monthly_net),
            &money(running_net),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
