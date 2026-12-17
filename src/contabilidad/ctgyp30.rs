use crate::{
    contabilidad::ganancias_perdidas,
    contabilidad::importes::{cents, money},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub const USAGE: &str = "contable ctgyp30 emitir CTCOST.csv ACCOUNTS.csv FORMATS.csv TABLES.csv START_YYYYMM END_YYYYMM MN|US|TERMINAL 11|13|21|23 2|3|5|12 ACM|SIN_ACM all|center|title CENTER_START CENTER_END CENTER_LEVEL|-";

type AccountRows = BTreeMap<String, Vec<i128>>;
type FormatRows = BTreeMap<String, AccountRows>;
type GroupRows = BTreeMap<String, FormatRows>;
type CenterRows = BTreeMap<String, GroupRows>;

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 17 || args.get(2).is_none_or(|value| value != "emitir") {
        return Err(USAGE.into());
    }

    emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        &args[15].to_string_lossy(),
        &args[16].to_string_lossy(),
        std::io::stdout().lock(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn emitir(
    costs_path: &Path,
    accounts_path: &Path,
    formats_path: &Path,
    tables_path: &Path,
    initial_period: &str,
    final_period: &str,
    currency: &str,
    format_table: &str,
    account_digits: &str,
    include_acm: &str,
    center_mode: &str,
    center_start: &str,
    center_end: &str,
    center_level: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let periods = period_range(initial_period, final_period)?;
    if !matches!(currency, "MN" | "US" | "TERMINAL") {
        return Err("currency must be MN, US, or TERMINAL".into());
    }
    if !matches!(format_table, "11" | "13" | "21" | "23") {
        return Err("format table must be 11, 13, 21, or 23".into());
    }
    let account_digits = account_digits.parse::<usize>()?;
    if ![2, 3, 5, 12].contains(&account_digits) {
        return Err("account digits must be 2, 3, 5, or 12".into());
    }
    if !matches!(include_acm, "ACM" | "SIN_ACM") {
        return Err("ACM option must be ACM or SIN_ACM".into());
    }

    let accounts = ganancias_perdidas::load_accounts(&fs::read(accounts_path)?, format_table)?;
    let format_names = ganancias_perdidas::load_format_names(formats_path, format_table)?;
    let table_names = load_ctgyp30_table_names(tables_path)?;
    validate_center_selection(
        center_mode,
        center_start,
        center_end,
        center_level,
        &table_names,
    )?;

    let details = read_costs(
        costs_path,
        &periods,
        currency,
        format_table,
        account_digits,
        include_acm,
        center_mode,
        center_start,
        center_end,
        center_level,
        &accounts,
        &format_names,
    )?;
    if details.is_empty() {
        return Err("no CTCOST rows match the selected months and filters".into());
    }

    write_ctgyp30_workpaper(
        out,
        &periods,
        currency,
        format_table,
        account_digits,
        include_acm,
        center_mode,
        center_start,
        center_end,
        center_level,
        &table_names,
        &accounts,
        &format_names,
        &details,
    )
}

fn period_range(initial: &str, final_period: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let (initial_year, initial_month) = split_period(initial)?;
    let (final_year, final_month) = split_period(final_period)?;
    if initial_year != final_year {
        return Err("initial and final periods must be in the same year".into());
    }
    if initial_month > final_month {
        return Err("initial period must be on or before final period".into());
    }
    Ok((initial_month..=final_month)
        .map(|month| format!("{initial_year}{month:02}"))
        .collect())
}

fn split_period(period: &str) -> Result<(&str, u8), Box<dyn Error>> {
    let bytes = period.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err("periods must use YYYYMM".into());
    }
    let month = period[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be between 01 and 12".into());
    }
    Ok((&period[..4], month))
}

fn load_ctgyp30_table_names(
    path: &Path,
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!(
                "general-table row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let key = (row[table].trim().to_owned(), row[code].trim().to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(
                format!("general-table row {} has an empty table or code", index + 2).into(),
            );
        }
        if names
            .insert(key.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate general-table code {}:{}", key.0, key.1).into());
        }
    }
    Ok(names)
}

