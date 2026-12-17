use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "project_dimension",
    "currency",
    "date_start",
    "date_end",
    "project_type",
    "project_code",
    "project_name",
    "account",
    "account_name",
    "cost_center",
    "opening_debit",
    "opening_credit",
    "period_debit",
    "period_credit",
    "ending_debit",
    "ending_credit",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub project_dimension: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Default)]
struct Balance {
    opening: i128,
    debit: i128,
    credit: i128,
}

#[derive(Clone, Default)]
struct Entry {
    project_name: String,
    account_name: String,
    balance: Balance,
}

impl Balance {
    fn add(
        &mut self,
        date: &str,
        start: &str,
        side: &str,
        amount: i128,
    ) -> Result<(), Box<dyn Error>> {
        if date < start {
            self.opening = signed_add(self.opening, side, amount)?;
        } else {
            match side {
                "D" => {
                    self.debit = self
                        .debit
                        .checked_add(amount)
                        .ok_or("debit total overflow")?
                }
                "H" => {
                    self.credit = self
                        .credit
                        .checked_add(amount)
                        .ok_or("credit total overflow")?
                }
                _ => return Err("side must be D or H".into()),
            }
        }
        Ok(())
    }

    fn add_balance(&mut self, other: &Self) -> Result<(), Box<dyn Error>> {
        self.opening = self
            .opening
            .checked_add(other.opening)
            .ok_or("opening balance overflow")?;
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

    fn ending(&self) -> Result<i128, Box<dyn Error>> {
        self.opening
            .checked_add(self.debit)
            .and_then(|value| value.checked_sub(self.credit))
            .ok_or_else(|| "ending balance overflow".into())
    }
}

type Key = (String, String, String, String);

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    annexes_path: Option<&Path>,
    cost_centers_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let journal = fs::read(journal_path)?;
    let accounts = fs::read(accounts_path)?;
    let annex_data = annexes_path.map(fs::read).transpose()?;
    let centers = cost_centers_path.map(fs::read).transpose()?;
    comprobantes::validate_account_types_with_cost_centers(
        &accounts,
        &journal,
        centers.as_deref(),
    )?;

