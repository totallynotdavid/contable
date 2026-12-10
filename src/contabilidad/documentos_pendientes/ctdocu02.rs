use super::{
    DocumentKey, Filters, Totals, cargar, cents, column, normalize_annex_bound, normalize_filters,
    plan_de_cuentas, value,
};
use crate::{
    contabilidad::{anexos, comprobantes},
    vouchers::{journal_row_is_deleted, money},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 29] = [
    "record_type",
    "parity",
    "cutoff_date",
    "document_selection",
    "include_reference_annex",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "reference_2_type",
    "reference_2_number",
    "reference_2_date",
    "currency",
    "debit",
    "credit",
    "balance",
    "status",
    "provision_date",
    "cancellation_date",
    "report_code",
    "annex_type_filter",
    "annex_start",
    "annex_end",
];

#[derive(Clone, Copy)]
pub enum DocumentSelection {
    PendingAccounting,
    PendingForRegularization,
    Pending,
    PendingAndCancelled,
}

impl DocumentSelection {
    fn label(self) -> &'static str {
        match self {
            Self::PendingAccounting => "pendientes-contable",
            Self::PendingForRegularization => "pendientes-regularizar",
            Self::Pending => "pendientes",
            Self::PendingAndCancelled => "pendientes-y-cancelados",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub report_code: &'static str,
    pub cutoff_date: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub document_selection: DocumentSelection,
    pub include_reference_annex: bool,
    pub annex_type_filter: Option<&'a str>,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
}

#[derive(Clone, Default)]
struct History {
    provision_date: Option<String>,
    cancellation_date: Option<String>,
    balance: i128,
}

struct Detail {
    key: DocumentKey,
    totals: Totals,
    history: History,
    account_name: String,
    annex_name: String,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cost_centers: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let filters = Filters {
        account_start: selection.account_start,
        account_end: selection.account_end,
    };
    let (documents, names) = cargar(
        states,
        journal,
        accounts,
        selection.cutoff_date,
        filters,
        &["3"],
        cost_centers,
        annexes_path,
        document_types,
    )?;
    let history = load_history(journal, accounts, selection)?;
    let annex_identities = if let Some(path) = annexes_path {
        Some(anexos::load_report_identities(&fs::read(path)?)?)
    } else {
        None
    };
    let mut details = Vec::new();
    for (key, totals) in documents {
        let balance = document_balance(&totals)?;
        if totals.debit == 0 && totals.credit == 0 {
            continue;
        }
        if selection
            .annex_type_filter
            .is_some_and(|annex_type| key.annex_type != annex_type)
            || selection.annex_start != "-" && key.annex.as_str() < selection.annex_start
            || selection.annex_end != "-" && key.annex.as_str() > selection.annex_end
        {
            continue;
        }
        let document_history = history.get(&key).cloned().unwrap_or_default();
        if document_history.balance != balance {
            return Err(format!(
                "document history balance mismatch for {}",
                key.document_number
            )
            .into());
        }
        let regularized = balance == 0
            && document_history
                .provision_date
                .as_ref()
                .zip(document_history.cancellation_date.as_ref())
                .is_some_and(|(provision, cancellation)| provision != cancellation);
        if !selected(
            selection.report_code,
            selection.document_selection,
            balance,
            regularized,
        ) {
            continue;
        }
        let account_name = names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?
            .clone();
        let annex_name = annex_identities
            .as_ref()
            .and_then(|identities| identities.get(&(key.annex_type.clone(), key.annex.clone())))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        details.push(Detail {
            key,
            totals,
            history: document_history,
            account_name,
            annex_name,
        });
    }
    details.sort_by(|left, right| left.key.cmp(&right.key));
    write_report(out, &details, selection)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.report_code, "CTDOCU02" | "CTDOCU03" | "CTDOCU16") {
        return Err("report code must be CTDOCU02, CTDOCU03, or CTDOCU16".into());
    }
    if selection.report_code == "CTDOCU03" && selection.annex_type_filter.is_none() {
        return Err("CTDOCU03 requires an annex type".into());
    }
    if !comprobantes::valid_date(selection.cutoff_date) {
        return Err("cutoff date must be YYYY-MM-DD".into());
    }
    normalize_filters(Filters {
        account_start: selection.account_start,
        account_end: selection.account_end,
    })?;
    let annex_start = normalize_annex_bound(selection.annex_start)?;
    let annex_end = normalize_annex_bound(selection.annex_end)?;
    if let (Some(start), Some(end)) = (annex_start, annex_end)
        && start > end
    {
        return Err("annex range start must not be after end".into());
    }
    if let Some(annex_type) = selection.annex_type_filter
        && (annex_type.len() != 1 || !annex_type.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err("annex type must be one alphanumeric character".into());
    }
    Ok(())
}

