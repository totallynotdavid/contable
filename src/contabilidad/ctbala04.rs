use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::periodos,
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

#[derive(Clone)]
struct Account {
    kind: String,
    format_code: String,
    inflation_adjustment: bool,
}

#[derive(Clone)]
struct Rubric {
    name: String,
    position: usize,
}

#[derive(Default)]
struct Totals {
    historical: i128,
    adjustment: i128,
}

pub fn emitir(
    periods: &Path,
    accounts: &Path,
    formats: &Path,
    balances: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    include_zero_rubrics: bool,
    include_order_accounts: bool,
    print_mode: &str,
    page_break_passive: bool,
    language: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "10" | "20") {
        return Err("balance format must be 10 or 20".into());
    }
    if !matches!(print_mode, "dos-columnas" | "continuo") {
        return Err("print mode must be dos-columnas or continuo".into());
    }
    if page_break_passive && print_mode != "continuo" {
        return Err("page break in liabilities is available only in continuous mode".into());
    }
    if !matches!(language, "es" | "en") {
        return Err("language must be es or en".into());
    }
    periodos::validar_consolidado_mes(periods, periodos::MesContable::parse(month)?)?;

    let account_map = load_accounts(accounts, format_table)?;
    let rubric_map = load_rubrics(formats, format_table)?;
    let mut totals = load_balances(
        balances,
        month,
        currency,
        format_table,
        include_order_accounts,
        &account_map,
        &rubric_map,
    )?;

    if include_zero_rubrics {
        for code in rubric_map.keys() {
            totals.entry(("A".to_owned(), code.clone())).or_default();
            totals.entry(("P".to_owned(), code.clone())).or_default();
            if include_order_accounts {
                totals.entry(("O".to_owned(), code.clone())).or_default();
            }
        }
    }

    write_report(month, currency, format_table, totals, &rubric_map, out)
}

fn load_accounts(
    path: &Path,
    format_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let kind = column(&headers, "type")?;
    let format_column = column(
        &headers,
        if format_table == "10" {
            "balance_sheet_format"
        } else {
            "alternate_balance_sheet_format"
        },
    )?;
    let acm_column = headers
        .iter()
        .position(|header| header == "inflation_adjustment");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        let acm = acm_column
            .and_then(|index| row.get(index))
            .unwrap_or_default()
            .trim();
        if !matches!(acm, "" | "S" | "N") {
            return Err(
                format!("account {account_code} has invalid inflation_adjustment {acm}").into(),
            );
        }
        let account = Account {
            kind: row[kind].trim().to_owned(),
            format_code: row[format_column].trim().to_owned(),
            inflation_adjustment: acm == "S",
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_rubrics(path: &Path, table: &str) -> Result<HashMap<String, Rubric>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table_column = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut rubrics = HashMap::new();

    for (position, row) in reader.records().enumerate() {
        let row = row?;
        if row[table_column].trim() != table {
            continue;
        }
        let rubric_code = row[code].trim().to_owned();
        if rubric_code.is_empty() {
            return Err(format!("Table {table} rubric code is required").into());
        }
        if rubrics
            .insert(
                rubric_code.clone(),
                Rubric {
                    name: row[name].trim().to_owned(),
                    position,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate Table {table} rubric {rubric_code}").into());
        }
    }
    Ok(rubrics)
}

fn load_balances(
    path: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    include_order_accounts: bool,
    accounts: &HashMap<String, Account>,
    rubrics: &HashMap<String, Rubric>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let month_column = column(&headers, "month")?;
    let currency_column = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let historical_column = column(&headers, "historical")?;
    let adjustment_column = column(&headers, "adjustment")?;
    let mut seen = HashMap::new();
    let mut totals = BTreeMap::<(String, String), Totals>::new();

    for row in reader.records() {
        let row = row?;
        if row[month_column].trim() != month || row[currency_column].trim() != currency {
            continue;
        }
        let account_code = row[account_column].trim();
        if seen.insert(account_code.to_owned(), ()).is_some() {
            return Err(format!("duplicate CTBALA04 balance for account {account_code}").into());
        }
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
        let historical = cents(&row[historical_column])?;
        let adjustment = cents(&row[adjustment_column])?;
        if !account.inflation_adjustment && adjustment != 0 {
            return Err(format!(
                "account {account_code} has an adjustment but inflation_adjustment is not S"
            )
            .into());
        }
        if !matches!(account.kind.as_str(), "A" | "P")
            && !(include_order_accounts && account.kind == "O")
        {
            continue;
        }
        if !rubrics.contains_key(&account.format_code) {
            return Err(format!(
                "account {account_code} has no matching rubric in Table {format_table} (code {:?})",
                account.format_code
            )
            .into());
        }
        let total = totals
            .entry((account.kind.clone(), account.format_code.clone()))
            .or_default();
        total.historical = total
            .historical
            .checked_add(historical)
            .ok_or("CTBALA04 historical balance overflow")?;
        total.adjustment = total
            .adjustment
            .checked_add(adjustment)
            .ok_or("CTBALA04 adjustment overflow")?;
    }
    Ok(totals)
}

fn write_report(
    month: &str,
    currency: &str,
    format_table: &str,
    groups: BTreeMap<(String, String), Totals>,
    rubrics: &HashMap<String, Rubric>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = groups
        .into_iter()
        .map(|((account_type, code), totals)| {
            let rubric = rubrics
                .get(&code)
                .ok_or_else(|| format!("Table {format_table} rubric {code} is missing"))?;
            Ok((
                rubric.position,
                account_type,
                code,
                rubric.name.clone(),
                totals,
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    rows.sort_by(|left, right| {
        section_order(&left.1)
            .cmp(&section_order(&right.1))
            .then(left.0.cmp(&right.0))
            .then(left.2.cmp(&right.2))
    });

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "scope",
        "month",
        "currency",
        "format_table",
        "account_type",
        "format_code",
        "format_name",
        "historical",
        "adjustment",
        "adjusted",
    ])?;
    for (_, account_type, code, name, totals) in rows {
        let adjusted = totals
            .historical
            .checked_add(totals.adjustment)
            .ok_or("CTBALA04 adjusted balance overflow")?;
        writer.write_record([
            "partial",
            month,
            currency,
            format_table,
            account_type.as_str(),
            code.as_str(),
            name.as_str(),
            &money(totals.historical),
            &money(totals.adjustment),
            &money(adjusted),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn section_order(account_type: &str) -> u8 {
    match account_type {
        "A" => 0,
        "P" => 1,
        _ => 2,
    }
}
