pub use crate::contabilidad::honorarios_plame::generar;

use super::{comprobantes, consolidacion, honorarios, plan_de_cuentas};
use crate::contabilidad::{importes::cents, moneda::MonedaAsiento};
use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{Date, Month};

const CANDIDATE_HEADERS: [&str; 12] = [
    "provider_ruc",
    "annex_type",
    "annex",
    "document_type",
    "series",
    "number",
    "issue_date",
    "payment_date",
    "currency",
    "payable_account",
    "settlement_subjournal",
    "settlement_voucher",
];

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct ReceiptKey {
    provider_ruc: String,
    annex_type: String,
    annex: String,
    document_type: String,
    series: String,
    number: String,
    issue_date: String,
    currency: String,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ReceiptReference {
    annex_type: String,
    annex: String,
    document_type: String,
    series: String,
    number: String,
    issue_date: String,
    currency: String,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ReceiptReferenceWithoutSeries {
    annex_type: String,
    annex: String,
    document_type: String,
    number: String,
    issue_date: String,
    currency: String,
}

struct ReceiptArchive {
    exact: HashMap<ReceiptReference, ReceiptKey>,
    without_series: HashMap<ReceiptReferenceWithoutSeries, Vec<ReceiptKey>>,
}

impl From<&ReceiptKey> for ReceiptReference {
    fn from(key: &ReceiptKey) -> Self {
        Self {
            annex_type: key.annex_type.clone(),
            annex: key.annex.clone(),
            document_type: key.document_type.clone(),
            series: key.series.clone(),
            number: key.number.clone(),
            issue_date: key.issue_date.clone(),
            currency: key.currency.clone(),
        }
    }
}

impl From<&ReceiptKey> for ReceiptReferenceWithoutSeries {
    fn from(key: &ReceiptKey) -> Self {
        Self {
            annex_type: key.annex_type.clone(),
            annex: key.annex.clone(),
            document_type: key.document_type.clone(),
            number: key.number.clone(),
            issue_date: key.issue_date.clone(),
            currency: key.currency.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct SettlementKey {
    receipt: ReceiptKey,
    account: String,
}

struct Movement {
    date: String,
    row_number: usize,
    subjournal: String,
    voucher: String,
    side: String,
    amount: i128,
}

struct FinalizedState {
    date: String,
    status: String,
}

struct Candidate {
    key: ReceiptKey,
    payable_account: String,
    payment_date: String,
    settlement_subjournal: String,
    settlement_voucher: String,
}

fn month_end(period: &str) -> Result<(String, String), Box<dyn Error>> {
    if period.len() != 6 || !period.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("period must use YYYYMM".into());
    }
    let year = period[..4].parse::<i32>()?;
    let month_number = period[4..].parse::<u8>()?;
    if !(1..=12).contains(&month_number) {
        return Err("period month must be between 01 and 12".into());
    }
    let month = Month::try_from(month_number)?;
    let first_next_month = if month == Month::December {
        Date::from_calendar_date(
            year.checked_add(1).ok_or("period year overflow")?,
            Month::January,
            1,
        )?
    } else {
        Date::from_calendar_date(year, Month::try_from(month_number + 1)?, 1)?
    };
    let last = first_next_month
        .previous_day()
        .ok_or("invalid period end date")?;
    Ok((
        format!("{}-{}-01", &period[..4], &period[4..]),
        last.to_string(),
    ))
}

fn text(record: &csv::StringRecord, index: Option<usize>) -> String {
    index
        .and_then(|index| record.get(index))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn is_deleted(record: &csv::StringRecord, column: Option<usize>) -> Result<bool, Box<dyn Error>> {
    match column {
        Some(column) => Ok(deleted(&record[column])?),
        None => Ok(false),
    }
}

fn read_receipts(path: &Path) -> Result<ReceiptArchive, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let indexes = [
        "HO_RUCTRA",
        "HO_VANEXO",
        "HO_CODANE",
        "HO_TIPDOC",
        "HO_SERDOC",
        "HO_NUMDOC",
        "HO_FECDOC",
        "HO_CODMON",
    ]
    .map(|name| column(&headers, name))
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut exact = HashMap::new();
    let mut without_series = HashMap::<ReceiptReferenceWithoutSeries, Vec<ReceiptKey>>::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!(
                "honorarios archive row {row_number} has the wrong number of fields"
            )
            .into());
        }
        if is_deleted(&record, deleted_column)? {
            continue;
        }
        let key = ReceiptKey {
            provider_ruc: text(&record, Some(indexes[0])),
            annex_type: text(&record, Some(indexes[1])),
            annex: text(&record, Some(indexes[2])),
            document_type: text(&record, Some(indexes[3])),
            series: text(&record, Some(indexes[4])),
            number: text(&record, Some(indexes[5])),
            issue_date: text(&record, Some(indexes[6])),
            currency: text(&record, Some(indexes[7])),
        };
        if key.annex_type != "H" || key.annex.is_empty() || key.provider_ruc.is_empty() {
            continue;
        }
        if key.document_type.is_empty()
            || key.number.is_empty()
            || !comprobantes::valid_date(&key.issue_date)
            || !matches!(key.currency.as_str(), "MN" | "US")
        {
            return Err(format!(
                "honorarios archive row {row_number} has an incomplete receipt reference"
            )
            .into());
        }
        let reference = ReceiptReference::from(&key);
        if exact.insert(reference, key.clone()).is_some() {
            return Err(format!(
                "honorarios archive has duplicate receipt reference on row {row_number}"
            )
            .into());
        }
        without_series
            .entry(ReceiptReferenceWithoutSeries::from(&key))
            .or_default()
            .push(key);
    }
    Ok(ReceiptArchive {
        exact,
        without_series,
    })
}

fn read_states(path: &Path) -> Result<HashMap<(String, String), FinalizedState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let mut states = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "voucher state row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        let date_value = row[date].to_owned();
        if !comprobantes::valid_date(&date_value) || !matches!(&row[status], "P" | "F") {
            return Err(format!(
                "voucher state row {} has an invalid date or status",
                index + 2
            )
            .into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("voucher state row {} has an empty key", index + 2).into());
        }
        if states
            .insert(
                key,
                FinalizedState {
                    date: date_value,
                    status: row[status].to_owned(),
                },
            )
            .is_some()
        {
            return Err("duplicate voucher status".into());
        }
    }
    Ok(states)
}