    let legacy_journal = comprobantes::translate_journal(&journal)?;
    let legacy_accounts = comprobantes::translate_accounts(&accounts)?;
    if !vouchers::check_bytes(&legacy_journal, &legacy_accounts, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let names = plan_de_cuentas::load_active_account_names(&accounts)?;
    let settings = plan_de_cuentas::load_account_settings(&accounts)?;
    let identities = annex_data
        .as_deref()
        .map(anexos::load_report_identities)
        .transpose()?;
    let balances = load_balances(&journal, &names, &settings, identities.as_ref(), selection)?;
    write_report(&balances, selection, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.project_dimension, "anexo" | "referencia") {
        return Err("project dimension must be anexo or referencia".into());
    }
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
        || selection.date_start > selection.date_end
    {
        return Err("date range must be ordered YYYY-MM-DD dates".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn load_balances(
    journal: &[u8],
    names: &HashMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    identities: Option<&BTreeMap<(String, String), anexos::ReportIdentity>>,
    selection: Selection<'_>,
) -> Result<BTreeMap<Key, Entry>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let cost_center = headers.iter().position(|header| header == "cost_center");
    let annex = headers.iter().position(|header| header == "annex");
    let reference_annex = headers
        .iter()
        .position(|header| header == "reference_annex");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let selected_annex = if selection.project_dimension == "anexo" {
        annex.ok_or("journal CSV needs annex for project dimension anexo")?
    } else {
        reference_annex
            .ok_or("journal CSV needs reference_annex for project dimension referencia")?
    };
    let mut balances = BTreeMap::<Key, Entry>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: journal row has the wrong number of columns").into(),
            );
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_currency = row[currency].trim();
        if row_currency != selection.currency {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if posting_date > selection.date_end {
            continue;
        }
        let account_code = row[account].trim();
        let account_name = names
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let account_settings = settings.get(account_code).ok_or_else(|| {
            format!("row {row_number}: missing settings for account {account_code}")
        })?;
        let (project_type, project_code) = if selection.project_dimension == "anexo" {
            (
                account_settings.annex_type.as_str(),
                row[selected_annex].trim(),
            )
        } else {
            (
                account_settings.reference_annex_type.as_str(),
                row[selected_annex].trim(),
            )
        };
        if !project_code.is_empty() && project_type.is_empty() {
            return Err(format!(
                "row {row_number}: account {account_code} has a project annex but no configured annex type"
            )
            .into());
        }
        let project_name = if project_code.is_empty() {
            "Sin proyecto".to_owned()
        } else if let Some(identities) = identities {
            identities
                .get(&(project_type.to_owned(), project_code.to_owned()))
                .ok_or_else(|| {
                    format!("row {row_number}: unknown project annex {project_type}/{project_code}")
                })?
                .name
                .clone()
        } else {
            String::new()
        };
        let cost_center_code = value_at(&row, cost_center).trim();
        let key = (
            project_type.to_owned(),
            project_code.trim().to_owned(),
            account_code.to_owned(),
            cost_center_code.to_owned(),
        );
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let side_code = row[side].trim();
        if !matches!(side_code, "D" | "H") {
            return Err(format!("row {row_number}: side must be D or H").into());
        }
        let entry = balances.entry(key).or_default();
        if entry.project_name.is_empty() {
            entry.project_name = project_name;
        }
        if entry.account_name.is_empty() {
            entry.account_name = account_name.clone();
        }
        entry
            .balance
            .add(posting_date, selection.date_start, side_code, value)?;
    }
    Ok(balances)
}

fn write_report(
    balances: &BTreeMap<Key, Entry>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.project_dimension,
        selection.currency,
        selection.date_start,
        selection.date_end,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    let mut project_totals = BTreeMap::<(String, String), Entry>::new();
    let mut grand_total = Balance::default();
    for (key, entry) in balances {
        let (project_type, project_code, account, center) = key;
        let project_total = project_totals
            .entry((project_type.clone(), project_code.clone()))
            .or_default();
        if project_total.project_name.is_empty() {
            project_total.project_name = entry.project_name.clone();
        }
        project_total.balance.add_balance(&entry.balance)?;
        grand_total.add_balance(&entry.balance)?;
        writer.write_record(balance_row(
            "account_balance",
            project_type,
            project_code,
            &entry.project_name,
            account,
            &entry.account_name,
            center,
            &entry.balance,
            selection,
        )?)?;
    }
    for ((project_type, project_code), entry) in project_totals {
        writer.write_record(balance_row(
            "project_total",
            &project_type,
            &project_code,
            &entry.project_name,
            "",
            "",
            "",
            &entry.balance,
            selection,
        )?)?;
    }
    writer.write_record(balance_row(
        "grand_total",
        "",
        "",
        "",
        "",
        "",
        "",
        &grand_total,
        selection,
    )?)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn balance_row(
    record_type: &str,
    project_type: &str,
    project_code: &str,
    project_name: &str,
    account: &str,
    account_name: &str,
    cost_center: &str,
    balance: &Balance,
    selection: Selection<'_>,
) -> Result<[String; 18], Box<dyn Error>> {
    let ending = balance.ending()?;
    let (opening_debit, opening_credit) = split_balance(balance.opening)?;
    let (ending_debit, ending_credit) = split_balance(ending)?;
    Ok([
        record_type.to_owned(),
        "partial".to_owned(),
        selection.project_dimension.to_owned(),
        selection.currency.to_owned(),
        selection.date_start.to_owned(),
        selection.date_end.to_owned(),
        project_type.to_owned(),
        project_code.to_owned(),
        project_name.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
        cost_center.to_owned(),
        money(opening_debit),
        money(opening_credit),
        money(balance.debit),
        money(balance.credit),
        money(ending_debit),
        money(ending_credit),
    ])
}

fn split_balance(balance: i128) -> Result<(i128, i128), Box<dyn Error>> {
    if balance >= 0 {
        Ok((balance, 0))
    } else {
        Ok((0, balance.checked_neg().ok_or("balance overflow")?))
    }
}

fn signed_add(balance: i128, side: &str, amount: i128) -> Result<i128, Box<dyn Error>> {
    match side {
        "D" => balance
            .checked_add(amount)
            .ok_or_else(|| "opening balance overflow".into()),
        "H" => balance
            .checked_sub(amount)
            .ok_or_else(|| "opening balance overflow".into()),
        _ => Err("side must be D or H".into()),
    }
}

fn value_at(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.map(|index| row[index].trim()).unwrap_or("")
}
