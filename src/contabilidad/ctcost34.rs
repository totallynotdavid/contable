use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{centros_costo, consolidacion, periodos},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy)]
pub struct Centers<'a> {
    pub start: &'a str,
    pub end: &'a str,
    pub level: usize,
}

impl<'a> Centers<'a> {
    fn validate(self, centers: &BTreeMap<String, String>) -> Result<(), Box<dyn Error>> {
        if self.start > self.end {
            return Err("cost center start must not be greater than end".into());
        }
        if !centers.contains_key(self.start) || !centers.contains_key(self.end) {
            return Err("cost center range endpoints must exist in the cost-center CSV".into());
        }
        if !(1..=5).contains(&self.level) {
            return Err("cost center level must be between 1 and 5 characters".into());
        }
        Ok(())
    }

    fn contains(self, center: &str) -> bool {
        self.start <= center && center <= self.end
    }

    fn group(self, center: &str) -> String {
        center.chars().take(self.level).collect()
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
    periodos::validar_consolidado_mes(periods, periodos::MesContable::parse(month)?)?;
    let center_names = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    centers.validate(&center_names)?;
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
        "center_level",
        "cost_center",
        "cost_center_name",
        "rubric",
        "rubric_name",
        "account",
        "account_name",
        "month",
        "debit",
        "credit",
    ])?;
    let center_level = centers.level.to_string();
    for ((center, rubric, account, row_month), totals) in totals {
        let center_name = center_names
            .get(&center)
            .map(String::as_str)
            .unwrap_or_default();
        let rubric_name = format_names
            .get(&rubric)
            .map(String::as_str)
            .unwrap_or_default();
        writer.write_record([
            month,
            currency,
            centers.start,
            centers.end,
            &center_level,
            &center,
            center_name,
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
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_format = column(&headers, "cost_format")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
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
) -> Result<BTreeMap<(String, String, String, String), Totals>, Box<dyn Error>> {
    let first_month = format!("{}-01", &month[..4]);
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String, String, String), Totals>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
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
                centers.group(&row[center]),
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
