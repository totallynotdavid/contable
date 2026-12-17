use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, consolidacion, plan_de_cuentas},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub mod ctdocu02;
pub mod ctdocu03;
pub mod ctdocu16;
pub mod ctvenc02;

#[derive(Clone, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

#[derive(Clone, Default)]
struct CurrencyTotals {
    mn: Totals,
    us: Totals,
}

impl CurrencyTotals {
    fn accumulate_currency_totals(
        &mut self,
        currency: &str,
        totals: &Totals,
    ) -> Result<(), Box<dyn Error>> {
        let target = match currency {
            "MN" => &mut self.mn,
            "US" => &mut self.us,
            _ => return Err(format!("unsupported document currency {currency:?}").into()),
        };
        target.debit = target
            .debit
            .checked_add(totals.debit)
            .ok_or("document debit total overflow")?;
        target.credit = target
            .credit
            .checked_add(totals.credit)
            .ok_or("document credit total overflow")?;
        Ok(())
    }

    fn has_nonzero_balance(&self) -> Result<bool, Box<dyn Error>> {
        let mn_balance = document_currency_balance(&self.mn)?;
        let us_balance = document_currency_balance(&self.us)?;
        Ok(mn_balance != 0 || us_balance != 0)
    }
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

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct DocumentIdentity {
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
}

impl DocumentKey {
    fn identity_without_currency(&self) -> DocumentIdentity {
        DocumentIdentity {
            account: self.account.clone(),
            annex_type: self.annex_type.clone(),
            annex: self.annex.clone(),
            reference_annex: self.reference_annex.clone(),
            document_type: self.document_type.clone(),
            document_number: self.document_number.clone(),
            document_date: self.document_date.clone(),
            due_date: self.due_date.clone(),
            reference_2_type: self.reference_2_type.clone(),
            reference_2_number: self.reference_2_number.clone(),
            reference_2_date: self.reference_2_date.clone(),
        }
    }
}

fn document_currency_balance(totals: &Totals) -> Result<i128, Box<dyn Error>> {
    totals
        .debit
        .checked_sub(totals.credit)
        .ok_or_else(|| "document balance overflow".into())
}

type DocumentTotals = BTreeMap<DocumentKey, Totals>;

const AGING_HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "portfolio",
    "currency",
    "cutoff_date",
    "document_selection",
    "annex_type",
    "annex",
    "annex_name",
    "account",
    "account_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "aging",
    "due_days",
    "bucket",
    "debit",
    "credit",
    "balance",
    "overdue_ranges",
    "upcoming_ranges",
];

const DUE_DATE_HEADERS: [&str; 22] = [
    "record_type",
    "parity",
    "as_of_date",
    "portfolio",
    "annex_type_filter",
    "annex_start",
    "annex_end",
    "due_date_start",
    "due_date_end",
    "annex_type",
    "annex",
    "annex_name",
    "account",
    "account_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "currency",
    "debit",
    "credit",
    "balance",
];

struct AgingParameters {
    receivables: BTreeSet<String>,
    payables: BTreeSet<String>,
    overdue: Vec<u32>,
    upcoming: Vec<u32>,
}

struct AgingRow {
    key: DocumentKey,
    totals: Totals,
    account_name: String,
    annex_name: String,
    aging: String,
    due_days: Option<u32>,
    bucket: String,
}

