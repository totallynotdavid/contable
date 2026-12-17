use super::{
    asientos_diferencia_cambio::CANDIDATE_HEADERS,
    comprobantes,
    importes::{cents, money},
};
use crate::vouchers::deleted;
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const REPORT_HEADERS: [&str; 29] = [
    "record_type",
    "parity",
    "month",
    "account_start",
    "account_end",
    "line_spacing",
    "detailed",
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "subjournal",
    "voucher",
    "posting_date",
    "memo",
    "sequence",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "original_currency",
    "original_balance",
    "other_currency",
    "other_balance",
];

const IDENTITY_FIELDS: [&str; 10] = [
    "account",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
];

#[derive(Clone, Eq, Hash, PartialEq)]
struct Identity(Vec<String>);

struct Candidate {
    line: usize,
    account: String,
    account_name: String,
    balance_level: String,
    annex_type: String,
    annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    original_currency: String,
    original_balance: String,
    other_currency: String,
    other_balance: String,
    voucher: String,
    amount: i128,
    expected_side: &'static str,
}

struct Posting {
    voucher: String,
    date: String,
    memo: String,
    sequence: String,
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

#[derive(Default)]
struct Totals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Totals {
    fn add(&mut self, posting: &Posting) -> Result<(), Box<dyn Error>> {
        self.mn_debit = self
            .mn_debit
            .checked_add(posting.mn_debit)
            .ok_or("MN debit total overflow")?;
        self.mn_credit = self
            .mn_credit
            .checked_add(posting.mn_credit)
            .ok_or("MN credit total overflow")?;
        self.us_debit = self
            .us_debit
            .checked_add(posting.us_debit)
            .ok_or("US debit total overflow")?;
        self.us_credit = self
            .us_credit
            .checked_add(posting.us_credit)
            .ok_or("US credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    candidates_path: &Path,
    voucher_directory: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    line_spacing: &str,
    detailed: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, account_start, account_end, line_spacing, detailed)?;

    let candidate_data = fs::read(candidates_path)?;
    let mut candidate_reader = csv::Reader::from_reader(candidate_data.as_slice());
    let candidate_headers = candidate_reader.headers()?.clone();
    if candidate_headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!("candidate columns must be {}", CANDIDATE_HEADERS.join(",")).into());
    }
    let candidate_columns = required_columns(&candidate_headers, &CANDIDATE_HEADERS)?;
    let mut candidates = Vec::new();
    let mut candidate_index = HashMap::new();
    for (index, record) in candidate_reader.records().enumerate() {
        let row = record?;
        let line = index + 2;
        if row.len() != candidate_headers.len() {
            return Err(format!("candidate row {line} has the wrong number of fields").into());
        }
        let account = row[candidate_columns["account"]].to_owned();
        if !valid_account(&account) {
            return Err(format!("candidate row {line} has an invalid account").into());
        }
        if account.as_str() < account_start || account.as_str() > account_end {
            continue;
        }
        if row[candidate_columns["account_name"]].trim().is_empty() {
            return Err(format!("candidate row {line} has no account name").into());
        }
        if row.get(candidate_columns["subjournal"]) != Some("55") {
            return Err(format!("candidate row {line} is not from subjournal 55").into());
        }
        let original_currency = row[candidate_columns["original_currency"]].to_owned();
        let other_currency = row[candidate_columns["other_currency"]].to_owned();
        if !matches!(original_currency.as_str(), "MN" | "US")
            || !matches!(other_currency.as_str(), "MN" | "US")
            || original_currency == other_currency
        {
            return Err(format!("candidate row {line} has invalid currency fields").into());
        }
        if cents(&row[candidate_columns["original_balance"]])? != 0 {
            return Err(format!("candidate row {line} has a nonzero original balance").into());
        }
        let residual = cents(&row[candidate_columns["other_balance"]])?;
        if residual == 0 {
            return Err(format!("candidate row {line} has no residual balance").into());
        }
        let identity = Identity(
            IDENTITY_FIELDS
                .iter()
                .map(|field| row[candidate_columns[*field]].to_owned())
                .collect(),
        );
        if candidate_index.contains_key(&identity) {
            return Err(format!("candidate row {line} duplicates a report key").into());
        }
        let voucher = format!(
            "{}{}",
            &month[5..7],
            if other_currency == "US" {
                "0001"
            } else {
                "0002"
            }
        );
        let candidate = Candidate {
            line,
            account,
            account_name: row[candidate_columns["account_name"]].to_owned(),
            balance_level: row[candidate_columns["balance_level"]].to_owned(),
            annex_type: row[candidate_columns["annex_type"]].to_owned(),
            annex: row[candidate_columns["annex"]].to_owned(),
            document_type: row[candidate_columns["document_type"]].to_owned(),
            document_number: row[candidate_columns["document_number"]].to_owned(),
            document_date: row[candidate_columns["document_date"]].to_owned(),
            due_date: row[candidate_columns["due_date"]].to_owned(),
            original_currency,
            original_balance: row[candidate_columns["original_balance"]].to_owned(),
            other_currency,
            other_balance: row[candidate_columns["other_balance"]].to_owned(),
            voucher,
            amount: residual.checked_abs().ok_or("candidate amount overflow")?,
            expected_side: if residual > 0 { "H" } else { "D" },
        };
        candidate_index.insert(identity, candidates.len());
        candidates.push(candidate);
    }

