use crate::{
    contabilidad::{anexos, plan_de_cuentas},
    vouchers::{cents, column, deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "level",
    "account_start",
    "account_end",
    "page_by_account",
    "print_datetime",
    "printed_at",
    "account",
    "account_name",
    "annex",
    "annex_name",
    "usd_prior",
    "usd_current",
    "mn_prior",
    "mn_current",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub level: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub page_by_account: &'a str,
    pub print_datetime: &'a str,
}

#[derive(Clone)]
struct Balance {
    source_row: usize,
    account: String,
    account_name: String,
    annex: String,
    annex_name: String,
    usd_prior: i128,
    usd_current: i128,
    mn_prior: i128,
    mn_current: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    usd_prior: i128,
    usd_current: i128,
    mn_prior: i128,
    mn_current: i128,
}

impl Totals {
    fn add_balance(&mut self, balance: &Balance) -> Result<(), Box<dyn Error>> {
        self.usd_prior = self
            .usd_prior
            .checked_add(balance.usd_prior)
            .ok_or("USD prior balance overflow")?;
        self.usd_current = self
            .usd_current
            .checked_add(balance.usd_current)
            .ok_or("USD current balance overflow")?;
        self.mn_prior = self
            .mn_prior
            .checked_add(balance.mn_prior)
            .ok_or("MN prior balance overflow")?;
        self.mn_current = self
            .mn_current
            .checked_add(balance.mn_current)
            .ok_or("MN current balance overflow")?;
        Ok(())
    }

    fn is_zero(self) -> bool {
        self.usd_prior == 0 && self.usd_current == 0 && self.mn_prior == 0 && self.mn_current == 0
    }
}

pub fn emitir(
    balances: &Path,
    accounts: &Path,
    annexes: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let account_data = fs::read(accounts)?;
    let account_names = load_account_names(&account_data)?;
    if !account_names.contains_key(selection.account_start) {
        return Err(format!("unknown account {}", selection.account_start).into());
    }
    if !account_names.contains_key(selection.account_end) {
        return Err(format!("unknown account {}", selection.account_end).into());
    }
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes)?)?;
    let mut balances = load_balances(
        balances,
        &account_names,
        &settings,
        &annex_identities,
        selection,
    )?;
    balances.sort_by(|left, right| {
        (&left.account, &left.annex, left.source_row).cmp(&(
            &right.account,
            &right.annex,
            right.source_row,
        ))
    });

    let printed_at = if selection.print_datetime == "S" {
        let format = format_description::parse_borrowed::<3>(
            "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
        )?;
        OffsetDateTime::now_utc().format(&format)?
    } else {
        String::new()
    };
    write_report(&balances, selection, &printed_at, &mut out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.level, "2" | "3") {
        return Err("balance level must be 2 or 3".into());
    }
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start.len() > 8
        || selection.account_end.len() > 8
        || selection.account_start > selection.account_end
    {
        return Err(
            "account range must be ordered and use codes of at most eight characters".into(),
        );
    }
    if !matches!(selection.page_by_account, "S" | "N") {
        return Err("page-by-account must be S or N".into());
    }
    if !matches!(selection.print_datetime, "S" | "N") {
        return Err("print-datetime must be S or N".into());
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

fn load_balances(
    path: &Path,
    account_names: &BTreeMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    selection: Selection<'_>,
) -> Result<Vec<Balance>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "AACUENTA")?;
    let annex = column(&headers, "AACODANE")?;
    let annex_type = column(&headers, "AAVANEXO")?;
    let usd_prior = column(&headers, "AAUSSALAN")?;
    let usd_current = column(&headers, "AAUSSALDO")?;
    let mn_prior = column(&headers, "AAMNSALAN")?;
    let mn_current = column(&headers, "AAMNSALDO")?;
    let is_deleted = column(&headers, "_deleted")?;
    let mut balances = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let source_row = index + 2;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let Some(account_name) = account_names.get(account_code) else {
            continue;
        };
        let Some(account_settings) = settings.get(account_code) else {
            continue;
        };
        if account_settings.balance_level != selection.level {
            continue;
        }
        let annex_code = row[annex].trim();
        let annex_type = row[annex_type].trim();
        let annex_name = annex_identities
            .get(&(annex_type.to_owned(), annex_code.to_owned()))
            .map(|identity| identity.name.as_str())
            .unwrap_or_default();
        let balance = Balance {
            source_row,
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            annex: annex_code.to_owned(),
            annex_name: annex_name.to_owned(),
            usd_prior: amount(&row[usd_prior], source_row, "USD prior")?,
            usd_current: amount(&row[usd_current], source_row, "USD current")?,
            mn_prior: amount(&row[mn_prior], source_row, "MN prior")?,
            mn_current: amount(&row[mn_current], source_row, "MN current")?,
        };
        let totals = Totals {
            usd_prior: balance.usd_prior,
            usd_current: balance.usd_current,
            mn_prior: balance.mn_prior,
            mn_current: balance.mn_current,
        };
        if !totals.is_zero() {
            balances.push(balance);
        }
    }
    Ok(balances)
}

