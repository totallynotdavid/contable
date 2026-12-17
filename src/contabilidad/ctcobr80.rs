use crate::{
    contabilidad::ctdocu_saldos::{self, Balance},
    contabilidad::importes::money,
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "month",
    "account_start",
    "account_end",
    "currency",
    "subtotal_option",
    "spacing",
    "source_row",
    "account",
    "name",
    "account_type",
    "annex_type",
    "annex",
    "annex_name",
    "balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
    pub subtotal: &'a str,
    pub spacing: &'a str,
}

#[derive(Clone)]
struct Detail {
    source_row: usize,
    account: String,
    name: String,
    account_type: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    balance: i128,
}

pub fn emitir(
    balances_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let account_start = (selection.account_start != "-").then_some(selection.account_start);
    let account_end = (selection.account_end != "-").then_some(selection.account_end);
    let balances = ctdocu_saldos::load_for_ctcobr80(
        balances_path,
        accounts_path,
        annexes_path,
        account_start,
        account_end,
        selection.month,
    )?;
    let account_names = balances
        .iter()
        .map(|balance| (balance.account.clone(), balance.account_name.clone()))
        .collect::<HashMap<_, _>>();
    let details = balances
        .into_iter()
        .filter(|balance| balance.account_kind != "X")
        .map(|balance| detail(balance, selection.currency))
        .collect::<Vec<_>>();
    write_report(&mut out, selection, &details, &account_names)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7
        || selection.month.as_bytes().get(4) != Some(&b'-')
        || !selection
            .month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !matches!(selection.month[5..].parse::<u8>(), Ok(1..=12))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.subtotal, "none" | "2" | "3" | "2+3" | "4") {
        return Err("subtotal option must be none, 2, 3, 2+3, or 4".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2 lines".into());
    }
    for (label, value) in [
        ("account start", selection.account_start),
        ("account end", selection.account_end),
    ] {
        if value != "-"
            && (value.is_empty()
                || value.len() > 8
                || !value.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(format!("{label} must be - or one to eight digits").into());
        }
    }
    if selection.account_start != "-"
        && selection.account_end != "-"
        && selection.account_start > selection.account_end
    {
        return Err("account range start must not be after end".into());
    }
    Ok(())
}

fn detail(balance: Balance, currency: &str) -> Detail {
    Detail {
        source_row: balance.source_row,
        account: balance.account,
        name: balance.account_name,
        account_type: balance.account_kind,
        annex_type: balance.annex_type,
        annex: balance.annex,
        annex_name: balance.annex_name,
        balance: if currency == "MN" {
            balance.mn_current
        } else {
            balance.usd_current
        },
    }
}

fn write_report(
    out: &mut impl Write,
    selection: Selection<'_>,
    details: &[Detail],
    account_names: &HashMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection))?;

    for detail in details {
        writer.write_record(detail_row(detail))?;
    }
    for level in subtotal_levels(selection.subtotal) {
        let mut subtotals = BTreeMap::<String, i128>::new();
        for detail in details {
            let prefix = detail.account.chars().take(*level).collect::<String>();
            let subtotal = subtotals.entry(prefix).or_default();
            *subtotal = subtotal
                .checked_add(detail.balance)
                .ok_or("CTCOBR80 subtotal overflow")?;
        }
        for (account, balance) in subtotals {
            writer.write_record(subtotal_row(
                &account,
                account_names
                    .get(&account)
                    .map(String::as_str)
                    .unwrap_or(""),
                balance,
            ))?;
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn subtotal_levels(selection: &str) -> &'static [usize] {
    match selection {
        "2" => &[2],
        "3" => &[3],
        "2+3" => &[2, 3],
        "4" => &[4],
        "none" => &[],
        _ => unreachable!("subtotal option is validated"),
    }
}

fn criteria_row(selection: Selection<'_>) -> [String; 16] {
    let mut row = blank_row();
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.currency.to_owned();
    row[6] = selection.subtotal.to_owned();
    row[7] = selection.spacing.to_owned();
    row
}

fn detail_row(detail: &Detail) -> [String; 16] {
    let mut row = blank_row();
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[8] = detail.source_row.to_string();
    row[9] = detail.account.clone();
    row[10] = detail.name.clone();
    row[11] = detail.account_type.clone();
    row[12] = detail.annex_type.clone();
    row[13] = detail.annex.clone();
    row[14] = detail.annex_name.clone();
    row[15] = money(detail.balance);
    row
}

fn subtotal_row(account: &str, name: &str, balance: i128) -> [String; 16] {
    let mut row = blank_row();
    row[0] = "subtotal".to_owned();
    row[1] = "partial".to_owned();
    row[9] = account.to_owned();
    row[10] = if name.is_empty() {
        format!("Subtotal {account}")
    } else {
        name.to_owned()
    };
    row[15] = money(balance);
    row
}

fn blank_row() -> [String; 16] {
    std::array::from_fn(|_| String::new())
}