fn selected(
    report_code: &str,
    selection: DocumentSelection,
    balance: i128,
    regularized: bool,
) -> bool {
    match selection {
        DocumentSelection::PendingAccounting => balance != 0,
        DocumentSelection::PendingForRegularization => regularized,
        DocumentSelection::Pending => {
            balance != 0 || matches!(report_code, "CTDOCU02" | "CTDOCU03") && regularized
        }
        DocumentSelection::PendingAndCancelled => true,
    }
}

fn load_history(
    journal: &Path,
    accounts: &Path,
    selection: Selection<'_>,
) -> Result<BTreeMap<DocumentKey, History>, Box<dyn Error>> {
    let range = normalize_filters(Filters {
        account_start: selection.account_start,
        account_end: selection.account_end,
    })?;
    let account_data = fs::read(accounts)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut vouchers = BTreeMap::<(DocumentKey, String, String, String), Totals>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let posting_date = &row[date];
        if posting_date > selection.cutoff_date {
            continue;
        }
        let account_code = &row[account];
        if range.start.is_some_and(|start| account_code < start)
            || range.end.is_some_and(|end| account_code > end)
        {
            continue;
        }
        let account_settings = settings
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if account_settings.balance_level != "3" {
            continue;
        }
        let currency_code = &row[currency];
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("unsupported document currency {currency_code:?}").into());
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
        let totals = vouchers
            .entry((
                key,
                posting_date.to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ))
            .or_default();
        let amount = cents(&row[amount])?;
        let target = match &row[side] {
            "D" | "+" => &mut totals.debit,
            "H" | "-" => &mut totals.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *target = target.checked_add(amount).ok_or("voucher total overflow")?;
    }

    let mut movements = BTreeMap::<DocumentKey, Vec<(String, Totals)>>::new();
    for ((key, date, _, _), totals) in vouchers {
        movements.entry(key).or_default().push((date, totals));
    }
    let mut histories = BTreeMap::new();
    for (key, events) in movements {
        let mut balance = 0i128;
        let mut history = History::default();
        for (date, totals) in events {
            let change = document_balance(&totals)?;
            let next = balance
                .checked_add(change)
                .ok_or("document history overflow")?;
            if balance == 0 && next != 0 {
                history.provision_date = Some(date.clone());
                history.cancellation_date = None;
            } else if balance != 0 && next == 0 {
                history.cancellation_date = Some(date.clone());
            }
            balance = next;
        }
        history.balance = balance;
        histories.insert(key, history);
    }
    Ok(histories)
}

fn write_report(
    out: impl Write,
    details: &[Detail],
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_record(selection))?;
    let mut annex_totals = BTreeMap::<(String, String, String, String), Totals>::new();
    let mut account_totals = BTreeMap::<(String, String), Totals>::new();
    let mut currency_totals = BTreeMap::<String, Totals>::from([
        ("MN".to_owned(), Totals::default()),
        ("US".to_owned(), Totals::default()),
    ]);
    for detail in details {
        let balance = document_balance(&detail.totals)?;
        let status = if balance == 0 { "cancelled" } else { "pending" };
        writer.write_record(detail_record(detail, selection, status)?)?;
        add_totals(
            annex_totals
                .entry((
                    detail.key.account.clone(),
                    detail.key.annex_type.clone(),
                    detail.key.annex.clone(),
                    detail.key.currency.clone(),
                ))
                .or_default(),
            &detail.totals,
        )?;
        add_totals(
            account_totals
                .entry((detail.key.account.clone(), detail.key.currency.clone()))
                .or_default(),
            &detail.totals,
        )?;
        add_totals(
            currency_totals
                .entry(detail.key.currency.clone())
                .or_default(),
            &detail.totals,
        )?;
    }
    for ((account, annex_type, annex, currency), totals) in annex_totals {
        let key = details
            .iter()
            .find(|detail| {
                detail.key.account == account
                    && detail.key.annex_type == annex_type
                    && detail.key.annex == annex
                    && detail.key.currency == currency
            })
            .ok_or("missing annex subtotal detail")?;
        writer.write_record(subtotal_record(
            "annex_total",
            selection,
            &account,
            &key.account_name,
            &annex_type,
            &annex,
            &key.annex_name,
            &currency,
            &totals,
        )?)?;
    }
    for ((account, currency), totals) in account_totals {
        let name = details
            .iter()
            .find(|detail| detail.key.account == account)
            .map(|detail| detail.account_name.as_str())
            .ok_or("missing account subtotal detail")?;
        writer.write_record(subtotal_record(
            "account_total",
            selection,
            &account,
            name,
            "",
            "",
            "",
            &currency,
            &totals,
        )?)?;
    }
    for (currency, totals) in currency_totals {
        writer.write_record(subtotal_record(
            "grand_total",
            selection,
            "",
            "",
            "",
            "",
            "",
            &currency,
            &totals,
        )?)?;
    }
    writer.flush()?;
    Ok(())
}

