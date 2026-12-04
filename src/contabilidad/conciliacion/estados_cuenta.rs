use crate::{
    contabilidad::{comprobantes::valid_date, cuentas_bancos, tipos_documento},
    vouchers::{cents, money},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(super) const STATEMENT_HEADERS: [&str; 8] = [
    "bank",
    "number",
    "start_date",
    "end_date",
    "balance_date",
    "charges",
    "credits",
    "opening_balance",
];
pub(super) const MOVEMENT_HEADERS: [&str; 8] = [
    "bank",
    "statement",
    "item",
    "date",
    "reference",
    "document_type",
    "document_number",
    "amount",
];
const REPORT_HEADERS: [&str; 12] = [
    "bank",
    "statement",
    "currency",
    "opening_balance",
    "movement_count",
    "charges",
    "charges_from_movements",
    "charge_difference",
    "credits",
    "credits_from_movements",
    "credit_difference",
    "status",
];

pub(super) struct Statement {
    pub(super) bank: String,
    pub(super) number: String,
    pub(super) currency: String,
    pub(super) start_date: String,
    pub(super) end_date: String,
    pub(super) charges: Option<i128>,
    pub(super) credits: Option<i128>,
    pub(super) opening_balance: Option<i128>,
}

#[derive(Clone, Copy, Default)]
struct MovementTotals {
    count: usize,
    charges: i128,
    credits: i128,
}

fn last_day(year: u32, month: u32) -> Option<u32> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => Some(29),
        2 => Some(28),
        _ => None,
    }
}

fn statement_number(value: &str) -> Result<u32, Box<dyn Error>> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("statement number must contain six digits".into());
    }
    let number = value.parse::<u32>()?;
    if number == 0 {
        return Err("statement number cannot be 000000".into());
    }
    Ok(number)
}

fn date(value: &str, row: usize, field: &str) -> Result<(), Box<dyn Error>> {
    if !valid_date(value) {
        return Err(format!("row {row}: invalid {field}").into());
    }
    Ok(())
}

pub(super) fn parse_statements(
    data: &[u8],
    currencies: &BTreeMap<String, String>,
) -> Result<BTreeMap<(String, String), Statement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(STATEMENT_HEADERS) {
        return Err(format!("statement columns must be {}", STATEMENT_HEADERS.join(",")).into());
    }

    let mut statements = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != STATEMENT_HEADERS.len() {
            return Err(format!("row {row_number}: expected eight statement fields").into());
        }
        let bank = row[0].to_owned();
        let number = row[1].to_owned();
        let bank_number =
            statement_number(&number).map_err(|error| format!("row {row_number}: {error}"))?;
        let currency = currencies
            .get(&bank)
            .ok_or_else(|| format!("row {row_number}: unknown bank account {bank}"))?
            .clone();
        if !matches!(currency.as_str(), "MN" | "US") {
            return Err(format!(
                "row {row_number}: bank account {bank} has invalid currency {currency:?}"
            )
            .into());
        }
        date(&row[2], row_number, "start date")?;
        date(&row[3], row_number, "end date")?;
        date(&row[4], row_number, "balance date")?;
        if row[4] != row[3] {
            return Err(format!("row {row_number}: balance date must equal end date").into());
        }

        let (charges, credits, opening_balance) = if bank_number < 100 {
            if row[2] != row[3] {
                return Err(format!(
                    "row {row_number}: initial statement start and end dates must match"
                )
                .into());
            }
            if !row[5].is_empty() || !row[6].is_empty() {
                return Err(format!(
                    "row {row_number}: initial statement charges and credits must be blank"
                )
                .into());
            }
            let opening_balance = cents(&row[7])
                .map_err(|error| format!("row {row_number}: invalid opening balance: {error}"))?;
            (None, None, Some(opening_balance))
        } else {
            if !row[7].is_empty() {
                return Err(format!(
                    "row {row_number}: opening balance is only used by initial statements"
                )
                .into());
            }
            let start = &row[2];
            let end = &row[3];
            let year = start[..4].parse::<u32>()?;
            let month = start[5..7].parse::<u32>()?;
            let end_day = last_day(year, month)
                .ok_or_else(|| format!("row {row_number}: invalid statement month"))?;
            if &start[8..] != "01"
                || &start[..7] != &end[..7]
                || end[8..].parse::<u32>()? != end_day
            {
                return Err(format!(
                    "row {row_number}: monthly statement dates must cover one full calendar month"
                )
                .into());
            }
            let charges = cents(&row[5])
                .map_err(|error| format!("row {row_number}: invalid charges: {error}"))?;
            let credits = cents(&row[6])
                .map_err(|error| format!("row {row_number}: invalid credits: {error}"))?;
            if charges < 0 || credits < 0 {
                return Err(
                    format!("row {row_number}: charges and credits cannot be negative").into(),
                );
            }
            (Some(charges), Some(credits), None)
        };

        let statement = Statement {
            bank: bank.clone(),
            number: number.clone(),
            currency,
            start_date: row[2].to_owned(),
            end_date: row[3].to_owned(),
            charges,
            credits,
            opening_balance,
        };
        if statements
            .insert((bank.clone(), number.clone()), statement)
            .is_some()
        {
            return Err(format!("duplicate bank statement {bank}/{number}").into());
        }
    }
    Ok(statements)
}

