use crate::{
    contabilidad::{
        comprobantes,
        cuentas_bancos::{self, BankAccountDetails},
    },
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 22] = [
    "record_type",
    "bank",
    "bank_description",
    "ledger_account",
    "account_name",
    "voucher_date",
    "document_date",
    "document_type",
    "document_number",
    "subjournal",
    "voucher",
    "memo",
    "currency",
    "side",
    "income",
    "expense",
    "filter_date_start",
    "filter_date_end",
    "filter_bank_start",
    "filter_bank_end",
    "filter_order",
    "filter_show_zero",
];

#[derive(Clone, Copy)]
enum Order {
    DocumentDate,
    DocumentType,
    VoucherDate,
}

impl Order {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "document-date" => Ok(Self::DocumentDate),
            "document-type" => Ok(Self::DocumentType),
            "voucher-date" => Ok(Self::VoucherDate),
            _ => Err("order must be document-date, document-type, or voucher-date".into()),
        }
    }
}

struct Bank {
    code: String,
    description: String,
    ledger_account: String,
    account_name: String,
}

struct Movement {
    source_row: usize,
    bank: String,
    bank_description: String,
    ledger_account: String,
    account_name: String,
    voucher_date: String,
    document_date: String,
    document_type: String,
    document_number: String,
    subjournal: String,
    voucher: String,
    memo: String,
    currency: String,
    side: String,
    income: i128,
    expense: i128,
}

type Totals = (i128, i128);