fn criteria_record(selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        selection.cutoff_date.to_owned(),
        selection.document_selection.label().to_owned(),
        if selection.include_reference_annex {
            "true".to_owned()
        } else {
            "false".to_owned()
        },
    ];
    row.resize(HEADERS.len(), String::new());
    row[25] = selection.report_code.to_owned();
    row[26] = selection.annex_type_filter.unwrap_or("").to_owned();
    row[27] = if selection.annex_start == "-" {
        String::new()
    } else {
        selection.annex_start.to_owned()
    };
    row[28] = if selection.annex_end == "-" {
        String::new()
    } else {
        selection.annex_end.to_owned()
    };
    row
}

fn detail_record(
    detail: &Detail,
    selection: Selection<'_>,
    status: &str,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = criteria_record(selection);
    row[0] = "detail".to_owned();
    row[5] = detail.key.account.clone();
    row[6] = detail.account_name.clone();
    row[7] = detail.key.annex_type.clone();
    row[8] = detail.key.annex.clone();
    row[9] = detail.annex_name.clone();
    if selection.include_reference_annex {
        row[10] = detail.key.reference_annex.clone();
    }
    row[11] = detail.key.document_type.clone();
    row[12] = detail.key.document_number.clone();
    row[13] = detail.key.document_date.clone();
    row[14] = detail.key.due_date.clone();
    row[15] = detail.key.reference_2_type.clone();
    row[16] = detail.key.reference_2_number.clone();
    row[17] = detail.key.reference_2_date.clone();
    row[18] = detail.key.currency.clone();
    row[19] = money(detail.totals.debit);
    row[20] = money(detail.totals.credit);
    row[21] = money(document_balance(&detail.totals)?);
    row[22] = status.to_owned();
    row[23] = detail.history.provision_date.clone().unwrap_or_default();
    row[24] = detail.history.cancellation_date.clone().unwrap_or_default();
    Ok(row)
}

#[allow(clippy::too_many_arguments)]
fn subtotal_record(
    record_type: &str,
    selection: Selection<'_>,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    currency: &str,
    totals: &Totals,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = criteria_record(selection);
    row[0] = record_type.to_owned();
    row[5] = account.to_owned();
    row[6] = account_name.to_owned();
    row[7] = annex_type.to_owned();
    row[8] = annex.to_owned();
    row[9] = annex_name.to_owned();
    row[18] = currency.to_owned();
    row[19] = money(totals.debit);
    row[20] = money(totals.credit);
    row[21] = money(document_balance(totals)?);
    Ok(row)
}

fn document_balance(totals: &Totals) -> Result<i128, Box<dyn Error>> {
    totals
        .debit
        .checked_sub(totals.credit)
        .ok_or_else(|| "document balance overflow".into())
}

fn add_totals(target: &mut Totals, source: &Totals) -> Result<(), Box<dyn Error>> {
    target.debit = target
        .debit
        .checked_add(source.debit)
        .ok_or("debit total overflow")?;
    target.credit = target
        .credit
        .checked_add(source.credit)
        .ok_or("credit total overflow")?;
    Ok(())
}
