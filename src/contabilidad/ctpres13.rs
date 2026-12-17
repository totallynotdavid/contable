use crate::{
    contabilidad::importes::money,
    contabilidad::{
        centros_costo,
        comprobantes::{conversion, valid_date},
        ctpres30, tipo_cambio,
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const FIXED_HEADERS: [&str; 13] = [
    "record_type",
    "parity",
    "currency",
    "budget_currency",
    "month_start",
    "month_end",
    "rate_date",
    "break_by_center",
    "spacing",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_start: &'a str,
    pub month_end: &'a str,
    pub rate_date: &'a str,
    pub break_by_center: &'a str,
    pub spacing: &'a str,
}

struct Account {
    name: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    center: String,
    account: String,
}

pub fn emitir(
    budget_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    rates_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let months = month_range(selection.month_start, selection.month_end)?;
    validate_selection(selection)?;
    let rows = ctpres30::read_report_rows(&fs::read(budget_path)?)?;
    let budget_currency = rows
        .first()
        .map(|row| row.currency.clone())
        .ok_or("budget file contains no entries")?;
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let centers = centros_costo::load_centers(&fs::read(centers_path)?)?;
    let rate = if budget_currency == selection.currency {
        None
    } else {
        let date = selection.rate_date;
        if date == "-" || !valid_date(date) {
            return Err("conversion requires a valid exchange-rate date".into());
        }
        let path = rates_path.ok_or("conversion requires an exchange-rate CSV")?;
        let rate = tipo_cambio::resolver_tasa(path, date, "US", "sell")?;
        Some(tipo_cambio::rate_units(&rate)?)
    };

    let month_indexes = months
        .iter()
        .enumerate()
        .map(|(index, month)| (month.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut grouped = BTreeMap::<GroupKey, Vec<i128>>::new();
    for row in rows {
        let Some(&month_index) = month_indexes.get(row.period.as_str()) else {
            continue;
        };
        let _account = accounts
            .get(&row.account)
            .ok_or_else(|| format!("unknown account {}", row.account))?;
        let center = if selection.break_by_center == "S" && row.basis == "cost-center" {
            if !centers.contains_key(&row.cost_center) {
                return Err(format!("unknown cost center {}", row.cost_center).into());
            }
            row.cost_center
        } else {
            String::new()
        };
        let amount = if let Some(rate) = rate {
            conversion::convert_amount(row.amount, rate, &budget_currency)
                .map_err(|error| error.to_owned())?
        } else {
            row.amount
        };
        let amounts = grouped
            .entry(GroupKey {
                center,
                account: row.account,
            })
            .or_insert_with(|| vec![0; months.len()]);
        amounts[month_index] = amounts[month_index]
            .checked_add(amount)
            .ok_or("budget amount overflow")?;
    }

    let account_names = accounts
        .into_iter()
        .map(|(code, account)| (code, account.name))
        .collect::<HashMap<_, _>>();
    write_report(
        grouped,
        &account_names,
        &centers,
        months,
        &budget_currency,
        selection,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.break_by_center != "S" && selection.break_by_center != "N" {
        return Err("cost-center break must be S or N".into());
    }
    if selection.spacing != "1" && selection.spacing != "2" {
        return Err("spacing must be 1 or 2".into());
    }
    if selection.rate_date != "-" && !valid_date(selection.rate_date) {
        return Err("rate date must be YYYY-MM-DD or -".into());
    }
    Ok(())
}

fn month_range(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    ctpres30::validate_period(start)?;
    ctpres30::validate_period(end)?;
    let index = |value: &str| -> Result<i32, Box<dyn Error>> {
        let year = value[..4].parse::<i32>()?;
        let month = value[5..].parse::<i32>()?;
        Ok(year * 12 + month - 1)
    };
    let start_index = index(start)?;
    let end_index = index(end)?;
    if start_index > end_index {
        return Err("month range start must not be greater than end".into());
    }
    if end_index - start_index >= 12 {
        return Err("budget report range must contain at most 12 months".into());
    }
    Ok((start_index..=end_index)
        .map(|month_index| {
            let year = month_index / 12;
            let month = month_index % 12 + 1;
            format!("{year:04}-{month:02}")
        })
        .collect())
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        if account_code.is_empty() {
            return Err(format!("account row {} has an empty code", index + 2).into());
        }
        let account = Account {
            name: row[name].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn write_report(
    grouped: BTreeMap<GroupKey, Vec<i128>>,
    account_names: &HashMap<String, String>,
    centers: &BTreeMap<String, String>,
    months: Vec<String>,
    budget_currency: &str,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut headers = FIXED_HEADERS
        .iter()
        .map(|header| header.to_string())
        .collect::<Vec<_>>();
    headers.extend(months.iter().cloned());
    headers.push("total".to_owned());
    writer.write_record(&headers)?;

    let mut criteria = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        selection.currency.to_owned(),
        budget_currency.to_owned(),
        selection.month_start.to_owned(),
        selection.month_end.to_owned(),
        selection.rate_date.to_owned(),
        selection.break_by_center.to_owned(),
        selection.spacing.to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];
    criteria.extend((0..months.len() + 1).map(|_| String::new()));
    writer.write_record(criteria)?;

    let mut grand_total = vec![0_i128; months.len()];
    let mut center_total = vec![0_i128; months.len()];
    let mut current_center: Option<String> = None;
    for (key, amounts) in &grouped {
        if selection.break_by_center == "S" && current_center.as_deref() != Some(&key.center) {
            if let Some(center) = current_center.take() {
                write_total(
                    &mut writer,
                    "center_total",
                    &center,
                    centers,
                    &center_total,
                    budget_currency,
                    selection,
                )?;
                center_total.fill(0);
            }
            current_center = Some(key.center.clone());
        }
        for (total, amount) in grand_total.iter_mut().zip(amounts) {
            *total = (*total)
                .checked_add(*amount)
                .ok_or("budget total overflow")?;
        }
        for (total, amount) in center_total.iter_mut().zip(amounts) {
            *total = (*total)
                .checked_add(*amount)
                .ok_or("center total overflow")?;
        }
        let center_name = if key.center.is_empty() {
            "SIN CENTRO"
        } else {
            centers
                .get(&key.center)
                .map(String::as_str)
                .unwrap_or_default()
        };
        let account_name = account_names
            .get(&key.account)
            .map(String::as_str)
            .unwrap_or_default();
        write_row(
            &mut writer,
            "detail",
            &key.center,
            center_name,
            &key.account,
            account_name,
            amounts,
            budget_currency,
            selection,
        )?;
    }
    if selection.break_by_center == "S" {
        if let Some(center) = current_center {
            write_total(
                &mut writer,
                "center_total",
                &center,
                centers,
                &center_total,
                budget_currency,
                selection,
            )?;
        }
    }
    write_row(
        &mut writer,
        "grand_total",
        "",
        "",
        "",
        "",
        &grand_total,
        budget_currency,
        selection,
    )?;
    writer.flush()?;
    Ok(())
}

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    kind: &str,
    center: &str,
    centers: &BTreeMap<String, String>,
    amounts: &[i128],
    budget_currency: &str,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let center_name = if center.is_empty() {
        "SIN CENTRO"
    } else {
        centers.get(center).map(String::as_str).unwrap_or_default()
    };
    write_row(
        writer,
        kind,
        center,
        center_name,
        "",
        "",
        amounts,
        budget_currency,
        selection,
    )
}

#[allow(clippy::too_many_arguments)]
fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    center: &str,
    center_name: &str,
    account: &str,
    account_name: &str,
    amounts: &[i128],
    budget_currency: &str,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let total = amounts.iter().try_fold(0_i128, |sum, amount| {
        sum.checked_add(*amount).ok_or("budget total overflow")
    })?;
    let mut row = vec![
        record_type.to_owned(),
        "partial".to_owned(),
        selection.currency.to_owned(),
        budget_currency.to_owned(),
        selection.month_start.to_owned(),
        selection.month_end.to_owned(),
        selection.rate_date.to_owned(),
        selection.break_by_center.to_owned(),
        selection.spacing.to_owned(),
        center.to_owned(),
        center_name.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
    ];
    row.extend(amounts.iter().map(|amount| money(*amount)));
    row.push(money(total));
    writer.write_record(row)?;
    Ok(())
}
