use crate::{
    contabilidad::{comprobantes, consolidacion, plan_de_cuentas},
    vouchers::{cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy)]
pub struct Filters<'a> {
    pub account_start: &'a str,
    pub account_end: &'a str,
}

#[derive(Clone, Copy)]
struct AccountRange<'a> {
    start: Option<&'a str>,
    end: Option<&'a str>,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct DocumentKey {
    account: String,
    annex_type: String,
    annex: String,
    reference_annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    reference_2_type: String,
    reference_2_number: String,
    reference_2_date: String,
    currency: String,
}

type DocumentTotals = BTreeMap<DocumentKey, Totals>;

pub fn pendientes(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cutoff: &str,
    filters: Filters<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    include_cancelled: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (documents, names) = cargar(
        states,
        journal,
        accounts,
        cutoff,
        filters,
        &["3"],
        cost_centers,
        annexes,
        document_types,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "annex_type",
        "annex",
        "reference_annex",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "document_reference_2_type",
        "document_reference_2_number",
        "document_reference_2_date",
        "currency",
        "debit",
        "credit",
        "balance",
        "status",
    ])?;
    for (key, totals) in documents {
        let balance = totals
            .debit
            .checked_sub(totals.credit)
            .ok_or("document balance overflow")?;
        if totals.debit == 0 && totals.credit == 0 || balance == 0 && !include_cancelled {
            continue;
        }
        let name = names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?;
        writer.write_record([
            key.account.as_str(),
            name,
            key.annex_type.as_str(),
            key.annex.as_str(),
            key.reference_annex.as_str(),
            key.document_type.as_str(),
            key.document_number.as_str(),
            key.document_date.as_str(),
            key.due_date.as_str(),
            key.reference_2_type.as_str(),
            key.reference_2_number.as_str(),
            key.reference_2_date.as_str(),
            key.currency.as_str(),
            &money(totals.debit),
            &money(totals.credit),
            &money(balance),
            if balance == 0 { "cancelled" } else { "pending" },
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn saldo_anexo(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cutoff: &str,
    filters: Filters<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (documents, names) = cargar(
        states,
        journal,
        accounts,
        cutoff,
        filters,
        &["2", "3"],
        cost_centers,
        annexes,
        document_types,
    )?;
    let mut annex_totals: BTreeMap<(String, String, String, String), Totals> = BTreeMap::new();
    for (key, totals) in documents {
        let entry = annex_totals
            .entry((key.account, key.annex_type, key.annex, key.currency))
            .or_default();
        entry.debit = entry
            .debit
            .checked_add(totals.debit)
            .ok_or("annex debit total overflow")?;
        entry.credit = entry
            .credit
            .checked_add(totals.credit)
            .ok_or("annex credit total overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "annex_type",
        "annex",
        "currency",
        "debit",
        "credit",
        "balance",
    ])?;
    for ((account, annex_type, annex, currency), totals) in annex_totals {
        let balance = totals
            .debit
            .checked_sub(totals.credit)
            .ok_or("annex balance overflow")?;
        let name = names
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        writer.write_record([
            account.as_str(),
            name,
            annex_type.as_str(),
            annex.as_str(),
            currency.as_str(),
            &money(totals.debit),
            &money(totals.credit),
            &money(balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn cargar(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cutoff: &str,
    filters: Filters<'_>,
    balance_levels: &[&str],
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<(DocumentTotals, HashMap<String, String>), Box<dyn Error>> {
    if !comprobantes::valid_date(cutoff) {
        return Err("cutoff must be YYYY-MM-DD".into());
    }
    let filters = normalize_filters(filters)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts,
        cutoff,
        cost_centers,
        annexes,
        document_types,
    )?;

    let account_data = fs::read(accounts)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let names = account_names(&account_data)?;
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = headers.iter().position(|header| header == "annex");
    let reference_annex = headers
        .iter()
        .position(|header| header == "reference_annex");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let document_date = headers.iter().position(|header| header == "document_date");
    let due_date = headers.iter().position(|header| header == "due_date");
    let reference_2_type = headers
        .iter()
        .position(|header| header == "document_reference_2_type");
    let reference_2_number = headers
        .iter()
        .position(|header| header == "document_reference_2_number");
    let reference_2_date = headers
        .iter()
        .position(|header| header == "document_reference_2_date");
    let mut documents = DocumentTotals::new();
    for row in reader.records() {
        let row = row?;
        if &row[date] > cutoff {
            continue;
        }
        let account_code = &row[account];
        if filters.start.is_some_and(|start| account_code < start)
            || filters.end.is_some_and(|end| account_code > end)
        {
            continue;
        }
        let account_settings = settings
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if !balance_levels.contains(&account_settings.balance_level.as_str()) {
            continue;
        }
        let currency_code = &row[currency];
        if currency_code.is_empty() {
            return Err("currency is required".into());
        }
        let key = DocumentKey {
            account: account_code.to_owned(),
            annex_type: account_settings.annex_type.clone(),
            annex: value(&row, annex),
            reference_annex: value(&row, reference_annex),
            document_type: value(&row, document_type),
            document_number: value(&row, document_number),
            document_date: value(&row, document_date),
            due_date: value(&row, due_date),
            reference_2_type: value(&row, reference_2_type),
            reference_2_number: value(&row, reference_2_number),
            reference_2_date: value(&row, reference_2_date),
            currency: currency_code.to_owned(),
        };
        let totals = documents.entry(key).or_default();
        let amount = cents(&row[amount])?;
        let total = match &row[side] {
            "D" | "+" => &mut totals.debit,
            "H" | "-" => &mut totals.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *total = total.checked_add(amount).ok_or("document total overflow")?;
    }
    Ok((documents, names))
}

fn normalize_filters(filters: Filters<'_>) -> Result<AccountRange<'_>, Box<dyn Error>> {
    let start = normalize_account_bound(filters.account_start)?;
    let end = normalize_account_bound(filters.account_end)?;
    if let (Some(start), Some(end)) = (start, end)
        && start > end
    {
        return Err("account range start must not be after end".into());
    }
    Ok(AccountRange { start, end })
}

fn normalize_account_bound(value: &str) -> Result<Option<&str>, Box<dyn Error>> {
    match value {
        "-" => Ok(None),
        code if !code.is_empty()
            && code.len() <= 8
            && code.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            Ok(Some(code))
        }
        _ => Err("account bound must be - or one to eight digits".into()),
    }
}

fn value(row: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .map(|index| row[index].to_owned())
        .unwrap_or_default()
}

fn account_names(accounts: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(accounts);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        names.insert(row[code].to_owned(), row[name].to_owned());
    }
    Ok(names)
}
