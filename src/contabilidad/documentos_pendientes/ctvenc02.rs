use super::{
    DocumentKey, Filters, Totals, aging_bucket, cargar, civil_day, normalize_annex_bound,
    read_portfolio_accounts, read_table94,
};
use crate::contabilidad::{anexos, comprobantes};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 28] = [
    "record_type",
    "parity",
    "as_of_date",
    "portfolio",
    "period",
    "currency",
    "display",
    "group_by",
    "annex_start",
    "annex_end",
    "day_ranges",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "overdue_days",
    "bucket",
    "debit",
    "credit",
    "balance",
    "scope",
    "upcoming_day_ranges",
    "days_until_due",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub as_of_date: &'a str,
    pub currency: &'a str,
    pub period: &'a str,
    pub display: &'a str,
    pub group_by: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub day_ranges: &'a str,
    pub scope: &'a str,
    pub upcoming_day_ranges: &'a str,
}

struct Entry {
    key: DocumentKey,
    totals: Totals,
    account_name: String,
    annex_name: String,
    overdue_days: Option<u32>,
    days_until_due: Option<u32>,
    bucket: String,
}

#[derive(Default)]
struct GroupTotals {
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    bucket: String,
    totals: Totals,
}

struct Options<'a> {
    selection: Selection<'a>,
    annex_start: Option<&'a str>,
    annex_end: Option<&'a str>,
    ranges: [u32; 4],
    upcoming_ranges: [u32; 4],
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    table94: &Path,
    annexes_path: &Path,
    document_types: &Path,
    cost_centers: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let options = validate_selection(selection)?;
    let entries = load_entries(
        states,
        journal,
        accounts,
        table94,
        annexes_path,
        document_types,
        cost_centers,
        &options,
    )?;
    write_report(out, &entries, &options)
}