    let mut postings: Vec<Option<Posting>> = std::iter::repeat_with(|| None)
        .take(candidates.len())
        .collect();
    let mut currencies = BTreeMap::new();
    for candidate in &candidates {
        currencies.insert(candidate.other_currency.as_str(), ());
    }
    for currency in currencies.keys() {
        let (number, currency_suffix) = if *currency == "US" {
            ("0001", "us")
        } else {
            ("0002", "mn")
        };
        let voucher = format!("{}{}", &month[5..7], number);
        let path = voucher_directory.join(format!("{voucher}-{currency_suffix}.csv"));
        load_voucher_file(
            &path,
            month,
            &voucher,
            currency,
            &candidate_index,
            &candidates,
            &mut postings,
        )?;
    }

    for (index, posting) in postings.iter().enumerate() {
        if posting.is_none() {
            return Err(format!(
                "candidate row {} has no matching generated voucher detail in {}",
                candidates[index].line, candidates[index].voucher
            )
            .into());
        }
    }

    let printed_rows = candidates
        .iter()
        .zip(postings)
        .map(|(candidate, posting)| {
            Ok((
                candidate,
                posting.ok_or("missing generated voucher detail")?,
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REPORT_HEADERS)?;
    writer.write_record(criteria_row(
        month,
        account_start,
        account_end,
        line_spacing,
        detailed,
    ))?;

    let mut account_totals = BTreeMap::<String, (String, Totals)>::new();
    let mut grand_total = Totals::default();
    for (candidate, posting) in printed_rows {
        let totals = account_totals
            .entry(candidate.account.clone())
            .or_insert_with(|| (candidate.account_name.clone(), Totals::default()));
        totals.1.add(&posting)?;
        grand_total.add(&posting)?;
        writer.write_record(candidate_row(
            candidate,
            &posting,
            month,
            account_start,
            account_end,
            line_spacing,
            detailed,
        ))?;
    }
    for (account, (name, totals)) in &account_totals {
        writer.write_record(total_row(
            "account_total",
            account,
            name,
            &totals,
            month,
            account_start,
            account_end,
            line_spacing,
            detailed,
        ))?;
    }
    writer.write_record(total_row(
        "grand_total",
        "",
        "",
        &grand_total,
        month,
        account_start,
        account_end,
        line_spacing,
        detailed,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn load_voucher_file(
    path: &Path,
    month: &str,
    voucher: &str,
    currency: &str,
    candidate_index: &HashMap<Identity, usize>,
    candidates: &[Candidate],
    postings: &mut [Option<Posting>],
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let columns = required_columns(
        &headers,
        &[
            "date",
            "subjournal",
            "voucher",
            "account",
            "side",
            "mn_amount",
            "us_amount",
        ],
    )?;
    let optional = |field: &str| headers.iter().position(|header| header == field);
    let annex = optional("annex");
    let reference_annex = optional("reference_annex");
    let document_type = optional("document_type");
    let document_number = optional("document_number");
    let document_date = optional("document_date");
    let due_date = optional("due_date");
    let reference_2_type = optional("document_reference_2_type");
    let reference_2_number = optional("document_reference_2_number");
    let reference_2_date = optional("document_reference_2_date");
    let sequence = optional("sequence");
    let memo = optional("memo").or_else(|| optional("glosa"));
    let deleted_column = optional("_deleted");
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("voucher row {line} has the wrong number of fields").into());
        }
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        if row.get(columns["subjournal"]) != Some("55")
            || row.get(columns["voucher"]) != Some(voucher)
        {
            return Err(format!("voucher row {line} has an unexpected voucher key").into());
        }
        let date = &row[columns["date"]];
        if !comprobantes::valid_date(date) || !date.starts_with(month) {
            return Err(format!("voucher row {line} has a date outside {month}").into());
        }
        let mn = optional_cents(&row[columns["mn_amount"]])
            .map_err(|error| format!("voucher row {line}: {error}"))?;
        let us = optional_cents(&row[columns["us_amount"]])
            .map_err(|error| format!("voucher row {line}: {error}"))?;
        let (amount, row_currency) = match (mn, us) {
            (0, amount) if amount > 0 => (amount, "US"),
            (amount, 0) if amount > 0 => (amount, "MN"),
            _ => {
                return Err(format!(
                    "voucher row {line} must contain one positive currency amount"
                )
                .into());
            }
        };
        if row_currency != currency {
            return Err(format!("voucher row {line} is in the wrong currency file").into());
        }
        let identity = Identity(
            [
                row.get(columns["account"]).unwrap_or_default(),
                value_at(&row, annex),
                value_at(&row, reference_annex),
                value_at(&row, document_type),
                value_at(&row, document_number),
                value_at(&row, document_date),
                value_at(&row, due_date),
                value_at(&row, reference_2_type),
                value_at(&row, reference_2_number),
                value_at(&row, reference_2_date),
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        );
        let Some(candidate_index) = candidate_index.get(&identity).copied() else {
            continue;
        };
        let candidate = &candidates[candidate_index];
        let side = row.get(columns["side"]).unwrap_or_default();
        if !matches!(side, "D" | "H") {
            return Err(format!("voucher row {line} has an invalid debit/credit side").into());
        }
        if candidate.voucher != voucher
            || candidate.other_currency != currency
            || candidate.amount != amount
            || candidate.expected_side != side
        {
            return Err(format!(
                "voucher row {line} does not match candidate row {}",
                candidate.line
            )
            .into());
        }
        let debit = side == "D";
        let posting = Posting {
            voucher: voucher.to_owned(),
            date: date.to_owned(),
            memo: value_at(&row, memo).to_owned(),
            sequence: value_at(&row, sequence).to_owned(),
            mn_debit: if currency == "MN" && debit { amount } else { 0 },
            mn_credit: if currency == "MN" && !debit {
                amount
            } else {
                0
            },
            us_debit: if currency == "US" && debit { amount } else { 0 },
            us_credit: if currency == "US" && !debit {
                amount
            } else {
                0
            },
        };
        if postings[candidate_index].is_some() {
            return Err(format!(
                "candidate row {} has multiple generated voucher details",
                candidate.line
            )
            .into());
        }
        postings[candidate_index] = Some(posting);
    }
    Ok(())
}

fn validate_selection(
    month: &str,
    account_start: &str,
    account_end: &str,
    line_spacing: &str,
    detailed: &str,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || !month.is_ascii()
        || !month[..4].bytes().all(|byte| byte.is_ascii_digit())
        || month.as_bytes()[4] != b'-'
        || !month[5..].bytes().all(|byte| byte.is_ascii_digit())
        || !month[5..]
            .parse::<u8>()
            .is_ok_and(|value| (1..=12).contains(&value))
    {
        return Err("month must be YYYY-MM".into());
    }
    if !valid_account(account_start) || !valid_account(account_end) || account_start > account_end {
        return Err("account range must be ordered 1–8 digit account codes".into());
    }
    if !matches!(line_spacing, "1" | "2") {
        return Err("line spacing must be 1 or 2".into());
    }
    if !matches!(detailed, "S" | "N") {
        return Err("detailed must be S or N".into());
    }
    Ok(())
}

fn valid_account(account: &str) -> bool {
    !account.is_empty() && account.len() <= 8 && account.bytes().all(|byte| byte.is_ascii_digit())
}

fn required_columns(
    headers: &csv::StringRecord,
    required: &[&str],
) -> Result<HashMap<String, usize>, Box<dyn Error>> {
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        if header.is_empty() || columns.insert(header.to_owned(), index).is_some() {
            return Err("CSV has empty or duplicate columns".into());
        }
    }
    for field in required {
        if !columns.contains_key(*field) {
            return Err(format!("CSV is missing {field} column").into());
        }
    }
    Ok(columns)
}

fn optional_cents(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        Ok(0)
    } else {
        let value = cents(value)?;
        if value < 0 {
            return Err("currency amount must be nonnegative".into());
        }
        Ok(value)
    }
}

fn value_at<'a>(row: &'a csv::StringRecord, column: Option<usize>) -> &'a str {
    column.and_then(|index| row.get(index)).unwrap_or_default()
}

