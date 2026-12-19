use crate::{
    contabilidad::importes::money,
    contabilidad::{comprobantes::JournalAmounts, plan_de_cuentas, subdiarios},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "currency",
    "month",
    "subjournal_start",
    "subjournal_end",
    "digits",
    "heading_mode",
    "split_by_subjournal",
    "subjournal",
    "subjournal_name",
    "account",
    "account_name",
    "debit",
    "credit",
];

#[derive(Default, Clone, Copy)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("journal line has an invalid debit/credit side".into()),
        };
        *total = total.checked_add(amount).ok_or("account total overflow")?;
        Ok(())
    }

    fn combine(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Criteria<'a> {
    currency: &'a str,
    month: &'a str,
    subjournal_start: &'a str,
    subjournal_end: &'a str,
    digits: &'a str,
    heading_mode: &'a str,
    split_by_subjournal: bool,
}

struct AccountMovement {
    name: String,
    totals: Totals,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    currency: &str,
    month: &str,
    subjournal_start: &str,
    subjournal_end: &str,
    digits: &str,
    heading_mode: &str,
    split_by_subjournal: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(
        currency,
        month,
        subjournal_start,
        subjournal_end,
        digits,
        heading_mode,
        split_by_subjournal,
    )?;

    let subjournal_data = fs::read(subjournals)?;
    let valid_subjournals = subdiarios::codigos_validos(&subjournal_data)?;
    let subjournal_names = load_subjournal_names(&subjournal_data)?;
    for code in [subjournal_start, subjournal_end] {
        if !valid_subjournals.contains(code) {
            return Err(format!("unknown subjournal {code}").into());
        }
    }
    let account_names = plan_de_cuentas::load_active_account_names(&fs::read(accounts)?)?;
    let digits_count = digits.parse::<usize>()?;

    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let deleted = headers.iter().position(|name| name == "_deleted");
    let mut grouped = BTreeMap::<(String, String), AccountMovement>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted, row_number)? {
            continue;
        }
        let subjournal_code = row[subjournal].trim();
        if subjournal_code < subjournal_start || subjournal_code > subjournal_end {
            continue;
        }
        if !journal_amounts.has_amount_for_currency_trimmed(&row, currency) {
            continue;
        }
        let voucher_date = row[date].trim();
        if !crate::contabilidad::comprobantes::valid_date(voucher_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if &voucher_date[..7] != month {
            continue;
        }
        if !valid_subjournals.contains(subjournal_code)
            && !subdiarios::is_system_code(subjournal_code)
        {
            return Err(format!("row {row_number}: unknown subjournal {subjournal_code}").into());
        }
        let account_code = row[account].trim();
        if account_code.is_empty() || !account_code.is_ascii() {
            return Err(format!("journal row {row_number} has an invalid account code").into());
        }
        let Some(full_name) = account_names.get(account_code) else {
            return Err(
                format!("journal row {row_number} has unknown account {account_code}").into(),
            );
        };
        let group_account = account_code.chars().take(digits_count).collect::<String>();
        let name = account_names
            .get(&group_account)
            .cloned()
            .unwrap_or_else(|| {
                if group_account == account_code {
                    full_name.clone()
                } else {
                    String::new()
                }
            });
        let entry = grouped
            .entry((subjournal_code.to_owned(), group_account))
            .or_insert_with(|| AccountMovement {
                name: name.clone(),
                totals: Totals::default(),
            });
        if entry.name != name {
            return Err(format!(
                "subjournal {subjournal_code} account group has conflicting names"
            )
            .into());
        }
        entry
            .totals
            .add(
                &row[side],
                journal_amounts
                    .amount_for_currency_if_present_trimmed(&row, currency, row_number)?
                    .ok_or_else(|| {
                        format!("journal row {row_number} has no selected currency amount")
                    })?,
            )
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
    }

    write_workpaper(
        &grouped,
        &subjournal_names,
        Criteria {
            currency,
            month,
            subjournal_start,
            subjournal_end,
            digits,
            heading_mode,
            split_by_subjournal: split_by_subjournal == "S",
        },
        out,
    )
}

