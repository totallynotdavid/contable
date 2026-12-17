use crate::{
    contabilidad::ctdocu_saldos::{self, Balance},
    contabilidad::importes::money,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};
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
}

pub fn emitir(
    balances: &Path,
    accounts: &Path,
    annexes: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let balances = ctdocu_saldos::load(
        balances,
        accounts,
        annexes,
        selection.level,
        selection.account_start,
        selection.account_end,
    )?;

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
