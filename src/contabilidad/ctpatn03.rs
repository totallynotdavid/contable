use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, consolidacion, ctpatn01, parametros_generales},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "month",
    "currency",
    "format",
    "company",
    "company_extended",
    "use_extended_company",
    "rubric_code",
    "rubric_name",
    "annex_code",
    "annex_name",
    "account_code",
    "account_name",
    "debit_total",
    "credit_total",
    "amount_status",
    "period_basis",
    "scope",
    "source",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub format: &'a str,
    pub company: &'a str,
    pub company_extended: &'a str,
    pub use_extended_company: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts_path: &Path,
    cost_centers: Option<&Path>,
    annexes: &Path,
    document_types: Option<&Path>,
    items_path: &Path,
    general_tables: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    parametros_generales::exigir_valor(general_tables, "PUANEPAT", "N")?;
    let cutoff = month_end(selection.month)?;
    let period_start = format!("{}-01-01", &selection.month[..4]);
    let annex_data = fs::read(annexes)?;
    let annex_names = anexos::load_names(&annex_data, "N")?;
    if annex_names.is_empty() {
        return Err("annexes.csv contains no active type N patrimonial annexes".into());
    }

    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts_path,
        &cutoff,
        cost_centers,
        Some(annexes),
        document_types,
    )?;

    let items = ctpatn01::load_items(items_path)?;
    if items.is_empty() {
        return Err("equity item table contains no mappings".into());
    }
    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    for item in &items {
        let account = accounts.get(&item.account_code).ok_or_else(|| {
            format!(
                "equity rubric {} references unknown account {}",
                item.rubric_code, item.account_code
            )
        })?;
        if !item.account_code.starts_with('5') || account.annex_type != "N" {
            return Err(format!(
                "equity account {} must be in element 5 and use annex type N",
                item.account_code
            )
            .into());
        }
    }
    let totals = accumulate(
        &fs::read(journal)?,
        &items,
        &annex_names,
        selection,
        &period_start,
        &cutoff,
    )?;
    write_report(out, &items, &annex_names, &accounts, &totals, selection)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    month_end(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.format, "conasev" | "3.19") {
        return Err("format must be conasev or 3.19".into());
    }
    if !matches!(selection.use_extended_company, "S" | "N") {
        return Err("extended-company option must be S or N".into());
    }
    if selection.company.trim().is_empty() {
        return Err("company is required".into());
    }
    if selection.use_extended_company == "S" && selection.company_extended.trim().is_empty() {
        return Err("extended company name is required when selected".into());
    }
    Ok(())
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must use YYYY-MM".into());
    }
    let year = month[..4].parse::<u32>()?;
    let number = month[5..].parse::<u8>()?;
    if year == 0 || !(1..=12).contains(&number) {
        return Err("month must use a nonzero year and month 01 through 12".into());
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let day = match number {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Ok(format!("{month}-{day:02}"))
}

struct Account {
    name: String,
    annex_type: String,
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code_column = column(&headers, "code")?;
    let name_column = column(&headers, "name")?;
    let annex_type_column = column(&headers, "annex_type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        let code = row[code_column].trim();
        let name = row[name_column].trim();
        if code.is_empty() || name.is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if accounts
            .insert(
                code.to_owned(),
                Account {
                    name: name.to_owned(),
                    annex_type: row[annex_type_column].trim().to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("row {row_number}: duplicate account {code}").into());
        }
    }
    Ok(accounts)
}

fn accumulate(
    journal: &[u8],
    items: &[ctpatn01::Item],
    annex_names: &BTreeMap<String, String>,
    selection: Selection<'_>,
    start: &str,
    end: &str,
) -> Result<BTreeMap<(String, String, String), Amounts>, Box<dyn Error>> {
    let mut mappings_by_account = HashMap::<&str, Vec<&ctpatn01::Item>>::new();
    let mut totals = BTreeMap::<(String, String, String), Amounts>::new();
    for item in items {
        mappings_by_account
            .entry(&item.account_code)
            .or_default()
            .push(item);
        for annex_code in annex_names.keys() {
            totals
                .entry((
                    item.rubric_code.clone(),
                    annex_code.clone(),
                    item.account_code.clone(),
                ))
                .or_default();
        }
    }

    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date_column = column(&headers, "date")?;
    let account_column = column(&headers, "account")?;
    let annex_column = column(&headers, "annex")?;
    let currency_column = column(&headers, "currency")?;
    let side_column = column(&headers, "side")?;
    let amount_column = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        let row_date = &row[date_column];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid journal date").into());
        }
        if row_date < start || row_date > end {
            continue;
        }
        let row_currency = &row[currency_column];
        if !matches!(row_currency, "MN" | "US") {
            return Err(format!("row {row_number}: invalid currency {row_currency}").into());
        }
        if row_currency != selection.currency {
            continue;
        }
        let account_code = &row[account_column];
        let Some(items_for_account) = mappings_by_account.get(account_code) else {
            continue;
        };
        let annex_code = row[annex_column].trim();
        if annex_code.is_empty() || !annex_names.contains_key(annex_code) {
            return Err(format!(
                "row {row_number}: equity account {account_code} requires an active type N annex"
            )
            .into());
        }
        let value =
            cents(&row[amount_column]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let amounts = match &row[side_column] {
            "D" | "+" => Amounts {
                debit: value,
                ..Amounts::default()
            },
            "H" | "-" => Amounts {
                credit: value,
                ..Amounts::default()
            },
            value => return Err(format!("row {row_number}: invalid side {value}").into()),
        };
        for item in items_for_account {
            totals
                .entry((
                    item.rubric_code.clone(),
                    annex_code.to_owned(),
                    item.account_code.clone(),
                ))
                .or_default()
                .add(amounts)?;
        }
    }
    Ok(totals)
}

fn write_report(
    out: impl Write,
    items: &[ctpatn01::Item],
    annex_names: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
    totals: &BTreeMap<(String, String, String), Amounts>,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria(selection))?;
    for (annex_code, annex_name) in annex_names {
        for item in items {
            let account = accounts
                .get(&item.account_code)
                .expect("validated equity account");
            let amounts = totals
                .get(&(
                    item.rubric_code.clone(),
                    annex_code.clone(),
                    item.account_code.clone(),
                ))
                .copied()
                .unwrap_or_default();
            writer.write_record([
                "movement".to_owned(),
                selection.month.to_owned(),
                selection.currency.to_owned(),
                selection.format.to_owned(),
                selection.company.to_owned(),
                selection.company_extended.to_owned(),
                selection.use_extended_company.to_owned(),
                item.rubric_code.clone(),
                item.description.clone(),
                annex_code.clone(),
                annex_name.clone(),
                item.account_code.clone(),
                account.name.clone(),
                money(amounts.debit),
                money(amounts.credit),
                "gross_debit_credit".to_owned(),
                "calendar_year_to_date_assumption".to_owned(),
                "partial".to_owned(),
                "journal account movements".to_owned(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn criteria(selection: Selection<'_>) -> [&str; 19] {
    [
        "criteria",
        selection.month,
        selection.currency,
        selection.format,
        selection.company,
        selection.company_extended,
        selection.use_extended_company,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "criteria",
        "calendar_year_to_date_assumption",
        "partial",
        "journal account movements",
    ]
}
