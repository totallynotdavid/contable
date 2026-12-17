use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 24] = [
    "record_type",
    "parity",
    "month",
    "account_start",
    "account_end",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "date",
    "subjournal",
    "voucher",
    "document_type",
    "document_number",
    "document_date",
    "cost_center",
    "memo",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

struct Account {
    name: String,
    annex_type: String,
}

struct Movement {
    source_row: usize,
    account_name: String,
    annex_type: String,
    annex_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    document_type: String,
    document_number: String,
    document_date: String,
    cost_center: String,
    memo: String,
    currency: String,
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct CurrencyTotals {
    debit: i128,
    credit: i128,
    balance: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn: CurrencyTotals,
    us: CurrencyTotals,
}

impl CurrencyTotals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("annex debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("annex credit total overflow")?;
        self.balance = self
            .balance
            .checked_add(debit)
            .and_then(|balance| balance.checked_sub(credit))
            .ok_or("annex balance overflow")?;
        Ok(())
    }
}

impl Totals {
    fn add(&mut self, currency: &str, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        match currency {
            "MN" => self.mn.add(debit, credit),
            "US" => self.us.add(debit, credit),
            _ => Err("currency must be MN or US".into()),
        }
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    annexes: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, account_start, account_end)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let annex_data = fs::read(annexes)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;

    comprobantes::validate_account_types_with_references(
        &account_data,
        &journal_data,
        cost_center_data.as_deref(),
        Some(&annex_data),
        document_type_data.as_deref(),
    )?;
    let legacy_journal = comprobantes::translate_journal(&journal_data)?;
    let legacy_accounts = comprobantes::translate_accounts(&account_data)?;
    if !vouchers::check_bytes(&legacy_journal, &legacy_accounts, std::io::sink())? {
        return Err("journal contains an unbalanced voucher".into());
    }

    let account_map = load_accounts(&account_data)?;
    if !account_map.contains_key(account_start) || !account_map.contains_key(account_end) {
        return Err("account range endpoints must exist in the chart".into());
    }
    let annex_map = anexos::load_report_identities(&annex_data)?;
    let movements = collect_movements(
        &journal_data,
        &account_map,
        &annex_map,
        month,
        account_start,
        account_end,
    )?;
    write_workpaper(movements, month, account_start, account_end, out)
}

fn validate_selection(
    month: &str,
    account_start: &str,
    account_end: &str,
) -> Result<(), Box<dyn Error>> {
    let period = month.as_bytes();
    if period.len() != 7
        || !period[..4].iter().all(u8::is_ascii_digit)
        || period[4] != b'-'
        || &period[5..] != b"12"
        || &period[..4] == b"0000"
    {
        return Err("month must be a December period in YYYY-12 format".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let account_code = row[code].trim().to_owned();
        let account_name = row[name].trim().to_owned();
        let settings = settings
            .get(&account_code)
            .ok_or_else(|| format!("account {account_code} has no chart settings"))?;
        if accounts
            .insert(
                account_code.clone(),
                Account {
                    name: account_name,
                    annex_type: settings.annex_type.clone(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn collect_movements(
    data: &[u8],
    accounts: &HashMap<String, Account>,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
    month: &str,
    account_start: &str,
    account_end: &str,
) -> Result<BTreeMap<(String, String), Vec<Movement>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let document_type = headers.iter().position(|name| name == "document_type");
    let document_number = headers.iter().position(|name| name == "document_number");
    let document_date = headers.iter().position(|name| name == "document_date");
    let cost_center = headers.iter().position(|name| name == "cost_center");
    let memo = headers.iter().position(|name| name == "memo");
    let is_deleted = headers.iter().position(|name| name == "_deleted");
    let mut grouped = BTreeMap::<(String, String), Vec<Movement>>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let account_code = row[account].trim();
        if account_code < account_start || account_code > account_end {
            continue;
        }
        if !row[date].starts_with(month) {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        let annex_code = row[annex].trim();
        if annex_code.is_empty() {
            continue;
        }
        let account_data = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {}: unknown account {account_code}", index + 2))?;
        if account_data.annex_type.is_empty() {
            return Err(format!(
                "row {}: account {account_code} has no annex type",
                index + 2
            )
            .into());
        }
        let annex_data = annexes
            .get(&(account_data.annex_type.clone(), annex_code.to_owned()))
            .ok_or_else(|| {
                format!(
                    "row {}: unknown annex {} for account {}",
                    index + 2,
                    annex_code,
                    account_code
                )
            })?;
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if value < 0 {
            return Err(format!("row {}: amount must not be negative", index + 2).into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let key = (account_code.to_owned(), annex_code.to_owned());
        grouped.entry(key).or_default().push(Movement {
            source_row: index + 2,
            account_name: account_data.name.clone(),
            annex_type: account_data.annex_type.clone(),
            annex_name: annex_data.name.clone(),
            date: row[date].to_owned(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            document_type: value_at(&row, document_type).to_owned(),
            document_number: value_at(&row, document_number).to_owned(),
            document_date: value_at(&row, document_date).to_owned(),
            cost_center: value_at(&row, cost_center).to_owned(),
            memo: value_at(&row, memo).to_owned(),
            currency: row[currency].trim().to_owned(),
            debit,
            credit,
        });
    }
    Ok(grouped)
}

fn value_at<'a>(row: &'a csv::StringRecord, index: Option<usize>) -> &'a str {
    index.map(|column| &row[column]).unwrap_or("")
}

fn write_workpaper(
    mut movements: BTreeMap<(String, String), Vec<Movement>>,
    month: &str,
    account_start: &str,
    account_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        month,
        account_start,
        account_end,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    for ((account_code, annex_code), group) in &mut movements {
        group.sort_by(|left, right| {
            (&left.date, &left.subjournal, &left.voucher, left.source_row).cmp(&(
                &right.date,
                &right.subjournal,
                &right.voucher,
                right.source_row,
            ))
        });
        let first = group.first().ok_or("annex group has no movements")?;
        let account_name = first.account_name.clone();
        let annex_type = first.annex_type.clone();
        let annex_name = first.annex_name.clone();
        let mut totals = Totals::default();
        for movement in group {
            totals.add(&movement.currency, movement.debit, movement.credit)?;
            writer.write_record([
                "movement".to_owned(),
                "partial".to_owned(),
                month.to_owned(),
                account_start.to_owned(),
                account_end.to_owned(),
                account_code.clone(),
                account_name.clone(),
                annex_type.clone(),
                annex_code.clone(),
                annex_name.clone(),
                movement.date.clone(),
                movement.subjournal.clone(),
                movement.voucher.clone(),
                movement.document_type.clone(),
                movement.document_number.clone(),
                movement.document_date.clone(),
                movement.cost_center.clone(),
                movement.memo.clone(),
                money(if movement.currency == "MN" {
                    movement.debit
                } else {
                    0
                }),
                money(if movement.currency == "MN" {
                    movement.credit
                } else {
                    0
                }),
                money(totals.mn.balance),
                money(if movement.currency == "US" {
                    movement.debit
                } else {
                    0
                }),
                money(if movement.currency == "US" {
                    movement.credit
                } else {
                    0
                }),
                money(totals.us.balance),
            ])?;
        }
        writer.write_record([
            "annex_total",
            "partial",
            month,
            account_start,
            account_end,
            account_code,
            &account_name,
            &annex_type,
            annex_code,
            &annex_name,
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            &money(totals.mn.debit),
            &money(totals.mn.credit),
            &money(totals.mn.balance),
            &money(totals.us.debit),
            &money(totals.us.credit),
            &money(totals.us.balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