fn settlement_candidates(
    end_date: &str,
    receipts: &ReceiptArchive,
    states: &HashMap<(String, String), FinalizedState>,
    journal_path: &Path,
    account_currencies: &HashMap<String, String>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<Vec<Candidate>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = headers.iter().position(|header| header == "annex");
    let reference_annex = headers
        .iter()
        .position(|header| header == "reference_annex");
    let document_type = column(&headers, "document_type")?;
    let document_series = headers
        .iter()
        .position(|header| header == "document_series");
    let document_number = column(&headers, "document_number")?;
    let document_date = column(&headers, "document_date")?;
    let reference_2_type = headers
        .iter()
        .position(|header| header == "document_reference_2_type");
    let reference_2_number = headers
        .iter()
        .position(|header| header == "document_reference_2_number");
    let reference_2_date = headers
        .iter()
        .position(|header| header == "document_reference_2_date");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = BTreeMap::<SettlementKey, Vec<Movement>>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of fields").into());
        }
        if is_deleted(&row, deleted_column)? {
            continue;
        }
        let date_value = &row[date];
        if !comprobantes::valid_date(date_value) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if date_value > end_date {
            continue;
        }
        let status_key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let Some(state) = states.get(&status_key) else {
            continue;
        };
        if state.status != "F" || state.date != date_value {
            continue;
        }
        let account_code = &row[account];
        let Some(account_currency) = account_currencies.get(account_code) else {
            continue;
        };
        let Some(settings) = account_settings.get(account_code) else {
            return Err(format!("unknown honorarios payable account {account_code}").into());
        };
        let annex_code = text(&row, annex);
        let reference_annex_code = text(&row, reference_annex);
        let has_provider = (settings.annex_type == "H" && !annex_code.is_empty())
            || (settings.reference_annex_type == "H" && !reference_annex_code.is_empty());
        if !has_provider {
            continue;
        }
        let document_type_value = &row[document_type];
        let series_value = text(&row, document_series);
        let number_value = &row[document_number];
        let issue_date_value = &row[document_date];
        let currency_value = &row[currency];
        if !comprobantes::valid_date(issue_date_value)
            || currency_value != account_currency
            || !matches!(currency_value, "MN" | "US")
        {
            continue;
        }
        let reference = |annex: &str| ReceiptReference {
            annex_type: "H".to_owned(),
            annex: annex.to_owned(),
            document_type: document_type_value.to_owned(),
            series: series_value.clone(),
            number: number_value.to_owned(),
            issue_date: issue_date_value.to_owned(),
            currency: currency_value.to_owned(),
        };
        let mut matched_receipt = if settings.annex_type == "H" {
            receipts.exact.get(&reference(&annex_code))
        } else {
            None
        };
        if matched_receipt.is_none() && settings.reference_annex_type == "H" {
            matched_receipt = receipts.exact.get(&reference(&reference_annex_code));
        }
        if matched_receipt.is_none() {
            let secondary_type = text(&row, reference_2_type);
            let secondary_number = text(&row, reference_2_number);
            let secondary_date = text(&row, reference_2_date);
            if !secondary_type.is_empty()
                && !secondary_number.is_empty()
                && comprobantes::valid_date(&secondary_date)
            {
                let secondary_reference = |annex: &str| ReceiptReferenceWithoutSeries {
                    annex_type: "H".to_owned(),
                    annex: annex.to_owned(),
                    document_type: secondary_type.clone(),
                    number: secondary_number.clone(),
                    issue_date: secondary_date.clone(),
                    currency: currency_value.to_owned(),
                };
                let mut matches = if settings.annex_type == "H" {
                    receipts
                        .without_series
                        .get(&secondary_reference(&annex_code))
                } else {
                    None
                };
                if matches.is_none() && settings.reference_annex_type == "H" {
                    matches = receipts
                        .without_series
                        .get(&secondary_reference(&reference_annex_code));
                }
                if let Some(matches) = matches {
                    if matches.len() > 1 {
                        return Err(format!(
                            "journal row {row_number} second document reference matches multiple honorarios receipts"
                        )
                        .into());
                    }
                    matched_receipt = matches.first();
                }
            }
        }
        let Some(receipt) = matched_receipt else {
            continue;
        };
        let value = cents(&row[amount])?;
        if value < 0 {
            return Err(format!("journal row {row_number} has a negative amount").into());
        }
        if !matches!(&row[side], "D" | "+" | "H" | "-") {
            return Err(format!("journal row {row_number} has an invalid side").into());
        }
        movements
            .entry(SettlementKey {
                receipt: receipt.clone(),
                account: account_code.to_owned(),
            })
            .or_default()
            .push(Movement {
                date: date_value.to_owned(),
                row_number,
                subjournal: row[subjournal].to_owned(),
                voucher: row[voucher].to_owned(),
                side: row[side].to_owned(),
                amount: value,
            });
    }

    let mut accounts_by_receipt = BTreeMap::<ReceiptKey, BTreeSet<String>>::new();
    for key in movements.keys() {
        accounts_by_receipt
            .entry(key.receipt.clone())
            .or_default()
            .insert(key.account.clone());
    }
    if let Some((receipt, _)) = accounts_by_receipt
        .iter()
        .find(|(_, accounts)| accounts.len() > 1)
    {
        return Err(format!(
            "receipt {}/{} {} {}/{} appears in multiple honorarios payable accounts",
            receipt.provider_ruc,
            receipt.annex,
            receipt.document_type,
            receipt.series,
            receipt.number
        )
        .into());
    }

    let mut candidates = BTreeMap::<ReceiptKey, Vec<Candidate>>::new();
    for (key, mut rows) in movements {
        rows.sort_by(|left, right| {
            (&left.date, left.row_number).cmp(&(&right.date, right.row_number))
        });
        let mut balance = 0_i128;
        let mut settlement = None;
        for row in rows {
            let previous = balance;
            let signed_amount = match row.side.as_str() {
                "D" | "+" => row.amount.checked_neg().ok_or("balance overflow")?,
                "H" | "-" => row.amount,
                _ => unreachable!(),
            };
            balance = balance
                .checked_add(signed_amount)
                .ok_or("payable balance overflow")?;
            if previous > 0 && balance == 0 && row.date.starts_with(&end_date[..7]) {
                settlement = Some((row.date, row.subjournal, row.voucher));
            }
        }
        if balance == 0
            && let Some((payment_date, settlement_subjournal, settlement_voucher)) = settlement
        {
            candidates
                .entry(key.receipt.clone())
                .or_default()
                .push(Candidate {
                    key: key.receipt,
                    payable_account: key.account,
                    payment_date,
                    settlement_subjournal,
                    settlement_voucher,
                });
        }
    }

    let mut output = Vec::new();
    for (receipt, candidates) in candidates {
        if candidates.len() != 1 {
            return Err(format!(
                "receipt {}/{} {} {}/{} settles across multiple payable accounts",
                receipt.provider_ruc,
                receipt.annex,
                receipt.document_type,
                receipt.series,
                receipt.number
            )
            .into());
        }
        output.push(candidates.into_iter().next().ok_or("missing candidate")?);
    }
    Ok(output)
}

