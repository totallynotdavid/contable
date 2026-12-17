use crate::{
    contabilidad::importes::money,
    contabilidad::{
        anexos,
        ctdocu_saldos::{self, Balance},
    },
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 12] = [
    "record_type",
    "parity",
    "annex_type",
    "currency",
    "annex_start",
    "annex_end",
    "account_start",
    "account_end",
    "annex",
    "annex_name",
    "total_mn",
    "total_us",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    mn: i128,
    us: i128,
}

impl Amounts {
    fn add(&mut self, balance: &Balance, selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
        if includes_currency(selection.currency, "MN") {
            self.mn = self
                .mn
                .checked_add(balance.mn_current)
                .ok_or("MN account balance overflow")?;
        }
        if includes_currency(selection.currency, "US") {
            self.us = self
                .us
                .checked_add(balance.usd_current)
                .ok_or("USD account balance overflow")?;
        }
        Ok(())
    }

    fn add_amounts(&mut self, amounts: Self) -> Result<(), Box<dyn Error>> {
        self.mn = self
            .mn
            .checked_add(amounts.mn)
            .ok_or("MN total balance overflow")?;
        self.us = self
            .us
            .checked_add(amounts.us)
            .ok_or("USD total balance overflow")?;
        Ok(())
    }
}

#[derive(Default)]
struct Annex {
    name: String,
    accounts: BTreeMap<String, Amounts>,
    totals: Amounts,
}

pub fn emitir(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    validate_annexes(selection, &identities)?;
    let balances = ctdocu_saldos::load_for_annex_type(
        balances_path,
        accounts_path,
        annexes_path,
        selection.annex_type,
        selection.account_start,
        selection.account_end,
    )?;
    let mut annexes = BTreeMap::<String, Annex>::new();
    let mut account_names = BTreeMap::<String, String>::new();

    for balance in balances {
        if balance.annex_type != selection.annex_type
            || balance.annex.as_str() < selection.annex_start
            || balance.annex.as_str() > selection.annex_end
        {
            continue;
        }
        if !has_selected_currency(&balance, selection.currency) {
            continue;
        }
        account_names
            .entry(balance.account.clone())
            .or_insert_with(|| balance.account_name.clone());
        let annex = annexes.entry(balance.annex.clone()).or_default();
        if annex.name.is_empty() {
            annex.name = balance.annex_name.clone();
        }
        let account = annex.accounts.entry(balance.account.clone()).or_default();
        account.add(&balance, selection)?;
        annex.totals.add(&balance, selection)?;
    }
    write_report(&annexes, &account_names, selection, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.annex_type.len() != 1
        || !selection
            .annex_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("annex type must be one alphanumeric character".into());
    }
    for (label, value, max) in [
        ("start annex", selection.annex_start, 18),
        ("end annex", selection.annex_end, 18),
        ("start account", selection.account_start, 8),
        ("end account", selection.account_end, 8),
    ] {
        if value.trim().is_empty() || value.len() > max {
            return Err(format!("{label} must contain 1 to {max} characters").into());
        }
    }
    if selection.annex_start > selection.annex_end {
        return Err("annex range start must not be after end".into());
    }
    if selection.account_start > selection.account_end {
        return Err("account range start must not be after end".into());
    }
    if !matches!(selection.currency, "MN" | "US" | "BIM") {
        return Err("currency must be MN, US, or BIM".into());
    }
    Ok(())
}

fn validate_annexes(
    selection: Selection<'_>,
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    if !identities
        .keys()
        .any(|(annex_type, _)| annex_type == selection.annex_type)
    {
        return Err(format!("unknown annex type {}", selection.annex_type).into());
    }
    for (label, code) in [
        ("start", selection.annex_start),
        ("end", selection.annex_end),
    ] {
        if !identities.contains_key(&(selection.annex_type.to_owned(), code.to_owned())) {
            return Err(format!("unknown {label} annex {code}").into());
        }
    }
    Ok(())
}

fn includes_currency(selection: &str, currency: &str) -> bool {
    selection == "BIM" || selection == currency
}

fn has_selected_currency(balance: &Balance, selection: &str) -> bool {
    (includes_currency(selection, "MN") && (balance.mn_prior != 0 || balance.mn_current != 0))
        || (includes_currency(selection, "US")
            && (balance.usd_prior != 0 || balance.usd_current != 0))
}

fn write_report(
    annexes: &BTreeMap<String, Annex>,
    account_names: &BTreeMap<String, String>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let currencies = selected_currencies(selection.currency);
    let mut headers: Vec<String> = HEADERS.iter().map(|header| (*header).to_owned()).collect();
    for (account, name) in account_names {
        for currency in currencies {
            headers.push(format!("{account} · {name} ({currency})"));
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    writer.write_record(criteria_row(selection, headers.len()))?;
    let mut grand = Annex::default();
    for (code, annex) in annexes {
        grand.totals.add_amounts(annex.totals)?;
        for (account, amounts) in &annex.accounts {
            grand
                .accounts
                .entry(account.clone())
                .or_default()
                .add_amounts(*amounts)?;
        }
        writer.write_record(annex_row(code, annex, account_names, currencies, selection))?;
    }
    writer.write_record(grand_total_row(
        &grand,
        account_names,
        currencies,
        selection,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn selected_currencies(selection: &str) -> &'static [&'static str] {
    match selection {
        "MN" => &["MN"],
        "US" => &["US"],
        "BIM" => &["MN", "US"],
        _ => unreachable!("currency is validated"),
    }
}

fn criteria_row(selection: Selection<'_>, width: usize) -> Vec<String> {
    let mut row = vec![String::new(); width];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.annex_start.to_owned();
    row[5] = selection.annex_end.to_owned();
    row[6] = selection.account_start.to_owned();
    row[7] = selection.account_end.to_owned();
    row
}

fn annex_row(
    code: &str,
    annex: &Annex,
    account_names: &BTreeMap<String, String>,
    currencies: &[&str],
    selection: Selection<'_>,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len() + account_names.len() * currencies.len()];
    row[0] = "annex".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.currency.to_owned();
    row[8] = code.to_owned();
    row[9] = annex.name.clone();
    row[10] = money(annex.totals.mn);
    row[11] = money(annex.totals.us);
    write_account_amounts(&mut row, &annex.accounts, account_names, currencies);
    row
}

fn grand_total_row(
    grand: &Annex,
    account_names: &BTreeMap<String, String>,
    currencies: &[&str],
    selection: Selection<'_>,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len() + account_names.len() * currencies.len()];
    row[0] = "grand_total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.annex_type.to_owned();
    row[3] = selection.currency.to_owned();
    row[9] = "TOTAL GENERAL".to_owned();
    row[10] = money(grand.totals.mn);
    row[11] = money(grand.totals.us);
    write_account_amounts(&mut row, &grand.accounts, account_names, currencies);
    row
}

fn write_account_amounts(
    row: &mut [String],
    balances: &BTreeMap<String, Amounts>,
    account_names: &BTreeMap<String, String>,
    currencies: &[&str],
) {
    let mut column = HEADERS.len();
    for account in account_names.keys() {
        let amounts = balances.get(account).copied().unwrap_or_default();
        for currency in currencies {
            row[column] = money(if *currency == "MN" {
                amounts.mn
            } else {
                amounts.us
            });
            column += 1;
        }
    }
}
