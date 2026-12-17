use super::{
    Account, Assignment, read, read_assignments, read_company_accounts,
    validate_assignment_references,
};
use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, consolidacion, periodos},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const PENDING_HEADERS: [&str; 2] = ["company_account", "company_name"];
const PREVIEW_HEADERS: [&str; 14] = [
    "sunat_account",
    "sunat_name",
    "indicator",
    "currency",
    "opening_debit",
    "opening_credit",
    "movement_debit",
    "movement_credit",
    "transfer_debit",
    "transfer_credit",
    "rei_debit",
    "rei_credit",
    "additions",
    "deductions",
];

#[derive(Clone, Copy, Default)]
struct Totals {
    opening_debit: i128,
    opening_credit: i128,
    movement_debit: i128,
    movement_credit: i128,
}

struct SourceData {
    company_names: HashMap<String, String>,
    sunat_accounts: Vec<Account>,
    assignments: Vec<Assignment>,
    totals: BTreeMap<(String, String), Totals>,
    used_accounts: BTreeSet<String>,
}

pub fn generar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    company_accounts: &Path,
    rates: &Path,
    sunat_accounts: &Path,
    assignments: &Path,
    year: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = load_source(
        periods,
        states,
        journal,
        company_accounts,
        rates,
        sunat_accounts,
        assignments,
        year,
        cost_centers,
        annexes,
        document_types,
    )?;
    let by_company = assignment_map(&data.assignments);
    let missing = data
        .used_accounts
        .iter()
        .filter(|account| !by_company.contains_key(*account))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(format!(
            "company accounts have no SUNAT assignment; list them with plan-cuentas-sunat pendientes: {}",
            missing.join(", ")
        )
        .into());
    }

    let mut totals = BTreeMap::<(String, String), Totals>::new();
    let sunat_indicators: HashMap<_, _> = data
        .sunat_accounts
        .iter()
        .map(|account| (account.code.as_str(), account.indicator.as_str()))
        .collect();
    for ((company_code, currency), source) in &data.totals {
        let Some(sunat_code) = by_company.get(company_code) else {
            continue;
        };
        let indicator = sunat_indicators[sunat_code.as_str()];
        if indicator == "1" {
            continue;
        }
        let target = totals
            .entry((sunat_code.clone(), currency.clone()))
            .or_default();
        if indicator == "2" {
            add(&mut target.opening_debit, source.opening_debit)?;
            add(&mut target.opening_credit, source.opening_credit)?;
        }
        add(&mut target.movement_debit, source.movement_debit)?;
        add(&mut target.movement_credit, source.movement_credit)?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(PREVIEW_HEADERS)?;
    for account in &data.sunat_accounts {
        for currency in ["MN", "US"] {
            let source = totals
                .get(&(account.code.clone(), currency.to_owned()))
                .copied()
                .unwrap_or_default();
            let (opening_debit, opening_credit, movement_debit, movement_credit) =
                match account.indicator.as_str() {
                    "1" => (String::new(), String::new(), String::new(), String::new()),
                    "2" => (
                        money(source.opening_debit),
                        money(source.opening_credit),
                        money(source.movement_debit),
                        money(source.movement_credit),
                    ),
                    "3" => (
                        String::new(),
                        String::new(),
                        money(source.movement_debit),
                        money(source.movement_credit),
                    ),
                    _ => return Err(format!("invalid SUNAT indicator for {}", account.code).into()),
                };
            writer.write_record([
                account.code.as_str(),
                account.name.as_str(),
                account.indicator.as_str(),
                currency,
                opening_debit.as_str(),
                opening_credit.as_str(),
                movement_debit.as_str(),
                movement_credit.as_str(),
                "",
                "",
                "",
                "",
                "",
                "",
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn pendientes(
    periods: &Path,
    states: &Path,
    journal: &Path,
    company_accounts: &Path,
    rates: &Path,
    sunat_accounts: &Path,
    assignments: &Path,
    year: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = load_source(
        periods,
        states,
        journal,
        company_accounts,
        rates,
        sunat_accounts,
        assignments,
        year,
        cost_centers,
        annexes,
        document_types,
    )?;
    let by_company = assignment_map(&data.assignments);
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(PENDING_HEADERS)?;
    for company_code in &data.used_accounts {
        if by_company.contains_key(company_code) {
            continue;
        }
        let name = data
            .company_names
            .get(company_code)
            .ok_or_else(|| format!("unknown company account {company_code}"))?;
        writer.write_record([company_code.as_str(), name.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}

fn load_source(
    periods: &Path,
    states: &Path,
    journal: &Path,
    company_accounts: &Path,
    rates: &Path,
    sunat_accounts_path: &Path,
    assignments_path: &Path,
    year: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<SourceData, Box<dyn Error>> {
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{year}-12-01"))
    {
        return Err("year must be YYYY".into());
    }
    let december = format!("{year}-12");
    let december_month = periodos::MesContable::parse(&december)?;
    periodos::validar_consolidado_mes(periods, december_month)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        company_accounts,
        rates,
        &december,
        cost_centers,
        annexes,
        document_types,
    )?;

    let company_names = read_company_accounts(company_accounts)?;
    let sunat_accounts = read(sunat_accounts_path)?;
    let sunat_names = sunat_accounts
        .iter()
        .map(|account| (account.code.clone(), account.name.clone()))
        .collect::<HashMap<_, _>>();
    let assignments = read_assignments(assignments_path)?;
    validate_assignment_references(&assignments, &company_names, &sunat_names)?;
    let journal_data = fs::read(journal)?;
    let (totals, used_accounts) = accumulate(&journal_data, year)?;

    Ok(SourceData {
        company_names,
        sunat_accounts,
        assignments,
        totals,
        used_accounts,
    })
}

fn accumulate(
    journal_data: &[u8],
    year: &str,
) -> Result<(BTreeMap<(String, String), Totals>, BTreeSet<String>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let subjournal = column(&headers, "subjournal")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String), Totals>::new();
    let mut used_accounts = BTreeSet::new();
    for row in reader.records() {
        let row = row?;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        if !row[date].starts_with(year) {
            continue;
        }
        let account_code = row[account].to_owned();
        let currency_code = row[currency].to_owned();
        if !matches!(currency_code.as_str(), "MN" | "US") {
            return Err(format!("unsupported journal currency {currency_code}").into());
        }
        used_accounts.insert(account_code.clone());
        let total = totals.entry((account_code, currency_code)).or_default();
        let is_opening = &row[subjournal] == "00";
        let value = cents(&row[amount])?;
        let destination = match (&row[side], is_opening) {
            ("D" | "+", true) => &mut total.opening_debit,
            ("H" | "-", true) => &mut total.opening_credit,
            ("D" | "+", false) => &mut total.movement_debit,
            ("H" | "-", false) => &mut total.movement_credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *destination = destination
            .checked_add(value)
            .ok_or("SUNAT balance total overflow")?;
    }
    Ok((totals, used_accounts))
}

fn assignment_map(assignments: &[Assignment]) -> HashMap<String, String> {
    assignments
        .iter()
        .map(|assignment| {
            (
                assignment.company_account.clone(),
                assignment.sunat_account.clone(),
            )
        })
        .collect()
}

fn add(target: &mut i128, value: i128) -> Result<(), Box<dyn Error>> {
    *target = target
        .checked_add(value)
        .ok_or("SUNAT balance total overflow")?;
    Ok(())
}