struct DueDateRow {
    key: DocumentKey,
    totals: Totals,
    account_name: String,
    annex_name: String,
}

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
        "mn_debit",
        "mn_credit",
        "mn_balance",
        "us_debit",
        "us_credit",
        "us_balance",
        "status",
    ])?;
    let mut grouped_documents = BTreeMap::<DocumentIdentity, CurrencyTotals>::new();
    for (key, totals) in documents {
        if totals.debit == 0 && totals.credit == 0 {
            continue;
        }
        grouped_documents
            .entry(key.identity_without_currency())
            .or_default()
            .accumulate_currency_totals(&key.currency, &totals)?;
    }
    for (key, totals) in grouped_documents {
        let has_balance = totals.has_nonzero_balance()?;
        if !include_cancelled && !has_balance {
            continue;
        }
        let name = names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?;
        let status = if has_balance { "pending" } else { "cancelled" };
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
            &money(totals.mn.debit),
            &money(totals.mn.credit),
            &money(document_currency_balance(&totals.mn)?),
            &money(totals.us.debit),
            &money(totals.us.credit),
            &money(document_currency_balance(&totals.us)?),
            status,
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

pub fn antiguedad(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    table94: &Path,
    annexes_path: &Path,
    document_types: &Path,
    cutoff: &str,
    portfolio: &str,
    currency: &str,
    selection: &str,
    annex_start: &str,
    annex_end: &str,
    sort_by_name: bool,
    include_annex_summary: bool,
    cost_centers: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(portfolio, "cobrar" | "pagar") {
        return Err("portfolio must be cobrar or pagar".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection, "vencidos" | "por-vencer" | "ambos") {
        return Err("document selection must be vencidos, por-vencer, or ambos".into());
    }
    let annex_start = normalize_annex_bound(annex_start)?;
    let annex_end = normalize_annex_bound(annex_end)?;
    if let (Some(start), Some(end)) = (annex_start, annex_end)
        && start > end
    {
        return Err("annex range start must not be after end".into());
    }

    let parameters = read_aging_parameters(table94)?;
    let accounts_in_portfolio = if portfolio == "cobrar" {
        &parameters.receivables
    } else {
        &parameters.payables
    };
    if accounts_in_portfolio.is_empty() {
        return Err(format!("Table 94 has no accounts configured for {portfolio}").into());
    }
    let (documents, account_names) = cargar(
        states,
        journal,
        accounts,
        cutoff,
        Filters {
            account_start: "-",
            account_end: "-",
        },
        &["3"],
        cost_centers,
        Some(annexes_path),
        Some(document_types),
    )?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;

    let mut entries = Vec::new();
    for (key, totals) in documents {
        if totals.debit == totals.credit
            || key.currency != currency
            || !accounts_in_portfolio.contains(&key.account)
            || annex_start.is_some_and(|start| key.annex.as_str() < start)
            || annex_end.is_some_and(|end| key.annex.as_str() > end)
        {
            continue;
        }
        let (aging, due_days, bucket) = if key.due_date.is_empty() {
            if selection != "ambos" {
                continue;
            }
            (
                "sin_vencimiento".to_owned(),
                None,
                "Sin vencimiento".to_owned(),
            )
        } else {
            if !comprobantes::valid_date(&key.due_date) {
                return Err(format!("invalid due date {}", key.due_date).into());
            }
            let difference = civil_day(cutoff) - civil_day(&key.due_date);
            if difference > 0 {
                if selection == "por-vencer" {
                    continue;
                }
                let days = u32::try_from(difference).map_err(|_| "days overdue overflow")?;
                let bucket = aging_bucket(days, &parameters.overdue, true);
                ("vencido".to_owned(), Some(days), bucket)
            } else {
                if selection == "vencidos" {
                    continue;
                }
                let days = u32::try_from(-difference).map_err(|_| "days until due overflow")?;
                let bucket = aging_bucket(days, &parameters.upcoming, false);
                ("por_vencer".to_owned(), Some(days), bucket)
            }
        };
        let account_name = account_names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?
            .clone();
        let annex_name = annex_identities
            .get(&(key.annex_type.clone(), key.annex.clone()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        entries.push(AgingRow {
            key,
            totals,
            account_name,
            annex_name,
            aging,
            due_days,
            bucket,
        });
    }

    if sort_by_name {
        entries.sort_by(|left, right| {
            (&left.annex_name, &left.key).cmp(&(&right.annex_name, &right.key))
        });
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(AGING_HEADERS)?;
    writer.write_record(aging_record(
        "criteria",
        portfolio,
        currency,
        cutoff,
        selection,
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
        &format_ranges(&parameters.overdue),
        &format_ranges(&parameters.upcoming),
    ))?;

    let mut summary: BTreeMap<(String, String, String, String, String, String), Totals> =
        BTreeMap::new();
    for entry in &entries {
        let balance = entry
            .totals
            .debit
            .checked_sub(entry.totals.credit)
            .ok_or("document balance overflow")?;
        writer.write_record(aging_record(
            "detail",
            portfolio,
            currency,
            cutoff,
            selection,
            &entry.key.annex_type,
            &entry.key.annex,
            &entry.annex_name,
            &entry.key.account,
            &entry.account_name,
            &entry.key.document_type,
            &entry.key.document_number,
            &entry.key.document_date,
            &entry.key.due_date,
            &entry.aging,
            &entry
                .due_days
                .map(|days| days.to_string())
                .unwrap_or_default(),
            &entry.bucket,
            &money(entry.totals.debit),
            &money(entry.totals.credit),
            &money(balance),
            "",
            "",
        ))?;
        if include_annex_summary {
            let totals = summary
                .entry((
                    entry.key.annex_type.clone(),
                    entry.key.annex.clone(),
                    entry.annex_name.clone(),
                    currency.to_owned(),
                    entry.aging.clone(),
                    entry.bucket.clone(),
                ))
                .or_default();
            totals.debit = totals
                .debit
                .checked_add(entry.totals.debit)
                .ok_or("annex debit total overflow")?;
            totals.credit = totals
                .credit
                .checked_add(entry.totals.credit)
                .ok_or("annex credit total overflow")?;
        }
    }
    if sort_by_name {
        let mut summaries: Vec<_> = summary.into_iter().collect();
        summaries.sort_by(|left, right| {
            (&left.0.2, &left.0.0, &left.0.1, &left.0.4, &left.0.5)
                .cmp(&(&right.0.2, &right.0.0, &right.0.1, &right.0.4, &right.0.5))
        });
        write_annex_aging_summary(
            &mut writer,
            summaries,
            portfolio,
            currency,
            cutoff,
            selection,
        )?;
    } else {
        write_annex_aging_summary(
            &mut writer,
            summary.into_iter().collect(),
            portfolio,
            currency,
            cutoff,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

pub fn por_vencimiento(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    table94: &Path,
    annexes_path: &Path,
    document_types: &Path,
    as_of: &str,
    portfolio: &str,
    annex_type: &str,
    annex_start: &str,
    annex_end: &str,
    due_date_start: &str,
    due_date_end: &str,
    cost_centers: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(portfolio, "cobrar" | "pagar") {
        return Err("portfolio must be cobrar or pagar".into());
    }
    if !comprobantes::valid_date(due_date_start) || !comprobantes::valid_date(due_date_end) {
        return Err("due date bounds must use YYYY-MM-DD".into());
    }
    if due_date_start > due_date_end {
        return Err("due date range start must not be after end".into());
    }
    let annex_start = normalize_annex_bound(annex_start)?;
    let annex_end = normalize_annex_bound(annex_end)?;
    if let (Some(start), Some(end)) = (annex_start, annex_end)
        && start > end
    {
        return Err("annex range start must not be after end".into());
    }
    let annex_type = match annex_type {
        "-" => None,
        code if !code.trim().is_empty()
            && code == code.trim()
            && !code.chars().any(char::is_control) =>
        {
            Some(code)
        }
        _ => {
            return Err("annex type must be - or an unpadded code".into());
        }
    };

    let table94_rows = read_table94(table94)?;
    let (receivables, payables) = read_portfolio_accounts(&table94_rows)?;
    let portfolio_accounts = if portfolio == "cobrar" {
        &receivables
    } else {
        &payables
    };
    if portfolio_accounts.is_empty() {
        return Err(format!("Table 94 has no accounts configured for {portfolio}").into());
    }
    let (documents, account_names) = cargar(
        states,
        journal,
        accounts,
        as_of,
        Filters {
            account_start: "-",
            account_end: "-",
        },
        &["3"],
        cost_centers,
        Some(annexes_path),
        Some(document_types),
    )?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    if annex_type.is_some_and(|code| {
        !annex_identities
            .keys()
            .any(|(known_type, _)| known_type == code)
    }) {
        return Err(format!("unknown annex type {}", annex_type.unwrap()).into());
    }

    let mut entries = Vec::new();
    for (key, totals) in documents {
        if totals.debit == totals.credit
            || !portfolio_accounts.contains(&key.account)
            || annex_type.is_some_and(|annex_type| key.annex_type != annex_type)
            || key.annex.is_empty()
            || annex_start.is_some_and(|start| key.annex.as_str() < start)
            || annex_end.is_some_and(|end| key.annex.as_str() > end)
            || key.due_date.is_empty()
        {
            continue;
        }
        if !comprobantes::valid_date(&key.due_date) {
            return Err(format!("invalid due date {}", key.due_date).into());
        }
        if key.due_date.as_str() < due_date_start || key.due_date.as_str() > due_date_end {
            continue;
        }
        let account_name = account_names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?
            .clone();
        let annex_name = annex_identities
            .get(&(key.annex_type.clone(), key.annex.clone()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        entries.push(DueDateRow {
            key,
            totals,
            account_name,
            annex_name,
        });
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DUE_DATE_HEADERS)?;
    writer.write_record(due_date_record(
        "criteria",
        as_of,
        portfolio,
        annex_type.unwrap_or(""),
        annex_start.unwrap_or(""),
        annex_end.unwrap_or(""),
        due_date_start,
        due_date_end,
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
    ))?;
    for entry in entries {
        let balance = entry
            .totals
            .debit
            .checked_sub(entry.totals.credit)
            .ok_or("document balance overflow")?;
        writer.write_record(due_date_record(
            "detail",
            as_of,
            portfolio,
            annex_type.unwrap_or(""),
            annex_start.unwrap_or(""),
            annex_end.unwrap_or(""),
            due_date_start,
            due_date_end,
            &entry.key.annex_type,
            &entry.key.annex,
            &entry.annex_name,
            &entry.key.account,
            &entry.account_name,
            &entry.key.document_type,
            &entry.key.document_number,
            &entry.key.document_date,
            &entry.key.due_date,
            &entry.key.currency,
            &money(entry.totals.debit),
            &money(entry.totals.credit),
            &money(balance),
        ))?;
    }
    writer.flush()?;
    Ok(())
}

fn due_date_record(
    record_type: &str,
    as_of: &str,
    portfolio: &str,
    annex_type_filter: &str,
    annex_start: &str,
    annex_end: &str,
    due_date_start: &str,
    due_date_end: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    account: &str,
    account_name: &str,
    document_type: &str,
    document_number: &str,
    document_date: &str,
    due_date: &str,
    currency: &str,
    debit: &str,
    credit: &str,
    balance: &str,
) -> [String; DUE_DATE_HEADERS.len()] {
    [
        record_type,
        "partial",
        as_of,
        portfolio,
        annex_type_filter,
        annex_start,
        annex_end,
        due_date_start,
        due_date_end,
        annex_type,
        annex,
        annex_name,
        account,
        account_name,
        document_type,
        document_number,
        document_date,
        due_date,
        currency,
        debit,
        credit,
        balance,
    ]
    .map(str::to_owned)
}

fn aging_record(
    record_type: &str,
    portfolio: &str,
    currency: &str,
    cutoff: &str,
    selection: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    account: &str,
    account_name: &str,
    document_type: &str,
    document_number: &str,
    document_date: &str,
    due_date: &str,
    aging: &str,
    due_days: &str,
    bucket: &str,
    debit: &str,
    credit: &str,
    balance: &str,
    overdue_ranges: &str,
    upcoming_ranges: &str,
) -> [String; AGING_HEADERS.len()] {
    [
        record_type,
        "partial",
        portfolio,
        currency,
        cutoff,
        selection,
        annex_type,
        annex,
        annex_name,
        account,
        account_name,
        document_type,
        document_number,
        document_date,
        due_date,
        aging,
        due_days,
        bucket,
        debit,
        credit,
        balance,
        overdue_ranges,
        upcoming_ranges,
    ]
    .map(str::to_owned)
}

fn write_annex_aging_summary(
    writer: &mut csv::Writer<impl Write>,
    rows: Vec<((String, String, String, String, String, String), Totals)>,
    portfolio: &str,
    currency: &str,
    cutoff: &str,
    selection: &str,
) -> Result<(), Box<dyn Error>> {
    for ((annex_type, annex, annex_name, _, aging, bucket), totals) in rows {
        let balance = totals
            .debit
            .checked_sub(totals.credit)
            .ok_or("annex aging balance overflow")?;
        writer.write_record(aging_record(
            "summary",
            portfolio,
            currency,
            cutoff,
            selection,
            &annex_type,
            &annex,
            &annex_name,
            "",
            "Resumen por anexo",
            "",
            "",
            "",
            "",
            &aging,
            "",
            &bucket,
            &money(totals.debit),
            &money(totals.credit),
            &money(balance),
            "",
            "",
        ))?;
    }
    Ok(())
}

fn read_aging_parameters(path: &Path) -> Result<AgingParameters, Box<dyn Error>> {
    let rows = read_table94(path)?;
    let (receivables, payables) = read_portfolio_accounts(&rows)?;
    let overdue = parse_aging_ranges(
        rows.get("RVEN")
            .ok_or("Table 94 is missing RVEN overdue ranges")?,
        "RVEN",
    )?;
    let upcoming = parse_aging_ranges(
        rows.get("RPVE")
            .ok_or("Table 94 is missing RPVE upcoming ranges")?,
        "RPVE",
    )?;
    Ok(AgingParameters {
        receivables,
        payables,
        overdue,
        upcoming,
    })
}

fn read_table94(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("Table 94 CSV columns must be table,code,name".into());
    }
    let mut rows = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if row.len() != 3 {
            return Err("Table 94 CSV row has the wrong number of columns".into());
        }
        if row[0].trim() != "94" {
            continue;
        }
        let code = row[1].trim().to_owned();
        if code.is_empty() {
            return Err("Table 94 code must not be empty".into());
        }
        if rows
            .insert(code.clone(), row[2].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 94 code {code}").into());
        }
    }
    Ok(rows)
}

fn read_portfolio_accounts(
    rows: &BTreeMap<String, String>,
) -> Result<(BTreeSet<String>, BTreeSet<String>), Box<dyn Error>> {
    let mut receivables = BTreeSet::new();
    let mut payables = BTreeSet::new();
    for index in 1..=4 {
        for (prefix, accounts) in [("COB", &mut receivables), ("PAG", &mut payables)] {
            let code = format!("{prefix}{index:02}");
            if let Some(account) = rows.get(&code).filter(|value| !value.is_empty()) {
                if account.len() > 8 || !account.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(
                        format!("Table 94 {code} must name a one-to-eight digit account").into(),
                    );
                }
                accounts.insert(account.clone());
            }
        }
    }
    Ok((receivables, payables))
}

fn parse_aging_ranges(value: &str, code: &str) -> Result<Vec<u32>, Box<dyn Error>> {
    let mut ranges = Vec::new();
    for part in value.split(',') {
        let range = part
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Table 94 {code} must contain comma-separated day ranges"))?;
        if range == 0 || ranges.last().is_some_and(|previous| *previous >= range) {
            return Err(
                format!("Table 94 {code} ranges must be positive and strictly increasing").into(),
            );
        }
        ranges.push(range);
    }
    if ranges.is_empty() {
        return Err(format!("Table 94 {code} must contain at least one day range").into());
    }
    Ok(ranges)
}

fn format_ranges(ranges: &[u32]) -> String {
    ranges
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn aging_bucket(days: u32, ranges: &[u32], overdue: bool) -> String {
    let mut start = if overdue { 1 } else { 0 };
    for range in ranges {
        if days <= *range {
            return format!(
                "{start}-{range} dias {}",
                if overdue { "vencidos" } else { "por vencer" }
            );
        }
        start = range + 1;
    }
    format!(
        ">{} dias {}",
        ranges.last().unwrap(),
        if overdue { "vencidos" } else { "por vencer" }
    )
}

fn normalize_annex_bound(value: &str) -> Result<Option<&str>, Box<dyn Error>> {
    match value {
        "-" => Ok(None),
        code if !code.trim().is_empty()
            && code == code.trim()
            && code.chars().count() <= 18
            && !code.chars().any(char::is_control) =>
        {
            Ok(Some(code))
        }
        _ => Err("annex bound must be - or up to eighteen unpadded characters".into()),
    }
}

fn civil_day(value: &str) -> i64 {
    let year = value[0..4].parse::<i64>().unwrap();
    let month = value[5..7].parse::<i64>().unwrap();
    let day = value[8..10].parse::<i64>().unwrap();
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut documents = DocumentTotals::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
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
