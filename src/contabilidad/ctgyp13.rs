use crate::{
    contabilidad::importes::money,
    contabilidad::{centros_costo, ganancias_perdidas},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub statement: &'a str,
    pub format_variant: &'a str,
    pub line_code: &'a str,
    pub columns: &'a str,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    general_tables: &Path,
    cost_centers_path: &Path,
    selection: Selection<'_>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.format_variant, "estandar" | "alternativo") {
        return Err("format must be estandar or alternativo".into());
    }
    if !matches!(selection.columns, "mes" | "acumulado" | "ambos") {
        return Err("columns must be mes, acumulado, or ambos".into());
    }
    if selection.line_code.len() != 2
        || !selection
            .line_code
            .bytes()
            .all(|byte| byte.is_ascii_digit())
    {
        return Err("line code must contain two digits".into());
    }
    let (line_prefix, format_table) = match selection.statement {
        "funcion" if selection.format_variant == "estandar" => ("GYP11", "11"),
        "funcion" => ("GYP11", "21"),
        "naturaleza" if selection.format_variant == "estandar" => ("GYP13", "13"),
        "naturaleza" => ("GYP13", "23"),
        _ => return Err("statement must be funcion or naturaleza".into()),
    };
    let table_line_code = format!("{line_prefix}-{}", selection.line_code);
    let line_name = load_line_name(general_tables, &table_line_code)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    let selected_centers = centers
        .into_iter()
        .filter(|(code, _)| code.starts_with(selection.line_code))
        .collect::<BTreeMap<_, _>>();
    let workpaper = ganancias_perdidas::load_center_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        selection.month,
        selection.currency,
        format_table,
        cost_centers_path,
        &selected_centers,
        annexes,
        document_types,
    )?;

    write_workpaper(
        out,
        selection,
        &line_name,
        format_table,
        &selected_centers,
        &workpaper,
    )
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

pub(crate) fn load_line_name(path: &Path, selected_code: &str) -> Result<String, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut selected_name = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "general-table row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if row[table].trim() != "04" || !row[code].trim().eq_ignore_ascii_case(selected_code) {
            continue;
        }
        if selected_name.is_some() {
            return Err(format!("duplicate Table 04 line {selected_code}").into());
        }
        selected_name = Some(row[name].trim().to_owned());
    }
    selected_name.ok_or_else(|| format!("Table 04 is missing line {selected_code}").into())
}

fn write_workpaper(
    out: impl Write,
    selection: Selection<'_>,
    line_name: &str,
    format_table: &str,
    centers: &BTreeMap<String, String>,
    workpaper: &ganancias_perdidas::CenterWorkpaper,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "record_type",
        "scope",
        "month",
        "currency",
        "statement",
        "format_variant",
        "columns",
        "line_code",
        "line_name",
        "format_table",
        "cost_center",
        "cost_center_name",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "month_debit",
        "month_credit",
        "accumulated_debit",
        "accumulated_credit",
    ])?;
    writer.write_record([
        "meta",
        "partial",
        selection.month,
        selection.currency,
        selection.statement,
        selection.format_variant,
        selection.columns,
        selection.line_code,
        line_name,
        format_table,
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
    ])?;

    for ((center_code, account_code), totals) in &workpaper.totals {
        let center_name = centers.get(center_code).ok_or_else(|| {
            format!("cost center {center_code} is missing from the selected line")
        })?;
        let account = workpaper
            .accounts
            .get(account_code)
            .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
        let format_name = workpaper
            .format_names
            .get(&account.format_code)
            .ok_or_else(|| {
                format!(
                    "Table {format_table} format {} is missing",
                    account.format_code
                )
            })?;
        writer.write_record([
            "detail",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            center_code,
            center_name,
            &account.format_code,
            format_name,
            account_code,
            &account.name,
            &account.kind,
            &money(totals.month_debit),
            &money(totals.month_credit),
            &money(totals.accumulated_debit),
            &money(totals.accumulated_credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
