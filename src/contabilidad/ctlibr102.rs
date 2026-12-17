use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctlibr101, ctlibr1013},
    vouchers::{column, deleted},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 20] = [
    "record_type",
    "year",
    "currency",
    "rubric",
    "name",
    "calculation_type",
    "formula",
    "month_01",
    "month_02",
    "month_03",
    "month_04",
    "month_05",
    "month_06",
    "month_07",
    "month_08",
    "month_09",
    "month_10",
    "month_11",
    "month_12",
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
            .ok_or("monthly cost total overflow")?;
        Ok(())
    }

    fn balance(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "monthly cost balance overflow".into())
    }
}

type Activity = HashMap<(u8, String, String), Totals>;

pub fn emitir(
    rubric_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    year: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(year, currency)?;
    let rubrics = ctlibr101::load(rubric_path)?;
    let values = calcular_valores_mensuales(&rubrics, journal_path, accounts_path, year, currency)?;
    write_workpaper(&rubrics, &values, year, currency, out)
}

pub(crate) fn calcular_valores_mensuales(
    rubrics: &[ctlibr101::Rubric],
    journal_path: &Path,
    accounts_path: &Path,
    year: &str,
    currency: &str,
) -> Result<HashMap<String, [i128; 12]>, Box<dyn Error>> {
    let accounts = load_account_codes(accounts_path)?;
    validate_rubrics(rubrics, &accounts)?;
    let activity = load_activity(&fs::read(journal_path)?, year, currency, &accounts)?;
    evaluate_rubrics(rubrics, &activity)
}

pub(crate) fn validate_selection(year: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be YYYY".into());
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

fn validate_rubrics(
    rubrics: &[ctlibr101::Rubric],
    accounts: &HashSet<String>,
) -> Result<(), Box<dyn Error>> {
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
    year: &str,
    currency: &str,
    accounts: &HashSet<String>,
) -> Result<Activity, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut activity = Activity::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        let date_value = &row[date];
        if !date_value.starts_with(year) {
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
        let month = date_value[5..7]
            .parse::<u8>()
            .map_err(|_| format!("row {}: invalid voucher month", index + 2))?;
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        activity
            .entry((month, row[subjournal].to_owned(), account_code.to_owned()))
            .or_default()
            .add(&row[side], value)?;
    }
    Ok(activity)
}

fn evaluate_rubrics(
    rubrics: &[ctlibr101::Rubric],
    activity: &Activity,
) -> Result<HashMap<String, [i128; 12]>, Box<dyn Error>> {
    let mut results = HashMap::<String, [i128; 12]>::new();
    for month in 1..=12 {
        let mut values = HashMap::<String, i128>::new();
        for rubric in rubrics {
            let value = if rubric.calculation_type == "FIL" {
                let mut totals = Totals::default();
                for ((row_month, subjournal, account), row_totals) in activity {
                    if *row_month == month
                        && code_matches(&rubric.subjournals, subjournal)
                        && code_matches(&rubric.accounts, account)
                    {
                        totals.debit = totals
                            .debit
                            .checked_add(row_totals.debit)
                            .ok_or("monthly cost debit overflow")?;
                        totals.credit = totals
                            .credit
                            .checked_add(row_totals.credit)
                            .ok_or("monthly cost credit overflow")?;
                    }
                }
                totals.balance()?
            } else {
                ctlibr1013::evaluate_formula(&rubric.formula, &values)
                    .map_err(|error| format!("cost rubric {} formula: {error}", rubric.code))?
            };
            values.insert(rubric.code.clone(), value);
            results.entry(rubric.code.clone()).or_default()[usize::from(month - 1)] = value;
        }
    }
    Ok(results)
}

fn code_matches(filter: &str, code: &str) -> bool {
    filter == "*" || filter.split('|').any(|candidate| candidate == code)
}

fn write_workpaper(
    rubrics: &[ctlibr101::Rubric],
    values: &HashMap<String, [i128; 12]>,
    year: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec!["criteria".to_owned(), year.to_owned(), currency.to_owned()];
    criteria.resize(HEADERS.len() - 1, String::new());
    criteria.push("partial".to_owned());
    writer.write_record(criteria)?;
    for rubric in rubrics {
        let mut row = vec![
            "detail".to_owned(),
            year.to_owned(),
            currency.to_owned(),
            rubric.code.clone(),
            rubric.name.clone(),
            rubric.calculation_type.clone(),
            rubric.formula.clone(),
        ];
        for value in values[&rubric.code] {
            row.push(money(value));
        }
        row.push("partial".to_owned());
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
