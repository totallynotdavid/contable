use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{comprobantes, plan_de_cuentas};
use crate::vouchers::{self, column};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 14] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "account_start",
    "account_end",
    "source_account",
    "source_name",
    "destination_account",
    "destination_name",
    "debit",
    "credit",
    "net",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let target = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err(format!("invalid debit/credit side {side}").into()),
        };
        *target = target
            .checked_add(amount)
            .ok_or("CTCOST12 amount overflow")?;
        Ok(())
    }

    fn net(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "CTCOST12 net amount overflow".into())
    }

    fn combine(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTCOST12 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTCOST12 credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let account_data = fs::read(accounts_path)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    for account in [selection.account_start, selection.account_end] {
        if !account_names.contains_key(account) {
            return Err(format!("unknown account {account}").into());
        }
        if !account.starts_with('6') {
            return Err("CTCOST12 account range must select class-6 source accounts".into());
        }
    }

    let journal = fs::read(journal_path)?;
    let mut reader = csv::Reader::from_reader(journal.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let destination = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let source_columns = [
        headers
            .iter()
            .position(|header| header == comprobantes::AUTOMATIC_SOURCE_ACCOUNT_COLUMN),
        headers.iter().position(|header| header == "legacy_dctaori"),
        headers.iter().position(|header| header == "DCTAORI"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if source_columns.is_empty() {
        return Err(
            "journal has no origin-account column; import DCTAORI or reconsolidate fixed destinations"
                .into(),
        );
    }
    let origin = headers
        .iter()
        .position(|header| header == comprobantes::AUTOMATIC_ORIGIN_COLUMN);
    let deleted = headers.iter().position(|header| header == "_deleted");

    let mut totals = BTreeMap::<(String, String), Totals>::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted, row_number)? {
            continue;
        }
        let origin_value = origin
            .and_then(|column| row.get(column))
            .unwrap_or_default();
        if !origin_value.is_empty() && origin_value != comprobantes::FIXED_DESTINATION_ORIGIN {
            continue;
        }
        let row_date = row.get(date).ok_or("journal date is missing")?;
        if !comprobantes::valid_date(row_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if row_date.get(..7) != Some(selection.month) {
            continue;
        }
        let source_code = source_columns
            .iter()
            .filter_map(|column| row.get(*column))
            .map(str::trim)
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        if source_code.is_empty() {
            if origin_value == comprobantes::FIXED_DESTINATION_ORIGIN {
                return Err(format!(
                    "journal row {row_number} has no source account; reconsolidate the month"
                )
                .into());
            }
            continue;
        }
        if !source_code.starts_with('6')
            || source_code < selection.account_start
            || source_code > selection.account_end
        {
            continue;
        }
        let destination_code = row[destination].trim();
        if !destination_code.starts_with('9') {
            continue;
        }
        if !account_names.contains_key(destination_code) {
            return Err(format!(
                "journal row {row_number} references unknown destination {destination_code}"
            )
            .into());
        }
        if row[currency].trim() != selection.currency {
            continue;
        }
        let value = cents(row[amount].trim())
            .map_err(|error| format!("journal row {row_number}: invalid amount: {error}"))?;
        if value < 0 {
            return Err(format!("journal row {row_number} has a negative amount").into());
        }
        totals
            .entry((source_code.to_owned(), destination_code.to_owned()))
            .or_default()
            .add(row[side].trim(), value)?;
    }

    write_workpaper(&totals, &account_names, selection, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7 || !comprobantes::valid_date(&format!("{}-01", selection.month)) {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    for account in [selection.account_start, selection.account_end] {
        if account.is_empty()
            || account.len() > 8
            || !account.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err("account range must use one to eight digits".into());
        }
    }
    if selection.account_start > selection.account_end {
        return Err("account range start must not be after end".into());
    }
    Ok(())
}

fn write_workpaper(
    totals: &BTreeMap<(String, String), Totals>,
    account_names: &std::collections::HashMap<String, String>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.month,
        selection.currency,
        selection.account_start,
        selection.account_end,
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
    let mut current_source: Option<&str> = None;
    let mut source_total = Totals::default();
    for ((source, destination), amount) in totals {
        if current_source.is_some_and(|current| current != source) {
            write_total(
                &mut writer,
                "source_total",
                current_source.unwrap(),
                source_total,
                account_names,
            )?;
            source_total = Totals::default();
        }
        current_source = Some(source);
        source_total.combine(*amount)?;
        grand_total.combine(*amount)?;
        let source_name = account_names
            .get(source)
            .ok_or_else(|| format!("unknown source account {source}"))?;
        let destination_name = account_names
            .get(destination)
            .ok_or_else(|| format!("unknown destination account {destination}"))?;
        writer.write_record([
            "detail",
            "partial",
            selection.month,
            selection.currency,
            selection.account_start,
            selection.account_end,
            source,
            source_name,
            destination,
            destination_name,
            &money(amount.debit),
            &money(amount.credit),
            &money(amount.net()?),
            "partial",
        ])?;
    }
    if let Some(source) = current_source {
        write_total(
            &mut writer,
            "source_total",
            source,
            source_total,
            account_names,
        )?;
    }
    write_total(&mut writer, "grand_total", "", grand_total, account_names)?;
    writer.flush()?;
    Ok(())
}

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    source: &str,
    total: Totals,
    account_names: &std::collections::HashMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    let name = account_names.get(source).map(String::as_str).unwrap_or("");
    writer.write_record([
        record_type,
        "partial",
        "",
        "",
        "",
        "",
        source,
        name,
        "",
        "",
        &money(total.debit),
        &money(total.credit),
        &money(total.net()?),
        "partial",
    ])?;
    Ok(())
}