fn validate_selection(
    currency: &str,
    month: &str,
    subjournal_start: &str,
    subjournal_end: &str,
    digits: &str,
    heading_mode: &str,
    split_by_subjournal: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !valid_month(month) {
        return Err("month must be YYYY-MM".into());
    }
    validate_subjournal_code(subjournal_start)?;
    validate_subjournal_code(subjournal_end)?;
    if subjournal_start > subjournal_end {
        return Err("subjournal start must not be greater than end".into());
    }
    if !matches!(digits, "2" | "3" | "12") {
        return Err("account digits must be 2, 3, or 12".into());
    }
    if !matches!(heading_mode, "standard" | "5.1") {
        return Err("heading mode must be standard or 5.1".into());
    }
    if !matches!(split_by_subjournal, "S" | "N") {
        return Err("split-by-subjournal must be S or N".into());
    }
    Ok(())
}

fn valid_month(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..].iter().all(u8::is_ascii_digit)
        && &bytes[..4] != b"0000"
        && value[5..]
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

fn validate_subjournal_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 2 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one or two letters or digits".into());
    }
    Ok(())
}

fn load_subjournal_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let code_value = row[code].trim();
        let name_value = row[name].trim();
        if code_value.is_empty() || name_value.is_empty() {
            return Err(format!("subjournal row {row_number} has no code or name").into());
        }
        if names
            .insert(code_value.to_owned(), name_value.to_owned())
            .is_some()
        {
            return Err(format!("duplicate subjournal {code_value}").into());
        }
    }
    Ok(names)
}

fn write_workpaper(
    grouped: &BTreeMap<(String, String), AccountMovement>,
    names: &HashMap<String, String>,
    criteria: Criteria<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    write_row(
        &mut writer,
        "criteria",
        "",
        "",
        "",
        "",
        Totals::default(),
        criteria,
    )?;

    let mut grand_total = Totals::default();
    let mut current_subjournal = String::new();
    let mut current_total = Totals::default();
    for ((subjournal, account), movement) in grouped {
        if !current_subjournal.is_empty() && current_subjournal != *subjournal {
            write_row(
                &mut writer,
                "subjournal_total",
                &current_subjournal,
                names
                    .get(&current_subjournal)
                    .map(String::as_str)
                    .unwrap_or(""),
                "",
                "",
                current_total,
                criteria,
            )?;
            grand_total.combine(current_total)?;
            current_total = Totals::default();
        }
        if current_subjournal != *subjournal {
            write_row(
                &mut writer,
                "subjournal_header",
                subjournal,
                names.get(subjournal).map(String::as_str).unwrap_or(""),
                "",
                "",
                Totals::default(),
                criteria,
            )?;
            current_subjournal = subjournal.clone();
        }
        write_row(
            &mut writer,
            "account",
            subjournal,
            names.get(subjournal).map(String::as_str).unwrap_or(""),
            account,
            &movement.name,
            movement.totals,
            criteria,
        )?;
        current_total.combine(movement.totals)?;
    }
    if !current_subjournal.is_empty() {
        write_row(
            &mut writer,
            "subjournal_total",
            &current_subjournal,
            names
                .get(&current_subjournal)
                .map(String::as_str)
                .unwrap_or(""),
            "",
            "",
            current_total,
            criteria,
        )?;
        grand_total.combine(current_total)?;
    }
    write_row(
        &mut writer,
        "grand_total",
        "",
        "",
        "",
        "",
        grand_total,
        criteria,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn write_row(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    subjournal: &str,
    subjournal_name: &str,
    account: &str,
    account_name: &str,
    totals: Totals,
    criteria: Criteria<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = criteria.currency.to_owned();
    row[3] = criteria.month.to_owned();
    row[4] = criteria.subjournal_start.to_owned();
    row[5] = criteria.subjournal_end.to_owned();
    row[6] = criteria.digits.to_owned();
    row[7] = criteria.heading_mode.to_owned();
    row[8] = if criteria.split_by_subjournal {
        "S"
    } else {
        "N"
    }
    .to_owned();
    row[9] = subjournal.to_owned();
    row[10] = subjournal_name.to_owned();
    row[11] = account.to_owned();
    row[12] = account_name.to_owned();
    row[13] = money(totals.debit);
    row[14] = money(totals.credit);
    writer.write_record(row)?;
    Ok(())
}