pub fn candidatos(
    period: &str,
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    settings_path: &Path,
    archive_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (start_date, end_date) = month_end(period)?;
    let account_data = fs::read(accounts_path)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let honorarios_settings = honorarios::parse(&fs::read(settings_path)?)?;
    let mut account_currencies = HashMap::new();
    for ((section, account), currency) in honorarios_settings {
        if section != "cuenta-honorario" {
            continue;
        }
        let currency = MonedaAsiento::from_code(&currency)
            .ok_or_else(|| format!("honorario account {account} has no MN or US currency"))?;
        let account_config = account_settings
            .get(&account)
            .ok_or_else(|| format!("unknown honorario account {account}"))?;
        if account_config.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::P
            || (account_config.annex_type != "H" && account_config.reference_annex_type != "H")
        {
            return Err(format!(
                "honorario account {account} must be a payable account linked to H annexes"
            )
            .into());
        }
        if account_config
            .reference_currency
            .is_some_and(|chart_currency| chart_currency != currency)
        {
            return Err(
                format!("honorario account {account} has a conflicting chart currency").into(),
            );
        }
        account_currencies.insert(account, currency.code().to_owned());
    }
    if account_currencies.is_empty() {
        return Err("honorarios settings have no payable accounts".into());
    }

    let receipts = read_receipts(archive_path)?;
    let states = read_states(states_path)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states_path,
        journal_path,
        accounts_path,
        &end_date,
        None,
        None,
        None,
    )?;
    let candidates = settlement_candidates(
        &end_date,
        &receipts,
        &states,
        journal_path,
        &account_currencies,
        &account_settings,
    )?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(CANDIDATE_HEADERS)?;
    for candidate in candidates {
        if candidate.payment_date < start_date {
            continue;
        }
        writer.write_record([
            candidate.key.provider_ruc.as_str(),
            candidate.key.annex_type.as_str(),
            candidate.key.annex.as_str(),
            candidate.key.document_type.as_str(),
            candidate.key.series.as_str(),
            candidate.key.number.as_str(),
            candidate.key.issue_date.as_str(),
            candidate.payment_date.as_str(),
            candidate.key.currency.as_str(),
            candidate.payable_account.as_str(),
            candidate.settlement_subjournal.as_str(),
            candidate.settlement_voucher.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
