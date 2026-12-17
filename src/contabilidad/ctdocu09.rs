use crate::{
    contabilidad::ctdocu_saldos::{self, Balance},
    contabilidad::importes::money,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "currency",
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
    "prior",
    "movement",
    "current",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub level: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub page_by_account: &'a str,
    pub print_datetime: &'a str,
}

struct ReportBalance {
    balance: Balance,
    prior: i128,
    movement: i128,
    current: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    prior: i128,
    movement: i128,
    current: i128,
}

impl Totals {
    fn add(&mut self, balance: &ReportBalance) -> Result<(), Box<dyn Error>> {
        self.prior = self
            .prior
            .checked_add(balance.prior)
            .ok_or("prior balance overflow")?;
        self.movement = self
            .movement
            .checked_add(balance.movement)
            .ok_or("monthly movement overflow")?;
        self.current = self
            .current
            .checked_add(balance.current)
            .ok_or("current balance overflow")?;
        Ok(())
    }
}

pub fn emitir(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let source_balances = ctdocu_saldos::load(
        balances_path,
        accounts_path,
        annexes_path,
        selection.level,
        selection.account_start,
        selection.account_end,
    )?;
    let mut balances = Vec::new();
    for balance in source_balances {
        let (prior, current) = match selection.currency {
            "MN" => (balance.mn_prior, balance.mn_current),
            "US" => (balance.usd_prior, balance.usd_current),
            _ => unreachable!("currency is validated"),
        };
        if prior == 0 && current == 0 {
            continue;
        }
        let movement = current
            .checked_sub(prior)
            .ok_or("monthly movement overflow")?;
        balances.push(ReportBalance {
            balance,
            prior,
            movement,
            current,
        });
    }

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
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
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
    balances: &[ReportBalance],
    selection: Selection<'_>,
    printed_at: &str,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, printed_at))?;
    let mut accounts = BTreeMap::<&str, Vec<&ReportBalance>>::new();
    for balance in balances {
        accounts
            .entry(&balance.balance.account)
            .or_default()
            .push(balance);
    }

    let mut grand = Totals::default();
    for (account, rows) in accounts {
        let mut subtotal = Totals::default();
        for balance in &rows {
            subtotal.add(balance)?;
            writer.write_record(detail_row(balance, selection))?;
        }
        writer.write_record(summary_row(
            "account_total",
            account,
            rows[0].balance.account_name.as_str(),
            selection,
            subtotal,
        ))?;
        add_totals(&mut grand, subtotal)?;
    }
    writer.write_record(summary_row(
        "grand_total",
        "",
        "TOTAL GENERAL",
        selection,
        grand,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>, printed_at: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.level.to_owned();
    row[4] = selection.account_start.to_owned();
    row[5] = selection.account_end.to_owned();
    row[6] = selection.page_by_account.to_owned();
    row[7] = selection.print_datetime.to_owned();
    row[8] = printed_at.to_owned();
    row
}

fn detail_row(balance: &ReportBalance, selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.level.to_owned();
    row[6] = selection.page_by_account.to_owned();
    row[7] = selection.print_datetime.to_owned();
    row[9] = balance.balance.account.clone();
    row[10] = balance.balance.account_name.clone();
    row[11] = balance.balance.annex.clone();
    row[12] = balance.balance.annex_name.clone();
    row[13] = money(balance.prior);
    row[14] = money(balance.movement);
    row[15] = money(balance.current);
    row
}

fn summary_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    selection: Selection<'_>,
    totals: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.currency.to_owned();
    row[9] = account.to_owned();
    row[10] = account_name.to_owned();
    row[13] = money(totals.prior);
    row[14] = money(totals.movement);
    row[15] = money(totals.current);
    row
}

fn add_totals(target: &mut Totals, source: Totals) -> Result<(), Box<dyn Error>> {
    target.prior = target
        .prior
        .checked_add(source.prior)
        .ok_or("grand prior balance overflow")?;
    target.movement = target
        .movement
        .checked_add(source.movement)
        .ok_or("grand monthly movement overflow")?;
    target.current = target
        .current
        .checked_add(source.current)
        .ok_or("grand current balance overflow")?;
    Ok(())
}