fn validate_selection(selection: Selection<'_>) -> Result<Options<'_>, Box<dyn Error>> {
    if !comprobantes::valid_date(selection.as_of_date) {
        return Err("as-of date must be YYYY-MM-DD".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.period, "mensual" | "trimestral" | "anual") {
        return Err("period must be mensual, trimestral, or anual".into());
    }
    if !matches!(selection.display, "detalle" | "resumen") {
        return Err("display must be detalle or resumen".into());
    }
    if !matches!(selection.group_by, "cliente" | "cuenta" | "cuenta-cliente") {
        return Err("group-by must be cliente, cuenta, or cuenta-cliente".into());
    }
    if !matches!(selection.scope, "vencidos" | "por-vencer" | "ambos") {
        return Err("scope must be vencidos, por-vencer, or ambos".into());
    }
    let annex_start = normalize_annex_bound(selection.annex_start)?;
    let annex_end = normalize_annex_bound(selection.annex_end)?;
    if let (Some(start), Some(end)) = (annex_start, annex_end)
        && start > end
    {
        return Err("annex range start must not be after end".into());
    }
    let ranges = parse_ranges(selection.period, selection.day_ranges)?;
    let upcoming_ranges = parse_ranges(selection.period, selection.upcoming_day_ranges)?;
    Ok(Options {
        selection,
        annex_start,
        annex_end,
        ranges,
        upcoming_ranges,
    })
}

fn load_entries(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    table94: &Path,
    annexes_path: &Path,
    document_types: &Path,
    cost_centers: Option<&Path>,
    options: &Options<'_>,
) -> Result<Vec<Entry>, Box<dyn Error>> {
    let selection = options.selection;
    let table_rows = read_table94(table94)?;
    let (receivables, _) = read_portfolio_accounts(&table_rows)?;
    if receivables.is_empty() {
        return Err("Table 94 has no receivable accounts configured in COB01–COB04".into());
    }
    let (documents, account_names) = cargar(
        states,
        journal,
        accounts,
        selection.as_of_date,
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
            || key.currency != selection.currency
            || !receivables.contains(&key.account)
            || options
                .annex_start
                .is_some_and(|start| key.annex.as_str() < start)
            || options
                .annex_end
                .is_some_and(|end| key.annex.as_str() > end)
        {
            continue;
        }
        let (overdue_days, days_until_due, bucket) = if key.due_date.is_empty() {
            if selection.scope == "por-vencer" {
                continue;
            }
            (None, None, "sin vencimiento".to_owned())
        } else {
            if !comprobantes::valid_date(&key.due_date) {
                return Err(format!("invalid due date {}", key.due_date).into());
            }
            let difference = civil_day(selection.as_of_date) - civil_day(&key.due_date);
            if difference > 0 {
                if selection.scope == "por-vencer" {
                    continue;
                }
                let days = u32::try_from(difference).map_err(|_| "overdue days overflow")?;
                let bucket = if selection.period == "anual" {
                    annual_month_bucket(&key.due_date, true)
                } else {
                    aging_bucket(days, &options.ranges, true)
                };
                (Some(days), None, bucket)
            } else {
                if selection.scope == "vencidos" {
                    continue;
                }
                let days = u32::try_from(-difference).map_err(|_| "days until due overflow")?;
                let bucket = if selection.period == "anual" {
                    annual_month_bucket(&key.due_date, false)
                } else {
                    aging_bucket(days, &options.upcoming_ranges, false)
                };
                (None, Some(days), bucket)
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
        entries.push(Entry {
            key,
            totals,
            account_name,
            annex_name,
            overdue_days,
            days_until_due,
            bucket,
        });
    }
    entries.sort_by(|left, right| {
        group_order(&left.key, selection.group_by)
            .cmp(&group_order(&right.key, selection.group_by))
            .then_with(|| left.key.cmp(&right.key))
    });
    Ok(entries)
}

fn write_report(
    out: impl Write,
    entries: &[Entry],
    options: &Options<'_>,
) -> Result<(), Box<dyn Error>> {
    let selection = options.selection;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(base_record("criteria", options))?;
    let total = if selection.display == "detalle" {
        write_detail_rows(&mut writer, entries, options)?
    } else {
        write_summary_rows(&mut writer, entries, options)?
    };
    writer.write_record(total_record(&total, options)?)?;
    writer.flush()?;
    Ok(())
}

fn write_detail_rows<W: Write>(
    writer: &mut csv::Writer<W>,
    entries: &[Entry],
    options: &Options<'_>,
) -> Result<Totals, Box<dyn Error>> {
    let mut total = Totals::default();
    for entry in entries {
        add_totals(&mut total, &entry.totals)?;
        writer.write_record(detail_record(entry, options)?)?;
    }
    Ok(total)
}

fn write_summary_rows<W: Write>(
    writer: &mut csv::Writer<W>,
    entries: &[Entry],
    options: &Options<'_>,
) -> Result<Totals, Box<dyn Error>> {
    let selection = options.selection;
    let mut total = Totals::default();
    let mut grouped = BTreeMap::<(String, String, String, String), GroupTotals>::new();
    for entry in entries {
        add_totals(&mut total, &entry.totals)?;
        let (account, annex_type, annex) = match selection.group_by {
            "cliente" => (
                String::new(),
                entry.key.annex_type.clone(),
                entry.key.annex.clone(),
            ),
            "cuenta" => (entry.key.account.clone(), String::new(), String::new()),
            _ => (
                entry.key.account.clone(),
                entry.key.annex_type.clone(),
                entry.key.annex.clone(),
            ),
        };
        let group = grouped
            .entry((
                account.clone(),
                annex_type.clone(),
                annex.clone(),
                entry.bucket.clone(),
            ))
            .or_insert_with(|| GroupTotals {
                account,
                account_name: if selection.group_by == "cliente" {
                    String::new()
                } else {
                    entry.account_name.clone()
                },
                annex_type,
                annex,
                annex_name: if selection.group_by == "cuenta" {
                    String::new()
                } else {
                    entry.annex_name.clone()
                },
                bucket: entry.bucket.clone(),
                totals: Totals::default(),
            });
        add_totals(&mut group.totals, &entry.totals)?;
    }
    for group in grouped.values() {
        writer.write_record(summary_record(group, options)?)?;
    }
    Ok(total)
}

fn parse_ranges(period: &str, value: &str) -> Result<[u32; 4], Box<dyn Error>> {
    let defaults = match period {
        "mensual" => [30, 60, 90, 120],
        "trimestral" => [90, 180, 270, 360],
        "anual" => {
            if value != "-" {
                return Err("annual mode does not accept day ranges".into());
            }
            [0; 4]
        }
        _ => return Err("invalid aging period".into()),
    };
    if value == "-" || period == "anual" {
        return Ok(defaults);
    }
    let ranges = value
        .split(',')
        .map(|part| {
            part.parse::<u32>()
                .map_err(|_| "day ranges must be four comma-separated integers")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if ranges.len() != 4 || ranges.iter().any(|range| *range == 0 || *range > 999) {
        return Err(
            "day ranges must be four positive, strictly increasing values up to 999".into(),
        );
    }
    let ranges: [u32; 4] = ranges
        .try_into()
        .map_err(|_| "day ranges must be four positive, strictly increasing values up to 999")?;
    if ranges.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(
            "day ranges must be four positive, strictly increasing values up to 999".into(),
        );
    }
    Ok(ranges)
}

fn annual_month_bucket(due_date: &str, overdue: bool) -> String {
    let month = &due_date[5..7];
    let name = match month {
        "01" => "Enero",
        "02" => "Febrero",
        "03" => "Marzo",
        "04" => "Abril",
        "05" => "Mayo",
        "06" => "Junio",
        "07" => "Julio",
        "08" => "Agosto",
        "09" => "Septiembre",
        "10" => "Octubre",
        "11" => "Noviembre",
        "12" => "Diciembre",
        _ => "Mes inválido",
    };
    format!(
        "{month} {name} {}",
        if overdue { "vencidos" } else { "por vencer" }
    )
}

fn group_order(key: &DocumentKey, group_by: &str) -> (String, String, String) {
    match group_by {
        "cliente" => (
            key.annex_type.clone(),
            key.annex.clone(),
            key.account.clone(),
        ),
        "cuenta" => (key.account.clone(), String::new(), key.annex.clone()),
        _ => (
            key.account.clone(),
            key.annex_type.clone(),
            key.annex.clone(),
        ),
    }
}

fn base_record(record_type: &str, options: &Options<'_>) -> Vec<String> {
    let selection = options.selection;
    let mut row = vec![
        record_type.to_owned(),
        "partial".to_owned(),
        selection.as_of_date.to_owned(),
        "cobrar".to_owned(),
        selection.period.to_owned(),
        selection.currency.to_owned(),
        selection.display.to_owned(),
        selection.group_by.to_owned(),
        options.annex_start.unwrap_or("").to_owned(),
        options.annex_end.unwrap_or("").to_owned(),
        if selection.period == "anual" {
            String::new()
        } else {
            options
                .ranges
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",")
        },
    ];
    row.resize(HEADERS.len(), String::new());
    row[25] = selection.scope.to_owned();
    row[26] = if selection.period == "anual" {
        String::new()
    } else {
        options
            .upcoming_ranges
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    };
    row
}

fn detail_record(entry: &Entry, options: &Options<'_>) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = base_record("detail", options);
    row[11] = entry.key.account.clone();
    row[12] = entry.account_name.clone();
    row[13] = entry.key.annex_type.clone();
    row[14] = entry.key.annex.clone();
    row[15] = entry.annex_name.clone();
    row[16] = entry.key.document_type.clone();
    row[17] = entry.key.document_number.clone();
    row[18] = entry.key.document_date.clone();
    row[19] = entry.key.due_date.clone();
    row[20] = entry
        .overdue_days
        .map_or_else(String::new, |days| days.to_string());
    row[21] = entry.bucket.clone();
    row[22] = crate::contabilidad::importes::money(entry.totals.debit);
    row[23] = crate::contabilidad::importes::money(entry.totals.credit);
    row[24] = crate::contabilidad::importes::money(balance(&entry.totals)?);
    row[27] = entry
        .days_until_due
        .map_or_else(String::new, |days| days.to_string());
    Ok(row)
}

fn summary_record(
    group: &GroupTotals,
    options: &Options<'_>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = base_record("summary", options);
    row[11] = group.account.clone();
    row[12] = group.account_name.clone();
    row[13] = group.annex_type.clone();
    row[14] = group.annex.clone();
    row[15] = group.annex_name.clone();
    row[21] = group.bucket.clone();
    row[22] = crate::contabilidad::importes::money(group.totals.debit);
    row[23] = crate::contabilidad::importes::money(group.totals.credit);
    row[24] = crate::contabilidad::importes::money(balance(&group.totals)?);
    Ok(row)
}

fn total_record(totals: &Totals, options: &Options<'_>) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = base_record("grand_total", options);
    row[21] = "Total".to_owned();
    row[22] = crate::contabilidad::importes::money(totals.debit);
    row[23] = crate::contabilidad::importes::money(totals.credit);
    row[24] = crate::contabilidad::importes::money(balance(totals)?);
    Ok(row)
}

fn balance(totals: &Totals) -> Result<i128, Box<dyn Error>> {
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
