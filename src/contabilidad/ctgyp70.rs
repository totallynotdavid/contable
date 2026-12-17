use crate::{
    contabilidad::importes::money,
    contabilidad::{centros_costo, ganancias_perdidas},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 24] = [
    "record_type",
    "scope",
    "initial_month",
    "final_month",
    "period",
    "currency",
    "report_title",
    "statement",
    "format_variant",
    "format_table",
    "center_mode",
    "center_initial",
    "center_final",
    "columns",
    "order",
    "cost_center",
    "cost_center_name",
    "format_code",
    "format_name",
    "account",
    "account_name",
    "type",
    "debit",
    "credit",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub initial_month: &'a str,
    pub final_month: &'a str,
    pub currency: &'a str,
    pub report_title: &'a str,
    pub statement: &'a str,
    pub format_variant: &'a str,
    pub center_mode: &'a str,
    pub center_initial: &'a str,
    pub center_final: &'a str,
    pub columns: &'a str,
    pub order: &'a str,
}

struct Detail {
    period: String,
    center: String,
    center_name: String,
    format_code: String,
    format_name: String,
    account: String,
    account_name: String,
    kind: String,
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
    cost_centers_path: &Path,
    general_tables_path: Option<&Path>,
    selection: Selection<'_>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let months = month_range(selection.initial_month, selection.final_month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.report_title.trim().is_empty() || selection.report_title.chars().count() > 120 {
        return Err("report title must contain 1 to 120 characters".into());
    }
    let format_table = match (selection.statement, selection.format_variant) {
        ("funcion", "estandar") => "11",
        ("funcion", "alternativo") => "21",
        ("naturaleza", "estandar") => "13",
        ("naturaleza", "alternativo") => "23",
        _ => {
            return Err(
                "statement and format must be funcion|naturaleza and estandar|alternativo".into(),
            );
        }
    };
    if !matches!(selection.center_mode, "centro" | "titulo") {
        return Err("center mode must be centro or titulo".into());
    }
    if !matches!(selection.columns, "mensual" | "acumulado") {
        return Err("columns must be mensual or acumulado".into());
    }
    if !matches!(selection.order, "centro-cuenta" | "cuenta-centro") {
        return Err("order must be centro-cuenta or cuenta-centro".into());
    }

    let centers = centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    let selected_centers = match selection.center_mode {
        "centro" => {
            if !centers.contains_key(selection.center_initial) {
                return Err(
                    format!("unknown initial cost center {}", selection.center_initial).into(),
                );
            }
            if !centers.contains_key(selection.center_final) {
                return Err(format!("unknown final cost center {}", selection.center_final).into());
            }
            if selection.center_initial > selection.center_final {
                return Err("initial cost center must be on or before final cost center".into());
            }
            centers
                .range(selection.center_initial.to_owned()..=selection.center_final.to_owned())
                .map(|(code, name)| (code.clone(), name.clone()))
                .collect::<BTreeMap<_, _>>()
        }
        "titulo" => {
            validate_title_code(selection.center_initial)?;
            validate_title_code(selection.center_final)?;
            let general_tables_path =
                general_tables_path.ok_or("title mode requires a normalized general-table CSV")?;
            crate::contabilidad::ctgyp13::load_line_name(
                general_tables_path,
                selection.center_initial,
            )?;
            crate::contabilidad::ctgyp13::load_line_name(
                general_tables_path,
                selection.center_final,
            )?;
            if selection.center_initial > selection.center_final {
                return Err("initial title must be on or before final title".into());
            }
            centers
                .into_iter()
                .filter(|(code, _)| {
                    code.get(..2).is_some_and(|prefix| {
                        prefix >= selection.center_initial && prefix <= selection.center_final
                    })
                })
                .collect::<BTreeMap<_, _>>()
        }
        _ => unreachable!("center mode was validated"),
    };
    let mut details = if selection.columns == "mensual" {
        let mut details = Vec::new();
        for month in &months {
            let workpaper = ganancias_perdidas::load_center_workpaper(
                periods,
                states,
                journal,
                accounts,
                rates,
                formats,
                month,
                selection.currency,
                format_table,
                cost_centers_path,
                &selected_centers,
                annexes,
                document_types,
            )?;
            details.extend(details_for_month(&workpaper, &selected_centers, month)?);
        }
        details
    } else {
        accumulated_details(
            periods,
            states,
            journal,
            accounts,
            rates,
            formats,
            cost_centers_path,
            &months,
            selection,
            format_table,
            &selected_centers,
            annexes,
            document_types,
        )?
    };
    sort_details(&mut details, selection.order);

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "meta",
        "partial",
        selection.initial_month,
        selection.final_month,
        "",
        selection.currency,
        selection.report_title,
        selection.statement,
        selection.format_variant,
        format_table,
        selection.center_mode,
        selection.center_initial,
        selection.center_final,
        selection.columns,
        selection.order,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for detail in details {
        writer.write_record([
            "detail".to_owned(),
            "partial".to_owned(),
            selection.initial_month.to_owned(),
            selection.final_month.to_owned(),
            detail.period,
            selection.currency.to_owned(),
            selection.report_title.to_owned(),
            selection.statement.to_owned(),
            selection.format_variant.to_owned(),
            format_table.to_owned(),
            selection.center_mode.to_owned(),
            selection.center_initial.to_owned(),
            selection.center_final.to_owned(),
            selection.columns.to_owned(),
            selection.order.to_owned(),
            detail.center,
            detail.center_name,
            detail.format_code,
            detail.format_name,
            detail.account,
            detail.account_name,
            detail.kind,
            money(detail.debit),
            money(detail.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_title_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.len() != 2 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("title codes must contain two digits".into());
    }
    Ok(())
}

fn accumulated_details(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    cost_centers_path: &Path,
    months: &[String],
    selection: Selection<'_>,
    format_table: &str,
    selected_centers: &BTreeMap<String, String>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<Vec<Detail>, Box<dyn Error>> {
    let mut totals = BTreeMap::<(String, String), (i128, i128)>::new();
    let mut labels = BTreeMap::<(String, String), (String, String, String, String, String)>::new();
    let period = format!("{}..{}", selection.initial_month, selection.final_month);
    for month in months {
        let workpaper = ganancias_perdidas::load_center_workpaper(
            periods,
            states,
            journal,
            accounts,
            rates,
            formats,
            month,
            selection.currency,
            format_table,
            cost_centers_path,
            selected_centers,
            annexes,
            document_types,
        )?;
        for (key @ (center, account_code), monthly) in &workpaper.totals {
            let account = workpaper
                .accounts
                .get(account_code)
                .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
            let center_name = selected_centers
                .get(center)
                .ok_or_else(|| format!("cost center {center} is missing from the selection"))?;
            let format_name = workpaper
                .format_names
                .get(&account.format_code)
                .ok_or_else(|| {
                    format!(
                        "format {} is missing from Table {format_table}",
                        account.format_code
                    )
                })?;
            labels.entry(key.clone()).or_insert_with(|| {
                (
                    center_name.clone(),
                    account.format_code.clone(),
                    format_name.clone(),
                    account.name.clone(),
                    account.kind.clone(),
                )
            });
            let total = totals.entry(key.clone()).or_default();
            total.0 = total
                .0
                .checked_add(monthly.month_debit)
                .ok_or("accumulated debit overflow")?;
            total.1 = total
                .1
                .checked_add(monthly.month_credit)
                .ok_or("accumulated credit overflow")?;
        }
    }
    totals
        .into_iter()
        .map(|((center, account), (debit, credit))| {
            let key = (center.clone(), account.clone());
            let (center_name, format_code, format_name, account_name, kind) =
                labels
                    .remove(&key)
                    .ok_or_else(|| format!("labels missing for {center}/{account}"))?;
            Ok(Detail {
                period: period.clone(),
                center,
                center_name,
                format_code,
                format_name,
                account,
                account_name,
                kind,
                debit,
                credit,
            })
        })
        .collect()
}

fn details_for_month(
    workpaper: &ganancias_perdidas::CenterWorkpaper,
    centers: &BTreeMap<String, String>,
    month: &str,
) -> Result<Vec<Detail>, Box<dyn Error>> {
    workpaper
        .totals
        .iter()
        .map(|((center, account_code), totals)| {
            let center_name = centers
                .get(center)
                .ok_or_else(|| format!("cost center {center} is missing from the selection"))?;
            let account = workpaper
                .accounts
                .get(account_code)
                .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
            let format_name = workpaper
                .format_names
                .get(&account.format_code)
                .ok_or_else(|| {
                    format!("format {} is missing from the chart", account.format_code)
                })?;
            Ok(Detail {
                period: month.to_owned(),
                center: center.clone(),
                center_name: center_name.clone(),
                format_code: account.format_code.clone(),
                format_name: format_name.clone(),
                account: account_code.clone(),
                account_name: account.name.clone(),
                kind: account.kind.clone(),
                debit: totals.month_debit,
                credit: totals.month_credit,
            })
        })
        .collect()
}

fn sort_details(details: &mut [Detail], order: &str) {
    details.sort_by(|left, right| {
        left.period.cmp(&right.period).then_with(|| match order {
            "cuenta-centro" => (&left.account, &left.center).cmp(&(&right.account, &right.center)),
            _ => (&left.center, &left.account).cmp(&(&right.center, &right.account)),
        })
    });
}

fn month_range(initial: &str, final_month: &str) -> Result<Vec<String>, Box<dyn Error>> {
    validate_month(initial)?;
    validate_month(final_month)?;
    if initial[..4] != final_month[..4] {
        return Err("initial and final months must be in the same year".into());
    }
    if initial > final_month {
        return Err("initial month must be on or before final month".into());
    }
    let year = &initial[..4];
    let first = initial[5..].parse::<u8>()?;
    let last = final_month[5..].parse::<u8>()?;
    Ok((first..=last)
        .map(|month| format!("{year}-{month:02}"))
        .collect())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>().unwrap_or_default())
    {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}