fn amount(value: &str, row: usize, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value.trim())
        .map_err(|error| format!("row {row}: invalid {field} balance: {error}").into())
}

fn write_report(
    balances: &[Balance],
    selection: Selection<'_>,
    printed_at: &str,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, printed_at))?;
    let mut accounts = BTreeMap::<&str, Vec<&Balance>>::new();
    for balance in balances {
        accounts.entry(&balance.account).or_default().push(balance);
    }

    let mut grand = Totals::default();
    for (account, rows) in accounts {
        let mut subtotal = Totals::default();
        for balance in &rows {
            subtotal.add_balance(balance)?;
            writer.write_record(detail_row(balance, selection))?;
        }
        writer.write_record(summary_row(
            "account_total",
            account,
            rows[0].account_name.as_str(),
            subtotal,
        ))?;
        add_totals(&mut grand, subtotal)?;
    }
    writer.write_record(summary_row("grand_total", "", "TOTAL GENERAL", grand))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>, printed_at: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.level.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.page_by_account.to_owned();
    row[6] = selection.print_datetime.to_owned();
    row[7] = printed_at.to_owned();
    row
}

fn detail_row(balance: &Balance, selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.level.to_owned();
    row[5] = selection.page_by_account.to_owned();
    row[6] = selection.print_datetime.to_owned();
    row[8] = balance.account.clone();
    row[9] = balance.account_name.clone();
    row[10] = balance.annex.clone();
    row[11] = balance.annex_name.clone();
    row[12] = money(balance.usd_prior);
    row[13] = money(balance.usd_current);
    row[14] = money(balance.mn_prior);
    row[15] = money(balance.mn_current);
    row
}

fn summary_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    totals: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[8] = account.to_owned();
    row[9] = account_name.to_owned();
    row[12] = money(totals.usd_prior);
    row[13] = money(totals.usd_current);
    row[14] = money(totals.mn_prior);
    row[15] = money(totals.mn_current);
    row
}

fn add_totals(target: &mut Totals, source: Totals) -> Result<(), Box<dyn Error>> {
    target.usd_prior = target
        .usd_prior
        .checked_add(source.usd_prior)
        .ok_or("grand USD prior balance overflow")?;
    target.usd_current = target
        .usd_current
        .checked_add(source.usd_current)
        .ok_or("grand USD current balance overflow")?;
    target.mn_prior = target
        .mn_prior
        .checked_add(source.mn_prior)
        .ok_or("grand MN prior balance overflow")?;
    target.mn_current = target
        .mn_current
        .checked_add(source.mn_current)
        .ok_or("grand MN current balance overflow")?;
    Ok(())
}
