use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, centros_costo},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

struct Account {
    alternate_costs_format: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    cost_centers: &Path,
    through_month: &str,
    currency: &str,
    center_start: &str,
    center_end: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let months = months_through(through_month)?;
    let year = through_month[..4].to_owned();

    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let selected_centers = select_centers(&centers, center_start, center_end)?;
    let account_data = fs::read(accounts)?;
    let accounts_by_code = load_accounts(&account_data)?;
    let format_names = load_format_names(formats)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        through_month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        Some(cost_centers),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let totals = accumulate(
        journal,
        &year,
        &months,
        currency,
        &selected_centers,
        &accounts_by_code,
    )?;
    write_workpaper(
        totals,
        &selected_centers,
        &format_names,
        &year,
        currency,
        &months,
        out,
    )
}

fn months_through(month: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must be YYYY-MM".into());
    }
    let last_month = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&last_month) {
        return Err("month must be YYYY-MM".into());
    }
    let year = &month[..4];
    Ok((1..=last_month)
        .map(|number| format!("{year}-{number:02}"))
        .collect())
}

fn select_centers(
    centers: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    if start > end {
        return Err("cost center start must not be greater than end".into());
    }
    if !centers.contains_key(start) || !centers.contains_key(end) {
        return Err("cost center range endpoints must exist in the cost-center CSV".into());
    }
    Ok(centers
        .range(start.to_owned()..=end.to_owned())
        .map(|(code, name)| (code.clone(), name.clone()))
        .collect())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let alternate_costs_format = column(&headers, "alternate_costs_format")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            alternate_costs_format: row[alternate_costs_format].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != "72" {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if rubric.is_empty() {
            return Err("Table 72 alternate cost-format code is required".into());
        }
        if names
            .insert(rubric.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 72 alternate cost format {rubric}").into());
        }
    }
    Ok(names)
}

fn accumulate(
    journal: &Path,
    year: &str,
    months: &[String],
    currency: &str,
    centers: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<(String, String), Vec<Totals>>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String), Vec<Totals>>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let period = row[date]
            .get(..7)
            .ok_or("journal date must use YYYY-MM-DD")?;
        if &period[..4] != year || row[source_currency] != *currency {
            continue;
        }
        let Some(month_index) = months.iter().position(|month| month == period) else {
            continue;
        };
        let center_code = &row[center];
        if !centers.contains_key(center_code) {
            continue;
        }
        let account_code = &row[account];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if account.alternate_costs_format.is_empty() {
            continue;
        }
        let monthly_totals = totals
            .entry((
                center_code.to_owned(),
                account.alternate_costs_format.clone(),
            ))
            .or_insert_with(|| {
                (0..months.len())
                    .map(|_| Totals::default())
                    .collect::<Vec<_>>()
            });
        let total = &mut monthly_totals[month_index];
        let amount = cents(&row[amount])?;
        match &row[side] {
            "D" | "+" => {
                total.debit = total
                    .debit
                    .checked_add(amount)
                    .ok_or("cost debit overflow")?;
            }
            "H" | "-" => {
                total.credit = total
                    .credit
                    .checked_add(amount)
                    .ok_or("cost credit overflow")?;
            }
            _ => return Err("invalid debit/credit side".into()),
        }
    }
    Ok(totals)
}

fn write_workpaper(
    totals: BTreeMap<(String, String), Vec<Totals>>,
    centers: &BTreeMap<String, String>,
    format_names: &HashMap<String, String>,
    year: &str,
    currency: &str,
    months: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut header = vec![
        "year".to_owned(),
        "currency".to_owned(),
        "cost_center".to_owned(),
        "cost_center_name".to_owned(),
        "rubric".to_owned(),
        "rubric_name".to_owned(),
    ];
    for month in months {
        header.extend([format!("{month}_debit"), format!("{month}_credit")]);
    }
    writer.write_record(header)?;

    for ((center, rubric), monthly_totals) in totals {
        let center_name = centers
            .get(&center)
            .ok_or_else(|| format!("cost center {center} is missing from the selected range"))?;
        let rubric_name = format_names
            .get(&rubric)
            .map(String::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("alternate cost format {rubric} has no Table 72 name"))?;
        let mut row = vec![
            year.to_owned(),
            currency.to_owned(),
            center,
            center_name.clone(),
            rubric.clone(),
            rubric_name.to_owned(),
        ];
        for totals in monthly_totals {
            row.extend([money(totals.debit), money(totals.credit)]);
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