fn add_total(total: &mut i128, amount: i128, row: usize) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| format!("row {row}: movement total overflow"))?;
    Ok(())
}

fn summarize_movements(
    data: &[u8],
    statements: &BTreeMap<(String, String), Statement>,
    document_sides: &BTreeMap<String, String>,
) -> Result<BTreeMap<(String, String), MovementTotals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(MOVEMENT_HEADERS) {
        return Err(format!(
            "statement movement columns must be {}",
            MOVEMENT_HEADERS.join(",")
        )
        .into());
    }

    let mut seen_items = HashSet::new();
    let mut totals: BTreeMap<(String, String), MovementTotals> = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != MOVEMENT_HEADERS.len() {
            return Err(format!("row {row_number}: expected eight movement fields").into());
        }
        let bank = row[0].to_owned();
        let number = row[1].to_owned();
        if row[2].is_empty() || !row[2].bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("row {row_number}: item must be a positive integer").into());
        }
        let item = row[2]
            .parse::<u32>()
            .ok()
            .filter(|item| *item > 0)
            .ok_or_else(|| format!("row {row_number}: item must be a positive integer"))?;
        let key = (bank.clone(), number.clone());
        let statement = statements
            .get(&key)
            .ok_or_else(|| format!("row {row_number}: unknown bank statement {bank}/{number}"))?;
        if statement.number.parse::<u32>()? < 100 {
            return Err(
                format!("row {row_number}: initial statements cannot contain movements").into(),
            );
        }
        if !seen_items.insert((bank.clone(), number.clone(), item)) {
            return Err(format!("row {row_number}: duplicate movement item {item}").into());
        }
        let movement_date = &row[3];
        date(movement_date, row_number, "movement date")?;
        if movement_date < statement.start_date.as_str()
            || movement_date > statement.end_date.as_str()
        {
            return Err(format!(
                "row {row_number}: movement date is outside statement {bank}/{number}"
            )
            .into());
        }
        let document_type = &row[5];
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type) {
            return Err(format!(
                "row {row_number}: unsupported bank document type {document_type}"
            )
            .into());
        }
        let side = document_sides.get(document_type).ok_or_else(|| {
            format!("row {row_number}: missing Table 15 document type {document_type}")
        })?;
        let document_number = &row[6];
        if document_number.is_empty() {
            return Err(format!("row {row_number}: document number is required").into());
        }
        if document_type == "CH"
            && (document_number.len() != 4
                || !document_number.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(format!(
                "row {row_number}: cheque document number must contain its last four digits"
            )
            .into());
        }
        let amount =
            cents(&row[7]).map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        if amount <= 0 {
            return Err(format!("row {row_number}: amount must be greater than zero").into());
        }

        let entry = totals.entry(key).or_default();
        entry.count += 1;
        if side == "H" {
            add_total(&mut entry.charges, amount, row_number)?;
        } else {
            add_total(&mut entry.credits, amount, row_number)?;
        }
    }
    Ok(totals)
}

pub fn verificar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    out: impl Write,
) -> Result<bool, Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let statements = parse_statements(&fs::read(statements_path)?, &currencies)?;
    let totals = summarize_movements(&fs::read(movements_path)?, &statements, &document_sides)?;

    let mut balanced = true;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    for (key, statement) in statements {
        let movement_totals = totals.get(&key).copied().unwrap_or_default();
        let (charges, charge_difference, credits, credit_difference, status) =
            match (statement.charges, statement.credits) {
                (Some(charges), Some(credits)) => {
                    let charge_difference = charges - movement_totals.charges;
                    let credit_difference = credits - movement_totals.credits;
                    let matches = charge_difference == 0 && credit_difference == 0;
                    balanced &= matches;
                    (
                        money(charges),
                        money(charge_difference),
                        money(credits),
                        money(credit_difference),
                        if matches { "BALANCED" } else { "DIFFERENCE" },
                    )
                }
                (None, None) => (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "INITIAL",
                ),
                _ => return Err("internal error: incomplete statement totals".into()),
            };
        writer.write_record([
            statement.bank,
            statement.number,
            statement.currency,
            statement.opening_balance.map(money).unwrap_or_default(),
            movement_totals.count.to_string(),
            charges,
            money(movement_totals.charges),
            charge_difference,
            credits,
            money(movement_totals.credits),
            credit_difference,
            status.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(balanced)
}