fn criteria_row(
    month: &str,
    account_start: &str,
    account_end: &str,
    line_spacing: &str,
    detailed: &str,
) -> Vec<String> {
    let mut row = blank_row();
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[3] = account_start.to_owned();
    row[4] = account_end.to_owned();
    row[5] = line_spacing.to_owned();
    row[6] = detailed.to_owned();
    row
}

fn candidate_row(
    candidate: &Candidate,
    posting: &Posting,
    month: &str,
    account_start: &str,
    account_end: &str,
    line_spacing: &str,
    detailed: &str,
) -> Vec<String> {
    let mut row = criteria_row(month, account_start, account_end, line_spacing, detailed);
    row[0] = if detailed == "S" {
        "detail".to_owned()
    } else {
        "document".to_owned()
    };
    row[7] = candidate.account.clone();
    row[8] = candidate.account_name.clone();
    row[9] = candidate.balance_level.clone();
    row[10] = candidate.annex_type.clone();
    row[11] = candidate.annex.clone();
    row[12] = candidate.document_type.clone();
    row[13] = candidate.document_number.clone();
    row[14] = candidate.document_date.clone();
    row[15] = candidate.due_date.clone();
    row[16] = "55".to_owned();
    row[17] = posting.voucher.clone();
    row[18] = posting.date.clone();
    row[19] = posting.memo.clone();
    if detailed == "S" {
        row[20] = posting.sequence.clone();
    }
    row[21] = money(posting.mn_debit);
    row[22] = money(posting.mn_credit);
    row[23] = money(posting.us_debit);
    row[24] = money(posting.us_credit);
    row[25] = candidate.original_currency.clone();
    row[26] = candidate.original_balance.clone();
    row[27] = candidate.other_currency.clone();
    row[28] = candidate.other_balance.clone();
    row
}

fn total_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    totals: &Totals,
    month: &str,
    account_start: &str,
    account_end: &str,
    line_spacing: &str,
    detailed: &str,
) -> Vec<String> {
    let mut row = criteria_row(month, account_start, account_end, line_spacing, detailed);
    row[0] = record_type.to_owned();
    row[7] = account.to_owned();
    row[8] = account_name.to_owned();
    row[21] = money(totals.mn_debit);
    row[22] = money(totals.mn_credit);
    row[23] = money(totals.us_debit);
    row[24] = money(totals.us_credit);
    row
}

fn blank_row() -> Vec<String> {
    vec![String::new(); REPORT_HEADERS.len()]
}
