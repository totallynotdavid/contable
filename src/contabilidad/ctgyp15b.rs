use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, consolidacion, ganancias_perdidas, periodos},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const FORMAT_TABLE: &str = "21";

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub initial_month: &'a str,
    pub currency: &'a str,
    pub delegation: &'a str,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    annexes: &Path,
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let final_month = periodos::ultimo_procesado(periods)?;
    if selection.initial_month > final_month.as_str() {
        return Err("initial month is after the latest processed accounting month".into());
    }

    periodos::validar_consolidado_mes(periods, periodos::MesContable::parse(&final_month)?)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        &final_month,
        cost_centers,
        Some(annexes),
        document_types,
    )?;

    let account_data = fs::read(accounts)?;
    let account_map = ganancias_perdidas::load_accounts(&account_data, FORMAT_TABLE)?;
    let format_names = ganancias_perdidas::load_format_names(formats, FORMAT_TABLE)?;
    let (delegation_name, delegation_type) = selected_delegation(annexes, selection.delegation)?;
    let months = month_range(selection.initial_month, &final_month)?;
    let totals = accumulate(
        journal,
        selection,
        &final_month,
        &delegation_type,
        &account_map,
    )?;

    write_workpaper(
        &mut out,
        selection,
        &final_month,
        &delegation_name,
        &months,
        &account_map,
        &format_names,
        &totals,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    validate_month(selection.initial_month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.delegation.trim().is_empty() || selection.delegation.len() > 15 {
        return Err("delegation code must contain 1 to 15 characters".into());
    }
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM with month 01 through 12".into());
    }
    Ok(())
}

fn month_range(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    validate_month(end)?;
    if start > end {
        return Err("initial month is after final month".into());
    }
    let mut months = Vec::new();
    let mut year = start[..4].parse::<u32>()?;
    let mut month = start[5..].parse::<u32>()?;
    loop {
        let current = format!("{year:04}-{month:02}");
        if current.as_str() > end {
            break;
        }
        months.push(current.clone());
        if current == end {
            break;
        }
        if month == 12 {
            year = year.checked_add(1).ok_or("month range year overflow")?;
            month = 1;
        } else {
            month += 1;
        }
    }
    Ok(months)
}

fn selected_delegation(
    annexes_path: &Path,
    delegation: &str,
) -> Result<(String, String), Box<dyn Error>> {
    let identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let matching = identities
        .iter()
        .filter(|((_, code), _)| code == delegation)
        .collect::<Vec<_>>();
    if matching.is_empty() {
        return Err(format!("unknown delegation annex {delegation}").into());
    }
    let names = matching
        .iter()
        .map(|(_, identity)| identity.name.as_str())
        .collect::<BTreeSet<_>>();
    let types = matching
        .iter()
        .map(|((kind, _), _)| kind.as_str())
        .collect::<BTreeSet<_>>();
    if names.len() != 1 || types.len() != 1 {
        return Err(format!("delegation code {delegation} is ambiguous across annex types").into());
    }
    Ok((
        names.first().unwrap().to_string(),
        types.first().unwrap().to_string(),
    ))
}

