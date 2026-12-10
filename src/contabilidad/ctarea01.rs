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

const HEADERS: [&str; 9] = [
    "record_type",
    "date_start",
    "date_end",
    "currency",
    "area",
    "area_name",
    "debit_total",
    "credit_total",
    "scope",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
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
            .ok_or("area summary debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("area summary credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal: &Path,
    area_path: &Path,
    accounts_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    let area_accounts = if let Some(accounts_path) = accounts_path {
        let data = fs::read(accounts_path)?;
        Some(
            plan_de_cuentas::load_area_account_codes(&data)?
                .ok_or("accounts CSV must include requires_area")?,
        )
    } else {
        None
    };
    let totals = accumulate(
        &fs::read(journal)?,
        &area_names,
        area_accounts.as_ref(),
        &selection,
    )?;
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
    area_accounts: Option<&HashSet<String>>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let mut totals = area_names
        .keys()
        .map(|code| (code.clone(), Totals::default()))
        .collect::<BTreeMap<_, _>>();
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let document_date = headers.iter().position(|header| header == "document_date");
    let date = match document_date {
        Some(column) => column,
        None => column(&headers, "date")?,
    };
    let area = column(&headers, "area")?;
    let account = area_accounts
        .map(|_| column(&headers, "account"))
        .transpose()?;
    let currency = column(&headers, "currency")?;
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
        if row_date.is_empty() && document_date.is_some() {
            continue;
        }
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid report date").into());
        }
        if row_date < selection.date_start || row_date > selection.date_end {
            continue;
        }
        let row_currency = &row[currency];
        if !matches!(row_currency, "MN" | "US") {
            return Err(format!("row {row_number}: unsupported currency {row_currency}").into());
        }
        if row_currency != selection.currency {
            continue;
        }
        if let (Some(account_column), Some(area_accounts)) = (account, area_accounts) {
            if !area_accounts.contains(&row[account_column]) {
                continue;
            }
        }
        let area_code = &row[area];
        if area_code.is_empty() {
            continue;
        }
        let area_total = totals
            .get_mut(area_code)
            .ok_or_else(|| format!("row {row_number}: unknown area {area_code}"))?;
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        area_total.add(debit, credit)?;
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
        "partial",
    ])?;

    let mut grand_total = Totals::default();
    for (area_code, area_name) in area_names {
        let area_total = totals
            .get(area_code)
            .ok_or_else(|| format!("area {area_code} is missing from its totals"))?;
        grand_total.add(area_total.debit, area_total.credit)?;
        writer.write_record([
            "area_total",
            selection.date_start,
            selection.date_end,
            selection.currency,
            area_code,
            area_name,
            &money(area_total.debit),
            &money(area_total.credit),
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
        &money(grand_total.debit),
        &money(grand_total.credit),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}