pub fn emit(
    journal: &Path,
    accounts: &Path,
    bank_accounts: &Path,
    date_start: &str,
    date_end: &str,
    bank_start: &str,
    bank_end: &str,
    order: &str,
    show_zero: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(date_start) || !comprobantes::valid_date(date_end) {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if date_start > date_end {
        return Err("date start must not be after date end".into());
    }
    validate_bank_code(bank_start)?;
    validate_bank_code(bank_end)?;
    if bank_start > bank_end {
        return Err("bank start must not be after bank end".into());
    }
    let order_name = order;
    let order = Order::parse(order_name)?;
    let show_zero_setting = show_zero;
    let show_zero = match show_zero_setting {
        "S" => true,
        "N" => false,
        _ => return Err("show-zero must be S or N".into()),
    };

    let account_names = load_account_names(&fs::read(accounts)?)?;
    let mut selected_banks = BTreeMap::new();
    for detail in cuentas_bancos::load_report_accounts(bank_accounts)? {
        if detail.code.as_str() < bank_start || detail.code.as_str() > bank_end {
            continue;
        }
        if detail.ledger_account.is_empty() {
            return Err(format!("bank account {} has no ledger account", detail.code).into());
        }
        let account_name = account_names
            .get(&detail.ledger_account)
            .ok_or_else(|| format!("unknown ledger account {}", detail.ledger_account))?
            .clone();
        let bank = Bank::from_detail(detail, account_name);
        selected_banks.insert(bank.code.clone(), bank);
    }

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let document_date = optional_column(&headers, "document_date")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut movements = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&record, deleted_column, row_number)? {
            continue;
        }
        let voucher_date = record[date].to_owned();
        if !comprobantes::valid_date(&voucher_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let source_document_date = value(&record, document_date).to_owned();
        if !source_document_date.is_empty() && !comprobantes::valid_date(&source_document_date) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let bank_code = &record[annex];
        let Some(bank) = selected_banks.get(bank_code) else {
            continue;
        };
        if voucher_date.as_str() < date_start || voucher_date.as_str() > date_end {
            continue;
        }
        if record[account] != bank.ledger_account {
            continue;
        }
        let side = match &record[side] {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let amount =
            cents(&record[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if amount == 0 && !show_zero {
            continue;
        }
        if record[currency].is_empty()
            || record[subjournal].is_empty()
            || record[voucher].is_empty()
        {
            return Err(format!("row {row_number}: missing currency or voucher key").into());
        }
        movements.push(Movement {
            source_row: row_number,
            bank: bank.code.clone(),
            bank_description: bank.description.clone(),
            ledger_account: bank.ledger_account.clone(),
            account_name: bank.account_name.clone(),
            voucher_date,
            document_date: source_document_date,
            document_type: value(&record, document_type).to_owned(),
            document_number: value(&record, document_number).to_owned(),
            subjournal: record[subjournal].to_owned(),
            voucher: record[voucher].to_owned(),
            memo: value(&record, memo).to_owned(),
            currency: record[currency].to_owned(),
            side: side.to_owned(),
            income: if side == "D" { amount } else { 0 },
            expense: if side == "H" { amount } else { 0 },
        });
    }
    sort_movements(&mut movements, order);

    let mut bank_totals: BTreeMap<(String, String), Totals> = BTreeMap::new();
    let mut grand_totals: BTreeMap<String, Totals> = BTreeMap::new();
    for movement in &movements {
        add_totals(
            bank_totals
                .entry((movement.bank.clone(), movement.currency.clone()))
                .or_default(),
            movement.income,
            movement.expense,
        )?;
        add_totals(
            grand_totals.entry(movement.currency.clone()).or_default(),
            movement.income,
            movement.expense,
        )?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[16] = date_start.to_owned();
    criteria[17] = date_end.to_owned();
    criteria[18] = bank_start.to_owned();
    criteria[19] = bank_end.to_owned();
    criteria[20] = order_name.to_owned();
    criteria[21] = show_zero_setting.to_owned();
    writer.write_record(criteria)?;
    for movement in &movements {
        write_movement(&mut writer, movement)?;
    }
    for ((bank_code, currency), (income, expense)) in &bank_totals {
        let bank = &selected_banks[bank_code];
        write_total(&mut writer, "bank_total", bank, currency, *income, *expense)?;
    }
    for (currency, (income, expense)) in &grand_totals {
        write_total(
            &mut writer,
            "grand_total",
            &Bank {
                code: String::new(),
                description: String::new(),
                ledger_account: String::new(),
                account_name: String::new(),
            },
            currency,
            *income,
            *expense,
        )?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

impl Bank {
    fn from_detail(detail: BankAccountDetails, account_name: String) -> Self {
        Self {
            code: detail.code,
            description: detail.description,
            ledger_account: detail.ledger_account,
            account_name,
        }
    }
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let found = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate journal column {name}").into());
    }
    Ok(found)
}

fn value(record: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map_or("", |index| &record[index])
}

fn validate_bank_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("bank codes must contain one to eight letters or digits".into());
    }
    Ok(())
}

fn sort_movements(movements: &mut [Movement], order: Order) {
    movements.sort_by(|left, right| {
        let bank_order = left.bank.cmp(&right.bank);
        if bank_order != std::cmp::Ordering::Equal {
            return bank_order;
        }
        let report_order = match order {
            Order::DocumentDate => (
                &left.document_date,
                &left.document_type,
                &left.document_number,
            )
                .cmp(&(
                    &right.document_date,
                    &right.document_type,
                    &right.document_number,
                )),
            Order::DocumentType => (
                &left.document_type,
                &left.document_number,
                &left.document_date,
            )
                .cmp(&(
                    &right.document_type,
                    &right.document_number,
                    &right.document_date,
                )),
            Order::VoucherDate => (
                &left.voucher_date,
                &left.document_type,
                &left.document_number,
            )
                .cmp(&(
                    &right.voucher_date,
                    &right.document_type,
                    &right.document_number,
                )),
        };
        report_order.then_with(|| left.source_row.cmp(&right.source_row))
    });
}

fn add_totals(totals: &mut Totals, income: i128, expense: i128) -> Result<(), Box<dyn Error>> {
    totals.0 = totals
        .0
        .checked_add(income)
        .ok_or("income total overflow")?;
    totals.1 = totals
        .1
        .checked_add(expense)
        .ok_or("expense total overflow")?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    movement: &Movement,
) -> Result<(), Box<dyn Error>> {
    let income = money(movement.income);
    let expense = money(movement.expense);
    writer.write_record([
        "movement",
        &movement.bank,
        &movement.bank_description,
        &movement.ledger_account,
        &movement.account_name,
        &movement.voucher_date,
        &movement.document_date,
        &movement.document_type,
        &movement.document_number,
        &movement.subjournal,
        &movement.voucher,
        &movement.memo,
        &movement.currency,
        &movement.side,
        &income,
        &expense,
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    bank: &Bank,
    currency: &str,
    income: i128,
    expense: i128,
) -> Result<(), Box<dyn Error>> {
    let income = money(income);
    let expense = money(expense);
    writer.write_record([
        record_type,
        &bank.code,
        &bank.description,
        &bank.ledger_account,
        &bank.account_name,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        currency,
        "",
        &income,
        &expense,
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    Ok(())
}