fn validate_center_selection(
    mode: &str,
    start: &str,
    end: &str,
    level: &str,
    tables: &HashMap<(String, String), String>,
) -> Result<(), Box<dyn Error>> {
    match mode {
        "all" if start == "-" && end == "-" && level == "-" => Ok(()),
        "center" => {
            if !tables.contains_key(&("05".to_owned(), start.to_owned())) {
                return Err(format!("unknown initial Table 05 center {start}").into());
            }
            if !tables.contains_key(&("05".to_owned(), end.to_owned())) {
                return Err(format!("unknown final Table 05 center {end}").into());
            }
            if start > end {
                return Err("initial cost center must be on or before final cost center".into());
            }
            if level != "-" {
                return Err("center mode requires CENTER_LEVEL -".into());
            }
            Ok(())
        }
        "title" => {
            let level = level.parse::<usize>()?;
            if !(1..=6).contains(&level) {
                return Err("title center level must be between 1 and 6".into());
            }
            if start.chars().count() != level || end.chars().count() != level {
                return Err("title bounds must match the selected center level".into());
            }
            if !tables.contains_key(&("04".to_owned(), start.to_owned())) {
                return Err(format!("unknown initial Table 04 title {start}").into());
            }
            if !tables.contains_key(&("04".to_owned(), end.to_owned())) {
                return Err(format!("unknown final Table 04 title {end}").into());
            }
            if start > end {
                return Err("initial title must be on or before final title".into());
            }
            Ok(())
        }
        _ => Err("center mode must be all, center, or title".into()),
    }
}

#[allow(clippy::too_many_arguments)]
fn read_costs(
    path: &Path,
    periods: &[String],
    currency: &str,
    format_table: &str,
    account_digits: usize,
    include_acm: &str,
    center_mode: &str,
    center_start: &str,
    center_end: &str,
    center_level: &str,
    accounts: &HashMap<String, ganancias_perdidas::Account>,
    format_names: &HashMap<String, String>,
) -> Result<CenterRows, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let period = column(&headers, "CT_FECPRO2")?;
    let account = column(&headers, "CT_CUENTA")?;
    let center = column(&headers, "CT_CENCOS")?;
    let (debit_name, credit_name) = match currency {
        "MN" => ("CT_MNDEBE", "CT_MNHABER"),
        "US" => ("CT_USDEBE", "CT_USHABER"),
        "TERMINAL" => ("CT_TEDEBE", "CT_TEHABER"),
        _ => return Err("currency must be MN, US, or TERMINAL".into()),
    };
    let debit = column(&headers, debit_name).map_err(|error| {
        if currency == "TERMINAL" {
            format!("TERMINAL currency requires CTCOST column {debit_name}: {error}")
        } else {
            error.to_string()
        }
    })?;
    let credit = column(&headers, credit_name).map_err(|error| {
        if currency == "TERMINAL" {
            format!("TERMINAL currency requires CTCOST column {credit_name}: {error}")
        } else {
            error.to_string()
        }
    })?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let month_indexes = periods
        .iter()
        .enumerate()
        .map(|(index, period)| (period.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut totals = CenterRows::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("CTCOST row {} has the wrong number of columns", index + 2).into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let Some(month_index) = month_indexes.get(row[period].trim()) else {
            continue;
        };
        let account_code = row[account].trim();
        let Some(account_data) = accounts.get(account_code) else {
            continue;
        };
        if account_data.kind == "X" || account_data.format_code.is_empty() {
            continue;
        }
        if include_acm == "SIN_ACM" && account_data.inflation_adjustment.trim() != "N" {
            continue;
        }
        let format_name = format_names.get(&account_data.format_code).ok_or_else(|| {
            format!(
                "Table {format_table} is missing account format {}",
                account_data.format_code
            )
        })?;
        let center_code = row[center].trim();
        let center_key = selected_center(
            center_mode,
            center_code,
            center_start,
            center_end,
            center_level,
        )?;
        let Some(center_key) = center_key else {
            continue;
        };
        let account_prefix = account_code
            .chars()
            .take(account_digits)
            .collect::<String>();
        let format_group = format_group_code(&account_data.format_code)?;
        let debit = cents(row[debit].trim()).map_err(|error| {
            format!("CTCOST row {} has invalid {debit_name}: {error}", index + 2)
        })?;
        let credit = cents(row[credit].trim()).map_err(|error| {
            format!(
                "CTCOST row {} has invalid {credit_name}: {error}",
                index + 2
            )
        })?;
        let mut net = debit
            .checked_sub(credit)
            .ok_or("CTCOST movement overflow")?;
        if format_name.trim_end().ends_with('-') {
            net = net.checked_neg().ok_or("CTCOST signed movement overflow")?;
        }
        let account_totals = totals
            .entry(center_key)
            .or_default()
            .entry(format_group)
            .or_default()
            .entry(account_data.format_code.clone())
            .or_default()
            .entry(account_prefix)
            .or_insert_with(|| vec![0; periods.len()]);
        account_totals[*month_index] = account_totals[*month_index]
            .checked_add(net)
            .ok_or("CTGYP30 monthly total overflow")?;
    }
    Ok(totals)
}

