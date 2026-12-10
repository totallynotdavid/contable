use crate::{
    contabilidad::{balance_comprobacion, comprobantes, subdiarios},
    vouchers::{self, cents, column, money},
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "date",
    "subjournal",
    "subjournal_name",
    "voucher",
    "account",
    "account_name",
    "cost_center",
    "document_type",
    "document_number",
    "document_date",
    "memo",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "month",
    "filter_subjournal",
    "filter_voucher_start",
    "filter_voucher_end",
    "filter_spacing",
    "currency",
];

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    subjournals: &Path,
    month: &str,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    spacing: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    if subjournal.is_empty() {
        return Err("subjournal is required".into());
    }
    if voucher_start.is_empty() || voucher_end.is_empty() {
        return Err("voucher range endpoints are required".into());
    }
    if voucher_start > voucher_end {
        return Err("voucher start must not be greater than voucher end".into());
    }
    if !matches!(spacing, "1" | "2") {
        return Err("spacing must be 1 or 2 lines".into());
    }

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters::default(),
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let subjournal_names = subdiarios::load_names(subjournals)?;
    let subjournal_name = subjournal_names
        .get(subjournal)
        .ok_or_else(|| format!("unknown subjournal {subjournal}"))?;
    let account_names = load_account_names(accounts)?;
    let mut movements = load_movements(
        journal,
        &account_names,
        month,
        subjournal,
        voucher_start,
        voucher_end,
    )?;
    movements.sort_by(|left, right| {
        (&left.voucher, left.source_row).cmp(&(&right.voucher, right.source_row))
    });

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[17] = month.to_owned();
    criteria[18] = subjournal.to_owned();
    criteria[19] = voucher_start.to_owned();
    criteria[20] = voucher_end.to_owned();
    criteria[21] = spacing.to_owned();
    criteria[22] = "MN,US".to_owned();
    writer.write_record(criteria)?;

    let mut general = CurrencyTotals::default();
    let mut voucher = CurrencyTotals::default();
    for (index, movement) in movements.iter().enumerate() {
        let account_name = account_names
            .get(&movement.account)
            .ok_or_else(|| format!("unknown account {}", movement.account))?;
        write_movement(
            &mut writer,
            movement,
            subjournal,
            subjournal_name,
            account_name,
            month,
            voucher_start,
            voucher_end,
            spacing,
        )?;
        voucher.add(
            movement.currency.as_str(),
            movement.side.as_str(),
            movement.amount,
        )?;
        let voucher_ends = movements
            .get(index + 1)
            .is_none_or(|next| next.voucher != movement.voucher);
        if voucher_ends {
            write_total(&mut writer, "voucher_total", &movement.voucher, &voucher)?;
            general.add_totals(&voucher)?;
            voucher = CurrencyTotals::default();
        }
    }
    write_total(&mut writer, "general_total", "", &general)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

struct Movement {
    source_row: usize,
    date: String,
    voucher: String,
    account: String,
    cost_center: String,
    document_type: String,
    document_number: String,
    document_date: String,
    memo: String,
    currency: String,
    side: String,
    amount: i128,
}

#[derive(Default)]
struct CurrencyTotals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl CurrencyTotals {
    fn add(&mut self, currency: &str, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match (currency, side) {
            ("MN", "D" | "+") => &mut self.mn_debit,
            ("MN", "H" | "-") => &mut self.mn_credit,
            ("US", "D" | "+") => &mut self.us_debit,
            ("US", "H" | "-") => &mut self.us_credit,
            _ => return Err("invalid currency or debit/credit side".into()),
        };
        *total = total.checked_add(amount).ok_or("voucher total overflow")?;
        Ok(())
    }

    fn add_totals(&mut self, totals: &Self) -> Result<(), Box<dyn Error>> {
        self.mn_debit = self
            .mn_debit
            .checked_add(totals.mn_debit)
            .ok_or("general MN debit total overflow")?;
        self.mn_credit = self
            .mn_credit
            .checked_add(totals.mn_credit)
            .ok_or("general MN credit total overflow")?;
        self.us_debit = self
            .us_debit
            .checked_add(totals.us_debit)
            .ok_or("general US debit total overflow")?;
        self.us_credit = self
            .us_credit
            .checked_add(totals.us_credit)
            .ok_or("general US credit total overflow")?;
        Ok(())
    }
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
    let number = (bytes[5] - b'0') * 10 + bytes[6] - b'0';
    if !(1..=12).contains(&number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn load_account_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let account = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[account].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        if names
            .insert(row[account].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[account]).into());
        }
    }
    Ok(names)
}

fn load_movements(
    path: &Path,
    account_names: &HashMap<String, String>,
    month: &str,
    selected_subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let cost_center = headers.iter().position(|header| header == "cost_center");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let document_date = headers.iter().position(|header| header == "document_date");
    let memo = headers.iter().position(|header| header == "memo");
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row[date].get(..7) != Some(month) || &row[subjournal] != selected_subjournal {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if row[voucher].is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        if &row[voucher] < voucher_start || &row[voucher] > voucher_end {
            continue;
        }
        let account_code = &row[account];
        if !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let document_date_value = value_at(&row, document_date);
        if !document_date_value.is_empty() && !comprobantes::valid_date(document_date_value) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let row_currency = &row[currency];
        if !matches!(row_currency, "MN" | "US") {
            return Err(format!("row {row_number}: unsupported currency {row_currency}").into());
        }
        let row_side = &row[side];
        if !matches!(row_side, "D" | "H" | "+" | "-") {
            return Err(format!("row {row_number}: invalid debit/credit side").into());
        }
        movements.push(Movement {
            source_row: row_number,
            date: row[date].to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            cost_center: value_at(&row, cost_center).to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: document_date_value.to_owned(),
            memo: value_at(&row, memo).to_owned(),
            currency: row_currency.to_owned(),
            side: row_side.to_owned(),
            amount: cents(&row[amount])?,
        });
    }
    Ok(movements)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map_or("", |index| &row[index])
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    movement: &Movement,
    subjournal: &str,
    subjournal_name: &str,
    account_name: &str,
    month: &str,
    voucher_start: &str,
    voucher_end: &str,
    spacing: &str,
) -> Result<(), Box<dyn Error>> {
    let mut amounts = CurrencyTotals::default();
    amounts.add(&movement.currency, &movement.side, movement.amount)?;
    writer.write_record([
        "movement".to_owned(),
        "partial".to_owned(),
        movement.date.clone(),
        subjournal.to_owned(),
        subjournal_name.to_owned(),
        movement.voucher.clone(),
        movement.account.clone(),
        account_name.to_owned(),
        movement.cost_center.clone(),
        movement.document_type.clone(),
        movement.document_number.clone(),
        movement.document_date.clone(),
        movement.memo.clone(),
        money(amounts.mn_debit),
        money(amounts.mn_credit),
        money(amounts.us_debit),
        money(amounts.us_credit),
        month.to_owned(),
        subjournal.to_owned(),
        voucher_start.to_owned(),
        voucher_end.to_owned(),
        spacing.to_owned(),
        movement.currency.clone(),
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    voucher: &str,
    totals: &CurrencyTotals,
) -> Result<(), Box<dyn Error>> {
    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = record_type.to_owned();
    record[1] = "partial".to_owned();
    record[5] = voucher.to_owned();
    record[13] = money(totals.mn_debit);
    record[14] = money(totals.mn_credit);
    record[15] = money(totals.us_debit);
    record[16] = money(totals.us_credit);
    writer.write_record(record)?;
    Ok(())
}