fn accumulate(
    journal_path: &Path,
    selection: Selection<'_>,
    final_month: &str,
    delegation_type: &str,
    accounts: &std::collections::HashMap<String, ganancias_perdidas::Account>,
) -> Result<BTreeMap<(String, String, String), Totals>, Box<dyn Error>> {
    let data = fs::read(journal_path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let currency = column(&headers, "currency")?;
    let account_code = column(&headers, "account")?;
    let annex = column(&headers, "annex")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String, String), Totals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        let date_value = &row[date];
        if date_value.len() != 10
            || date_value.as_bytes().get(4) != Some(&b'-')
            || date_value.as_bytes().get(7) != Some(&b'-')
            || !date_value
                .bytes()
                .enumerate()
                .all(|(i, byte)| i == 4 || i == 7 || byte.is_ascii_digit())
        {
            return Err(format!("journal row {row_number} date must use YYYY-MM-DD").into());
        }
        let month = &date_value[..7];
        if month < selection.initial_month
            || month > final_month
            || &row[currency] != selection.currency
            || &row[annex] != selection.delegation
            || (month.ends_with("-01") && &row[subjournal] == "00")
        {
            continue;
        }

        let code = &row[account_code];
        let Some(account) = accounts.get(code) else {
            return Err(
                format!("journal row {row_number} references unknown account {code}").into(),
            );
        };
        if !ganancias_perdidas::belongs_to_format(code, account, FORMAT_TABLE)
            || account.format_code.is_empty()
            || account.annex_type != delegation_type
        {
            continue;
        }

        let amount =
            cents(&row[amount]).map_err(|error| format!("journal row {row_number}: {error}"))?;
        let entry = totals
            .entry((
                month.to_owned(),
                account.format_code.clone(),
                code.to_owned(),
            ))
            .or_default();
        match row[side].as_ref() {
            "D" | "+" => {
                entry.debit = entry
                    .debit
                    .checked_add(amount)
                    .ok_or("debit total overflow")?;
            }
            "H" | "-" => {
                entry.credit = entry
                    .credit
                    .checked_add(amount)
                    .ok_or("credit total overflow")?;
            }
            _ => {
                return Err(
                    format!("journal row {row_number} has an invalid debit/credit side").into(),
                );
            }
        }
    }
    Ok(totals)
}

fn write_workpaper(
    out: impl Write,
    selection: Selection<'_>,
    final_month: &str,
    delegation_name: &str,
    months: &[String],
    accounts: &std::collections::HashMap<String, ganancias_perdidas::Account>,
    format_names: &std::collections::HashMap<String, String>,
    totals: &BTreeMap<(String, String, String), Totals>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "record_type",
        "parity",
        "initial_month",
        "final_month",
        "currency",
        "delegation",
        "delegation_name",
        "format_table",
        "month",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "debit",
        "credit",
    ])?;
    writer.write_record([
        "meta",
        "partial",
        selection.initial_month,
        final_month,
        selection.currency,
        selection.delegation,
        delegation_name,
        FORMAT_TABLE,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    let mut all = Totals::default();
    for month in months {
        let mut month_totals = Totals::default();
        for ((row_month, _, code), value) in totals {
            if row_month != month {
                continue;
            }
            let account = accounts
                .get(code)
                .ok_or_else(|| format!("account {code} is missing from the chart"))?;
            let format_name = format_names.get(&account.format_code).ok_or_else(|| {
                format!(
                    "Table {FORMAT_TABLE} format {} is missing",
                    account.format_code
                )
            })?;
            writer.write_record([
                "detail",
                "partial",
                selection.initial_month,
                final_month,
                selection.currency,
                selection.delegation,
                delegation_name,
                FORMAT_TABLE,
                month,
                &account.format_code,
                format_name,
                code,
                &account.name,
                &money(value.debit),
                &money(value.credit),
            ])?;
            month_totals.debit = month_totals
                .debit
                .checked_add(value.debit)
                .ok_or("monthly debit total overflow")?;
            month_totals.credit = month_totals
                .credit
                .checked_add(value.credit)
                .ok_or("monthly credit total overflow")?;
        }
        writer.write_record([
            "month_total",
            "partial",
            selection.initial_month,
            final_month,
            selection.currency,
            selection.delegation,
            delegation_name,
            FORMAT_TABLE,
            month,
            "",
            "",
            "",
            "",
            &money(month_totals.debit),
            &money(month_totals.credit),
        ])?;
        all.debit = all
            .debit
            .checked_add(month_totals.debit)
            .ok_or("grand debit total overflow")?;
        all.credit = all
            .credit
            .checked_add(month_totals.credit)
            .ok_or("grand credit total overflow")?;
    }
    writer.write_record([
        "grand_total",
        "partial",
        selection.initial_month,
        final_month,
        selection.currency,
        selection.delegation,
        delegation_name,
        FORMAT_TABLE,
        final_month,
        "",
        "",
        "",
        "",
        &money(all.debit),
        &money(all.credit),
    ])?;
    writer.flush()?;
    Ok(())
}
