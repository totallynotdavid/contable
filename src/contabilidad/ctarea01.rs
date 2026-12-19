use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 12] = [
    "record_type",
    "date_start",
    "date_end",
    "currency",
    "area",
    "area_name",
    "debit_total",
    "credit_total",
    "income_total",
    "expense_total",
    "net_total",
    "scope",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
}

#[derive(Default)]
struct Totals {
    income: i128,
    expense: i128,
}

impl Totals {
    fn add(&mut self, income: i128, expense: i128) -> Result<(), Box<dyn Error>> {
        self.income = self
            .income
            .checked_add(income)
            .ok_or("area summary income total overflow")?;
        self.expense = self
            .expense
            .checked_add(expense)
            .ok_or("area summary expense total overflow")?;
        Ok(())
    }

    fn net(&self) -> Result<i128, Box<dyn Error>> {
        self.income
            .checked_sub(self.expense)
            .ok_or_else(|| "area summary net total overflow".into())
    }
}

pub fn emitir(
    journal: &Path,
    area_path: &Path,
    accounts_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    let account_data = fs::read(accounts_path)?;
    let area_accounts = plan_de_cuentas::load_area_account_codes(&account_data)?
        .ok_or("accounts CSV must include requires_area")?;
    let totals = accumulate(&fs::read(journal)?, &area_names, &area_accounts, &selection)?;
    write_report(out, &area_names, &totals, &selection)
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
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn accumulate(
    journal: &[u8],
    area_names: &BTreeMap<String, String>,
    area_accounts: &HashSet<String>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let mut totals = area_names
        .keys()
        .map(|code| (code.clone(), Totals::default()))
        .collect::<BTreeMap<_, _>>();
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "document_date")?;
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
        if !area_accounts.contains(&row[account]) {
            continue;
        }
        let row_date = &row[date];
        if row_date.is_empty() {
            continue;
        }
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid report date").into());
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
        if area_code.is_empty() {
            continue;
        }
        let area_total = totals
            .get_mut(area_code)
            .ok_or_else(|| format!("row {row_number}: unknown area {area_code}"))?;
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
        let (income, expense) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        area_total.add(income, expense)?;
    }
    Ok(totals)
}

fn write_report(
    out: impl Write,
    area_names: &BTreeMap<String, String>,
    totals: &BTreeMap<String, Totals>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.date_start,
        selection.date_end,
        selection.currency,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;

    let mut grand_total = Totals::default();
    for (area_code, area_name) in area_names {
        let area_total = totals
            .get(area_code)
            .ok_or_else(|| format!("area {area_code} is missing from its totals"))?;
        grand_total.add(area_total.income, area_total.expense)?;
        writer.write_record([
            "area_total",
            selection.date_start,
            selection.date_end,
            selection.currency,
            area_code,
            area_name,
            &money(area_total.income),
            &money(area_total.expense),
            &money(area_total.income),
            &money(area_total.expense),
            &money(area_total.net()?),
            "partial",
        ])?;
    }
    writer.write_record([
        "grand_total",
        selection.date_start,
        selection.date_end,
        selection.currency,
        "",
        "",
        &money(grand_total.income),
        &money(grand_total.expense),
        &money(grand_total.income),
        &money(grand_total.expense),
        &money(grand_total.net()?),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}
