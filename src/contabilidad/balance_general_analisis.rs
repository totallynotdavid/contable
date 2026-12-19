use crate::{
    contabilidad::importes::money,
    contabilidad::{
        balance_comprobacion, comprobantes::JournalAmounts, lado_asiento::LadoAsiento,
        plan_de_cuentas,
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
};

struct Account {
    name: String,
    kind: String,
    format_code: String,
}

#[derive(Default)]
struct AccountTotals {
    previous: i128,
    month_debit: i128,
    month_credit: i128,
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
    include_acm: bool,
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
        io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let accounts = load_accounts(&account_data, format_table)?;
    let format_names = load_format_names(formats, format_table)?;
    let totals = accumulate_months(
        journal,
        month,
        currency,
        include_acm,
        &accounts,
        &account_settings,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
        "previous_debit_balance",
        "previous_credit_balance",
        "month_debit",
        "month_credit",
        "current_debit_balance",
        "current_credit_balance",
    ])?;
    let mut report_rows = Vec::new();
    for (code, totals) in totals {
        let Some(account) = accounts.get(&code) else {
            return Err(format!("account {code} is missing from the chart").into());
        };
        let Some(format_name) = format_names.get(&account.format_code) else {
            continue;
        };
        report_rows.push((
            account.format_code.clone(),
            code,
            format_name.clone(),
            account.name.clone(),
            account.kind.clone(),
            totals,
        ));
    }
    report_rows.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    for (format_code, code, format_name, account_name, kind, totals) in report_rows {
        let current = totals
            .previous
            .checked_add(totals.month_debit)
            .and_then(|amount| amount.checked_sub(totals.month_credit))
            .ok_or("balance difference overflow")?;
        let (previous_debit, previous_credit) = split_balance(totals.previous)?;
        let (current_debit, current_credit) = split_balance(current)?;
        writer.write_record([
            format_table.to_owned(),
            format_code,
            format_name,
            code,
            account_name,
            kind,
            currency.to_owned(),
            money(previous_debit),
            money(previous_credit),
            money(totals.month_debit),
            money(totals.month_credit),
            money(current_debit),
            money(current_credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn accumulate_months(
    journal: &Path,
    month: &str,
    currency: &str,
    include_acm: bool,
    accounts: &HashMap<String, Account>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<BTreeMap<String, AccountTotals>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let currency_index = if currency == "MN" { 0 } else { 1 };
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let opening_month = format!("{}-01", &month[..4]);
    let mut totals = BTreeMap::<String, AccountTotals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        let period = &row[date][..7];
        if &period[..4] != &month[..4] || period > month {
            continue;
        }
        let amounts = journal_amounts.amounts_by_currency(&row, index + 2)?;
        let Some(amount) = amounts[currency_index] else {
            continue;
        };
        let code = &row[account];
        let settings = account_settings
            .get(code)
            .ok_or_else(|| format!("unknown account {code}"))?;
        if !matches!(
            settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) || (!include_acm && settings.inflation_adjustment)
        {
            continue;
        }
        let chart_account = accounts
            .get(code)
            .ok_or_else(|| format!("unknown account {code}"))?;
        if chart_account.format_code.is_empty() {
            continue;
        }
        let side = LadoAsiento::from_detail_code(&row[side]).ok_or("invalid debit/credit side")?;
        let signed = if side.is_debit() {
            amount
        } else {
            amount.checked_neg().ok_or("balance overflow")?
        };
        let entry = totals.entry(code.to_owned()).or_default();
        if period < month {
            entry.previous = entry
                .previous
                .checked_add(signed)
                .ok_or("balance total overflow")?;
        } else if period == opening_month && &row[subjournal] == "00" {
            entry.previous = entry
                .previous
                .checked_add(signed)
                .ok_or("balance total overflow")?;
        } else {
            let movement = if side.is_debit() {
                &mut entry.month_debit
            } else {
                &mut entry.month_credit
            };
            *movement = movement
                .checked_add(amount)
                .ok_or("balance total overflow")?;
        }
    }
    Ok(totals)
}

fn split_balance(net: i128) -> Result<(i128, i128), Box<dyn Error>> {
    let debit = net.max(0);
    let credit = if net < 0 {
        net.checked_neg().ok_or("balance difference overflow")?
    } else {
        0
    };
    Ok((debit, credit))
}

fn load_accounts(
    data: &[u8],
    format_table: &str,
) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let format = column(
        &headers,
        if format_table == "10" {
            "balance_sheet_format"
        } else {
            "alternate_balance_sheet_format"
        },
    )?;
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
        let account = row[code].to_owned();
        let format_code = row[format].trim().to_owned();
        let item = Account {
            name: row[name].to_owned(),
            kind: row[kind].trim().to_owned(),
            format_code,
        };
        if accounts.insert(account.clone(), item).is_some() {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(
    path: &Path,
    format_table: &str,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut formats = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != format_table {
            continue;
        }
        let format_code = row[code].trim().to_owned();
        if format_code.is_empty() {
            return Err(format!("Table {format_table} format code is required").into());
        }
        if formats
            .insert(format_code.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(
                format!("duplicate Table {format_table} balance format {format_code}").into(),
            );
        }
    }
    Ok(formats)
}
