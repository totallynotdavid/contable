use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

use super::balance_general_analitico;
use crate::vouchers::column;

pub const USAGE: &str = "contable ctbala27 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS CURRENT_MONTH PREVIOUS_MONTH MN|US 10|20 none [COST_CENTERS|-] [--third-period YYYY-MM] [--references ANNEXES DOCUMENT_TYPES]";

pub struct Selection<'a> {
    pub current_month: &'a str,
    pub previous_month: &'a str,
    pub third_month: Option<&'a str>,
    pub currency: &'a str,
    pub format_table: &'a str,
    pub percentage_mode: &'a str,
}

struct Balance {
    format_name: String,
    account_name: String,
    kind: String,
    debit: String,
    credit: String,
}

#[derive(Default)]
struct ComparativeBalance {
    format_code: String,
    format_name: String,
    account_name: String,
    kind: String,
    current: Option<(String, String)>,
    previous: Option<(String, String)>,
    third: Option<(String, String)>,
}

#[derive(Clone, Copy)]
enum PeriodSlot {
    Current,
    Previous,
    Third,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    selection: Selection<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::periodos::MesContable::parse(selection.current_month)?;
    super::periodos::MesContable::parse(selection.previous_month)?;
    if let Some(third_month) = selection.third_month {
        super::periodos::MesContable::parse(third_month)?;
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.format_table, "10" | "20") {
        return Err("balance format table must be 10 or 20".into());
    }
    if selection.percentage_mode != "none" {
        return Err("only the no-percentage comparison is implemented".into());
    }

    let current = balances_for_period(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        selection.current_month,
        &selection,
        cost_centers,
        annexes,
        document_types,
    )?;
    let previous = balances_for_period(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        selection.previous_month,
        &selection,
        cost_centers,
        annexes,
        document_types,
    )?;

    let mut rows = BTreeMap::<(String, String), ComparativeBalance>::new();
    merge_period(&mut rows, current, PeriodSlot::Current)?;
    merge_period(&mut rows, previous, PeriodSlot::Previous)?;
    if let Some(third_month) = selection.third_month {
        let third = balances_for_period(
            periods,
            states,
            journal,
            accounts,
            rates,
            formats,
            third_month,
            &selection,
            cost_centers,
            annexes,
            document_types,
        )?;
        merge_period(&mut rows, third, PeriodSlot::Third)?;
    }

    let mut writer = csv::Writer::from_writer(out);
    let mut headers = vec![
        "parity",
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
        "current_debit_balance",
        "current_credit_balance",
        "previous_debit_balance",
        "previous_credit_balance",
    ];
    if selection.third_month.is_some() {
        headers.extend(["third_debit_balance", "third_credit_balance"]);
    }
    writer.write_record(headers)?;
    for ((format_code, account), row) in rows {
        let (current_debit, current_credit) =
            row.current.as_ref().map_or(("", ""), |(debit, credit)| {
                (debit.as_str(), credit.as_str())
            });
        let (previous_debit, previous_credit) =
            row.previous.as_ref().map_or(("", ""), |(debit, credit)| {
                (debit.as_str(), credit.as_str())
            });
        let mut record = vec![
            "partial".to_owned(),
            selection.format_table.to_owned(),
            format_code,
            row.format_name,
            account,
            row.account_name,
            row.kind,
            selection.currency.to_owned(),
            current_debit.to_owned(),
            current_credit.to_owned(),
            previous_debit.to_owned(),
            previous_credit.to_owned(),
        ];
        if selection.third_month.is_some() {
            let (third_debit, third_credit) =
                row.third.as_ref().map_or(("", ""), |(debit, credit)| {
                    (debit.as_str(), credit.as_str())
                });
            record.extend([third_debit.to_owned(), third_credit.to_owned()]);
        }
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}

fn balances_for_period(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    selection: &Selection<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<BTreeMap<(String, String), Balance>, Box<dyn Error>> {
    let mut output = Vec::new();
    balance_general_analitico::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        selection.currency,
        selection.format_table,
        cost_centers,
        annexes,
        document_types,
        &mut output,
    )?;

    let mut reader = csv::Reader::from_reader(output.as_slice());
    let headers = reader.headers()?.clone();
    let table = column(&headers, "format_table")?;
    let format_code = column(&headers, "format_code")?;
    let format_name = column(&headers, "format_name")?;
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "account_name")?;
    let kind = column(&headers, "type")?;
    let currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit_balance")?;
    let credit = column(&headers, "credit_balance")?;
    let mut balances = BTreeMap::new();

    for record in reader.records() {
        let record = record?;
        if record[table] != *selection.format_table || record[currency] != *selection.currency {
            return Err("analytical balance returned an unexpected format or currency".into());
        }
        let account_code = record[account].to_owned();
        let key = (record[format_code].to_owned(), account_code.clone());
        let balance = Balance {
            format_name: record[format_name].to_owned(),
            account_name: record[account_name].to_owned(),
            kind: record[kind].to_owned(),
            debit: record[debit].to_owned(),
            credit: record[credit].to_owned(),
        };
        if balances.insert(key, balance).is_some() {
            return Err(format!("duplicate analytical balance for account {account_code}").into());
        }
    }

    Ok(balances)
}

fn merge_period(
    rows: &mut BTreeMap<(String, String), ComparativeBalance>,
    balances: BTreeMap<(String, String), Balance>,
    slot: PeriodSlot,
) -> Result<(), Box<dyn Error>> {
    for (key, balance) in balances {
        let format_code = key.0.clone();
        let account_code = key.1.clone();
        let row = rows.entry(key).or_default();
        if !row.format_code.is_empty()
            && (row.format_name != balance.format_name
                || row.account_name != balance.account_name
                || row.kind != balance.kind)
        {
            return Err(format!("account {account_code} changes between selected periods").into());
        }
        row.format_code.clone_from(&format_code);
        row.format_name.clone_from(&balance.format_name);
        row.account_name.clone_from(&balance.account_name);
        row.kind.clone_from(&balance.kind);
        let amounts = (balance.debit, balance.credit);
        match slot {
            PeriodSlot::Current => row.current = Some(amounts),
            PeriodSlot::Previous => row.previous = Some(amounts),
            PeriodSlot::Third => row.third = Some(amounts),
        }
    }
    Ok(())
}
