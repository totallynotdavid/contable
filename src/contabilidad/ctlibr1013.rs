use crate::{
    contabilidad::ctlibr101::{self, Rubric},
    contabilidad::importes::{cents, money},
    vouchers::{column, deleted},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 12] = [
    "record_type",
    "period",
    "currency",
    "rubric",
    "name",
    "calculation_type",
    "movement_debit",
    "movement_credit",
    "balance",
    "formula",
    "value",
    "scope",
];

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("cost-register total overflow")?;
        Ok(())
    }

    fn balance(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "cost-register balance overflow".into())
    }
}

pub fn emitir(
    rubric_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    month: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let rubrics = ctlibr101::load(rubric_path)?;
    let accounts = load_account_codes(accounts_path)?;
    validate_rubrics(&rubrics, &accounts)?;
    let activity = load_activity(&fs::read(journal_path)?, month, currency, &accounts)?;
    let values = evaluate_rubrics(&rubrics, &activity)?;
    write_workpaper(&rubrics, &values, month, currency, out)
}

fn validate_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&(usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0')))
    {
        return Err("month must be YYYY-MM".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn load_account_codes(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let mut accounts = HashSet::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty() || !accounts.insert(row[code].to_owned()) {
            return Err(format!("empty or duplicate account code {}", &row[code]).into());
        }
    }
    Ok(accounts)
}

fn validate_rubrics(rubrics: &[Rubric], accounts: &HashSet<String>) -> Result<(), Box<dyn Error>> {
    for rubric in rubrics {
        if rubric.calculation_type != "FIL" || rubric.accounts == "*" {
            continue;
        }
        for account in rubric.accounts.split('|') {
            if !accounts.contains(account) {
                return Err(format!(
                    "cost rubric {} references unknown account {account}",
                    rubric.code
                )
                .into());
            }
        }
    }
    Ok(())
}

fn load_activity(
    data: &[u8],
    month: &str,
    currency: &str,
    accounts: &HashSet<String>,
) -> Result<HashMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut activity = HashMap::<(String, String), Totals>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        let date_value = &row[date];
        if !date_value.starts_with(month) {
            continue;
        }
        if !crate::contabilidad::comprobantes::valid_date(date_value) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &row[row_currency] != currency {
            if !matches!(&row[row_currency], "MN" | "US") {
                return Err(format!("row {}: unsupported currency", index + 2).into());
            }
            continue;
        }
        let account_code = &row[account];
        if !accounts.contains(account_code) {
            return Err(format!("row {}: unknown account {account_code}", index + 2).into());
        }
        if !matches!(&row[side], "D" | "H" | "+" | "-") {
            return Err(format!("row {}: invalid debit/credit side", index + 2).into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        activity
            .entry((row[subjournal].to_owned(), account_code.to_owned()))
            .or_default()
            .add(&row[side], value)?;
    }
    Ok(activity)
}

fn evaluate_rubrics(
    rubrics: &[Rubric],
    activity: &HashMap<(String, String), Totals>,
) -> Result<HashMap<String, RubricResult>, Box<dyn Error>> {
    let mut results = HashMap::<String, RubricResult>::new();
    let mut values = HashMap::<String, i128>::new();
    for rubric in rubrics {
        let mut totals = Totals::default();
        let mut formula_value = None;
        if rubric.calculation_type == "FIL" {
            for ((subjournal, account), activity_totals) in activity {
                if code_matches(&rubric.subjournals, subjournal)
                    && code_matches(&rubric.accounts, account)
                {
                    totals.debit = totals
                        .debit
                        .checked_add(activity_totals.debit)
                        .ok_or("cost-register debit overflow")?;
                    totals.credit = totals
                        .credit
                        .checked_add(activity_totals.credit)
                        .ok_or("cost-register credit overflow")?;
                }
            }
            values.insert(rubric.code.clone(), totals.balance()?);
        } else {
            let value = evaluate_formula(&rubric.formula, &values)
                .map_err(|error| format!("cost rubric {} formula: {error}", rubric.code))?;
            values.insert(rubric.code.clone(), value);
            formula_value = Some(value);
        }
        results.insert(
            rubric.code.clone(),
            RubricResult {
                totals,
                formula_value,
            },
        );
    }
    Ok(results)
}

pub(crate) fn evaluate_formula(
    formula: &str,
    values: &HashMap<String, i128>,
) -> Result<i128, Box<dyn Error>> {
    FormulaParser::new(formula, values).evaluate()
}

fn code_matches(filter: &str, code: &str) -> bool {
    filter == "*" || filter.split('|').any(|candidate| candidate == code)
}

struct RubricResult {
    totals: Totals,
    formula_value: Option<i128>,
}

struct FormulaParser<'a> {
    chars: Vec<char>,
    position: usize,
    values: &'a HashMap<String, i128>,
}

impl<'a> FormulaParser<'a> {
    fn new(source: &str, values: &'a HashMap<String, i128>) -> Self {
        Self {
            chars: source.chars().collect(),
            position: 0,
            values,
        }
    }

    fn evaluate(mut self) -> Result<i128, Box<dyn Error>> {
        let value = self.expression()?;
        self.skip_space();
        if self.position != self.chars.len() {
            return Err("unexpected formula input".into());
        }
        Ok(value)
    }

    fn expression(&mut self) -> Result<i128, Box<dyn Error>> {
        let mut value = self.term()?;
        loop {
            self.skip_space();
            match self.peek() {
                Some('+') => {
                    self.position += 1;
                    value = value
                        .checked_add(self.term()?)
                        .ok_or("cost-register formula overflow")?;
                }
                Some('-') => {
                    self.position += 1;
                    value = value
                        .checked_sub(self.term()?)
                        .ok_or("cost-register formula overflow")?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn term(&mut self) -> Result<i128, Box<dyn Error>> {
        let mut value = self.factor()?;
        loop {
            self.skip_space();
            match self.peek() {
                Some('*') => {
                    self.position += 1;
                    let product = value
                        .checked_mul(self.factor()?)
                        .ok_or("cost-register formula overflow")?;
                    value = divide_rounded(product, 100)?;
                }
                Some('/') => {
                    self.position += 1;
                    let divisor = self.factor()?;
                    let numerator = value
                        .checked_mul(100)
                        .ok_or("cost-register formula overflow")?;
                    value = divide_rounded(numerator, divisor)?;
                }
                _ => return Ok(value),
            }
        }
    }

    fn factor(&mut self) -> Result<i128, Box<dyn Error>> {
        self.skip_space();
        match self.peek() {
            Some('+') => {
                self.position += 1;
                self.factor()
            }
            Some('-') => {
                self.position += 1;
                self.factor()?
                    .checked_neg()
                    .ok_or_else(|| "cost-register formula overflow".into())
            }
            Some('(') => {
                self.position += 1;
                let value = self.expression()?;
                self.skip_space();
                if self.peek() != Some(')') {
                    return Err("missing closing parenthesis".into());
                }
                self.position += 1;
                Ok(value)
            }
            Some(character) if character.is_ascii_alphanumeric() || character == '.' => self.atom(),
            _ => Err("expected a rubric code or number".into()),
        }
    }

    fn atom(&mut self) -> Result<i128, Box<dyn Error>> {
        let start = self.position;
        while matches!(self.peek(), Some(character) if character.is_ascii_alphanumeric() || character == '.')
        {
            self.position += 1;
        }
        let token: String = self.chars[start..self.position].iter().collect();
        if let Some(value) = self.values.get(&token) {
            return Ok(*value);
        }
        parse_decimal(&token)
            .ok_or_else(|| format!("unknown rubric or invalid number {token}").into())
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(character) if character.is_whitespace()) {
            self.position += 1;
        }
    }
}

fn parse_decimal(value: &str) -> Option<i128> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    if fraction.len() > 2
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = if whole.is_empty() {
        0
    } else {
        whole.parse::<i128>().ok()?
    };
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i128>().ok()?.checked_mul(10)?,
        _ => fraction.parse::<i128>().ok()?,
    };
    whole.checked_mul(100)?.checked_add(fraction)
}

fn divide_rounded(numerator: i128, denominator: i128) -> Result<i128, Box<dyn Error>> {
    if denominator == 0 {
        return Err("division by zero".into());
    }
    let quotient = numerator
        .checked_div(denominator)
        .ok_or("cost-register formula overflow")?;
    let remainder = numerator
        .checked_rem(denominator)
        .ok_or("cost-register formula overflow")?;
    let abs_remainder = remainder.unsigned_abs();
    let abs_denominator = denominator.unsigned_abs();
    let half = abs_denominator / 2 + abs_denominator % 2;
    if abs_remainder < half {
        return Ok(quotient);
    }
    if (numerator < 0) ^ (denominator < 0) {
        quotient
            .checked_sub(1)
            .ok_or_else(|| "cost-register formula overflow".into())
    } else {
        quotient
            .checked_add(1)
            .ok_or_else(|| "cost-register formula overflow".into())
    }
}

fn write_workpaper(
    rubrics: &[Rubric],
    results: &HashMap<String, RubricResult>,
    month: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria", month, currency, "", "", "", "", "", "", "", "", "partial",
    ])?;
    for rubric in rubrics {
        let result = &results[&rubric.code];
        let balance = result.totals.balance()?;
        let formula_value = result.formula_value.map(money).unwrap_or_default();
        writer.write_record([
            "detail".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            rubric.code.clone(),
            rubric.name.clone(),
            rubric.calculation_type.clone(),
            if rubric.calculation_type == "FIL" {
                money(result.totals.debit)
            } else {
                String::new()
            },
            if rubric.calculation_type == "FIL" {
                money(result.totals.credit)
            } else {
                String::new()
            },
            if rubric.calculation_type == "FIL" {
                money(balance)
            } else {
                String::new()
            },
            rubric.formula.clone(),
            formula_value,
            "partial".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
