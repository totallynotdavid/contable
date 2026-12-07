use crate::{
    contabilidad::balance_comprobacion,
    vouchers::{cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone)]
struct Account {
    kind: String,
    format_code: String,
}

#[derive(Clone)]
struct Rubric {
    name: String,
    position: usize,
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
    month: &str,
    currency: &str,
    format_table: &str,
    include_zero_rubrics: bool,
    include_order_accounts: bool,
    print_mode: &str,
    page_break_passive: bool,
    language: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(format_table, "10" | "20") {
        return Err("balance format table must be 10 or 20".into());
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

    let mut balances = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        &mut balances,
    )?;

    let account_data = fs::read(accounts)?;
    let account_map = load_accounts(&account_data, format_table)?;
    let rubric_map = load_rubrics(formats, format_table)?;
    let totals = accumulate(
        &balances,
        currency,
        include_order_accounts,
        &account_map,
        &rubric_map,
    )?;

    let mut groups = totals;
    if include_zero_rubrics {
        for rubric in rubric_map.keys() {
            groups.entry(("A".to_owned(), rubric.clone())).or_default();
            groups.entry(("P".to_owned(), rubric.clone())).or_default();
        }
    }
    write_report(month, currency, format_table, groups, &rubric_map, out)
}

fn load_accounts(
    data: &[u8],
    format_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let kind = column(&headers, "type")?;
    let format = column(
        &headers,
        if format_table == "10" {
            "balance_sheet_format"
        } else {
            "alternate_balance_sheet_format"
        },
    )?;
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account_code = row[code].trim().to_owned();
        let account = Account {
            kind: row[kind].trim().to_owned(),
            format_code: row[format].trim().to_owned(),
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

fn accumulate(
    balances: &[u8],
    currency: &str,
    include_order_accounts: bool,
    accounts: &HashMap<String, Account>,
    rubrics: &HashMap<String, Rubric>,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(balances);
    let headers = reader.headers()?.clone();
    let account_column = column(&headers, "account")?;
    let currency_column = column(&headers, "currency")?;
    let debit_column = column(&headers, "debit_balance")?;
    let credit_column = column(&headers, "credit_balance")?;
    let mut totals = BTreeMap::<(String, String), Totals>::new();

    for row in reader.records() {
        let row = row?;
        if row[currency_column] != *currency {
            return Err("balance currency filter returned an unexpected currency".into());
        }
        let account_code = row[account_column].trim();
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
        if !matches!(account.kind.as_str(), "A" | "P")
            && !(include_order_accounts && account.kind == "O")
        {
            continue;
        }
        if account.format_code.is_empty() || !rubrics.contains_key(&account.format_code) {
            continue;
        }
        let total = totals
            .entry((account.kind.clone(), account.format_code.clone()))
            .or_default();
        total.debit = total
            .debit
            .checked_add(cents(&row[debit_column])?)
            .ok_or("rubric debit balance overflow")?;
        total.credit = total
            .credit
            .checked_add(cents(&row[credit_column])?)
            .ok_or("rubric credit balance overflow")?;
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
        "debit_balance",
        "credit_balance",
    ])?;
    for (_, account_type, code, name, totals) in rows {
        writer.write_record([
            "partial",
            month,
            currency,
            format_table,
            account_type.as_str(),
            code.as_str(),
            name.as_str(),
            &money(totals.debit),
            &money(totals.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn section_order(account_type: &str) -> u8 {
    match account_type {
        "A" => 0,
        "P" => 1,
        "O" => 2,
        _ => 3,
    }
}
