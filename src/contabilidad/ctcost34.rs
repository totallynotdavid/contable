use crate::{
    contabilidad::{centros_costo, consolidacion, periodos},
    vouchers::{cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy)]
pub enum Centers<'a> {
    Range { start: &'a str, end: &'a str },
    Title(&'a str),
}

impl<'a> Centers<'a> {
    fn validate(self, centers: &BTreeMap<String, String>) -> Result<(), Box<dyn Error>> {
        match self {
            Self::Range { start, end } => {
                if start > end {
                    return Err("cost center start must not be greater than end".into());
                }
                if !centers.contains_key(start) || !centers.contains_key(end) {
                    return Err(
                        "cost center range endpoints must exist in the cost-center CSV".into(),
                    );
                }
            }
            Self::Title(title) => {
                if !(2..=6).contains(&title.len())
                    || !title.bytes().all(|byte| byte.is_ascii_alphanumeric())
                {
                    return Err(
                        "cost center title must contain two to six letters or digits".into(),
                    );
                }
                if !centers.keys().any(|code| code.starts_with(title)) {
                    return Err(format!("no cost center starts with title {title}").into());
                }
            }
        }
        Ok(())
    }

    fn contains(self, center: &str) -> bool {
        match self {
            Self::Range { start, end } => start <= center && center <= end,
            Self::Title(title) => center.starts_with(title),
        }
    }

    fn fields(self) -> [&'a str; 3] {
        match self {
            Self::Range { start, end } => [start, end, ""],
            Self::Title(title) => ["", "", title],
        }
    }
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

struct Account {
    name: String,
    cost_format: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    cost_centers: &Path,
    month: &str,
    currency: &str,
    centers: Centers<'_>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    periodos::validar_consolidado(periods, month)?;
    centers.validate(&centros_costo::load_centers(&fs::read(cost_centers)?)?)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Some(cost_centers),
        annexes,
        document_types,
    )?;

    let account_map = load_accounts(&fs::read(accounts)?)?;
    let format_names = load_format_names(formats)?;
    let totals = accumulate(&fs::read(journal)?, month, currency, centers, &account_map)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "through_month",
        "currency",
        "center_start",
        "center_end",
        "center_title",
        "rubric",
        "rubric_name",
        "account",
        "account_name",
        "month",
        "debit",
        "credit",
    ])?;
    let [center_start, center_end, center_title] = centers.fields();
    for ((rubric, account, row_month), totals) in totals {
        let rubric_name = format_names
            .get(&rubric)
            .map(String::as_str)
            .unwrap_or_default();
        writer.write_record([
            month,
            currency,
            center_start,
            center_end,
            center_title,
            &rubric,
            rubric_name,
            &account,
            &account_map[&account].name,
            &row_month,
            &money(totals.debit),
            &money(totals.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_format = column(&headers, "cost_format")?;
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let account = Account {
            name: row[name].trim().to_owned(),
            cost_format: row[cost_format].trim().to_owned(),
        };
        if accounts.insert(row[code].to_owned(), account).is_some() {
            return Err(format!("duplicate account {}", &row[code]).into());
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
        if row[table].trim() != "12" {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if rubric.is_empty() {
            return Err("Table 12 cost-format code is required".into());
        }
        if names
            .insert(rubric.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 12 cost format {rubric}").into());
        }
    }
    Ok(names)
}

fn accumulate(
    journal: &[u8],
    month: &str,
    currency: &str,
    centers: Centers<'_>,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<(String, String, String), Totals>, Box<dyn Error>> {
    let first_month = format!("{}-01", &month[..4]);
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let mut totals = BTreeMap::<(String, String, String), Totals>::new();

    for row in reader.records() {
        let row = row?;
        let row_month = &row[date][..7];
        if row_month < first_month.as_str()
            || row_month > month
            || row[source_currency] != *currency
            || row[center].is_empty()
            || !centers.contains(&row[center])
        {
            continue;
        }
        let account_code = &row[account];
        let cost_format = &accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?
            .cost_format;
        if cost_format.is_empty() {
            continue;
        }
        let total = totals
            .entry((
                cost_format.clone(),
                account_code.to_owned(),
                row_month.to_owned(),
            ))
            .or_default();
        let amount = cents(&row[amount])?;
        let side_total = match &row[side] {
            "D" | "+" => &mut total.debit,
            "H" | "-" => &mut total.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *side_total = side_total
            .checked_add(amount)
            .ok_or("cost total overflow")?;
    }
    Ok(totals)
}