fn selected_center(
    mode: &str,
    code: &str,
    start: &str,
    end: &str,
    level: &str,
) -> Result<Option<String>, Box<dyn Error>> {
    match mode {
        "all" => Ok(Some(String::new())),
        "center" => Ok((start..=end).contains(&code).then(|| code.to_owned())),
        "title" => {
            let level = level.parse::<usize>()?;
            let prefix = code.get(..level).unwrap_or(code);
            Ok((start..=end).contains(&prefix).then(|| prefix.to_owned()))
        }
        _ => Err("center mode must be all, center, or title".into()),
    }
}

fn format_group_code(format_code: &str) -> Result<String, Box<dyn Error>> {
    let prefix = format_code
        .get(..2)
        .ok_or_else(|| format!("format code {format_code:?} must contain at least two bytes"))?;
    Ok(format!("{prefix}00"))
}

#[allow(clippy::too_many_arguments)]
fn write_ctgyp30_workpaper(
    out: impl Write,
    periods: &[String],
    currency: &str,
    format_table: &str,
    account_digits: usize,
    include_acm: &str,
    center_mode: &str,
    center_start: &str,
    center_end: &str,
    center_level: &str,
    table_names: &HashMap<(String, String), String>,
    accounts: &HashMap<String, ganancias_perdidas::Account>,
    format_names: &HashMap<String, String>,
    details: &CenterRows,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut headers = vec![
        "record_type".to_owned(),
        "scope".to_owned(),
        "initial_period".to_owned(),
        "final_period".to_owned(),
        "currency".to_owned(),
        "format_table".to_owned(),
        "account_digits".to_owned(),
        "include_acm".to_owned(),
        "center_mode".to_owned(),
        "center_start".to_owned(),
        "center_end".to_owned(),
        "center_level".to_owned(),
        "center_code".to_owned(),
        "center_name".to_owned(),
        "format_group".to_owned(),
        "format_group_name".to_owned(),
        "format_code".to_owned(),
        "format_name".to_owned(),
        "account".to_owned(),
        "account_name".to_owned(),
        "label".to_owned(),
    ];
    headers.extend(periods.iter().cloned());
    headers.push("total".to_owned());
    writer.write_record(headers)?;

    let center_level = if center_level == "-" {
        String::new()
    } else {
        center_level.to_owned()
    };
    let mut meta = vec![
        "meta".to_owned(),
        "partial".to_owned(),
        periods.first().cloned().unwrap_or_default(),
        periods.last().cloned().unwrap_or_default(),
        currency.to_owned(),
        format_table.to_owned(),
        account_digits.to_string(),
        include_acm.to_owned(),
        center_mode.to_owned(),
        center_start.to_owned(),
        center_end.to_owned(),
        center_level.clone(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];
    meta.extend(std::iter::repeat_n(String::new(), periods.len() + 1));
    writer.write_record(meta)?;

    let mut grand_total = vec![0; periods.len()];
    for (center_code, groups) in details {
        let center_name = if center_code.is_empty() {
            String::new()
        } else {
            table_names
                .get(&(
                    if center_mode == "title" { "04" } else { "05" }.to_owned(),
                    center_code.clone(),
                ))
                .cloned()
                .unwrap_or_default()
        };
        if !center_code.is_empty() {
            write_ctgyp30_row(
                &mut writer,
                periods,
                "center",
                center_code,
                &center_name,
                "",
                "",
                "",
                "",
                "",
                "",
                "Centro",
                &vec![0; periods.len()],
            )?;
        }

        let mut center_total = vec![0; periods.len()];
        for (group_code, formats) in groups {
            let group_name = format_names.get(group_code).cloned().unwrap_or_default();
            write_ctgyp30_row(
                &mut writer,
                periods,
                "format_group",
                center_code,
                &center_name,
                group_code,
                &group_name,
                "",
                "",
                "",
                "",
                "",
                &vec![0; periods.len()],
            )?;
            let mut group_total = vec![0; periods.len()];
            for (format_code, account_rows) in formats {
                let format_name = format_names.get(format_code).cloned().unwrap_or_default();
                write_ctgyp30_row(
                    &mut writer,
                    periods,
                    "format",
                    center_code,
                    &center_name,
                    group_code,
                    &group_name,
                    format_code,
                    &format_name,
                    "",
                    "",
                    "",
                    &vec![0; periods.len()],
                )?;
                let mut format_total = vec![0; periods.len()];
                for (account_code, month_values) in account_rows {
                    let account_name = accounts
                        .get(account_code)
                        .map(|account| account.name.trim().to_owned())
                        .unwrap_or_default();
                    write_ctgyp30_row(
                        &mut writer,
                        periods,
                        "detail",
                        center_code,
                        &center_name,
                        group_code,
                        &group_name,
                        format_code,
                        &format_name,
                        account_code,
                        &account_name,
                        "",
                        month_values,
                    )?;
                    add_months(&mut format_total, month_values)?;
                }
                write_ctgyp30_row(
                    &mut writer,
                    periods,
                    "format_total",
                    center_code,
                    &center_name,
                    group_code,
                    &group_name,
                    format_code,
                    &format_name,
                    "",
                    "",
                    "Total formato",
                    &format_total,
                )?;
                add_months(&mut group_total, &format_total)?;
            }
            write_ctgyp30_row(
                &mut writer,
                periods,
                "group_total",
                center_code,
                &center_name,
                group_code,
                &group_name,
                "",
                "",
                "",
                "",
                "Total rubro",
                &group_total,
            )?;
            add_months(&mut center_total, &group_total)?;
        }
        if !center_code.is_empty() {
            write_ctgyp30_row(
                &mut writer,
                periods,
                "center_total",
                center_code,
                &center_name,
                "",
                "",
                "",
                "",
                "",
                "",
                "Total centro",
                &center_total,
            )?;
        }
        add_months(&mut grand_total, &center_total)?;
    }
    write_ctgyp30_row(
        &mut writer,
        periods,
        "grand_total",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "Resultados finales",
        &grand_total,
    )?;
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_ctgyp30_row(
    writer: &mut csv::Writer<impl Write>,
    periods: &[String],
    record_type: &str,
    center_code: &str,
    center_name: &str,
    group_code: &str,
    group_name: &str,
    format_code: &str,
    format_name: &str,
    account_code: &str,
    account_name: &str,
    label: &str,
    amounts: &[i128],
) -> Result<(), Box<dyn Error>> {
    if amounts.len() != periods.len() {
        return Err("CTGYP30 row has the wrong number of months".into());
    }
    let total = amounts.iter().try_fold(0_i128, |sum, amount| {
        sum.checked_add(*amount).ok_or("CTGYP30 total overflow")
    })?;
    let mut row = vec![
        record_type.to_owned(),
        "partial".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        center_code.to_owned(),
        center_name.to_owned(),
        group_code.to_owned(),
        group_name.to_owned(),
        format_code.to_owned(),
        format_name.to_owned(),
        account_code.to_owned(),
        account_name.to_owned(),
        label.to_owned(),
    ];
    for amount in amounts {
        row.push(money(*amount));
    }
    row.push(money(total));
    writer.write_record(row)?;
    Ok(())
}

fn add_months(target: &mut [i128], source: &[i128]) -> Result<(), Box<dyn Error>> {
    if target.len() != source.len() {
        return Err("CTGYP30 totals have different month counts".into());
    }
    for (target, source) in target.iter_mut().zip(source) {
        *target = target
            .checked_add(*source)
            .ok_or("CTGYP30 total overflow")?;
    }
    Ok(())
}
