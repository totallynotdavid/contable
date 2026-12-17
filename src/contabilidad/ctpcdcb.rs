use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, ctpres12, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 28] = [
    "record_type",
    "parity",
    "section",
    "currency",
    "budget_currency",
    "month_limit",
    "rate_date",
    "cost_center_start",
    "cost_center_end",
    "reference_annex_start",
    "reference_annex_end",
    "cost_center",
    "cost_center_name",
    "account",
    "account_name",
    "month_budget",
    "month_execution",
    "month_variance",
    "month_percent_budget",
    "accumulated_budget",
    "accumulated_execution",
    "accumulated_variance",
    "accumulated_percent_budget",
    "reference_annex_type",
    "reference_annex",
    "reference_annex_name",
    "current_balance",
    "spacing",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub month_limit: &'a str,
    pub rate_date: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub reference_annex_start: &'a str,
    pub reference_annex_end: &'a str,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct BalanceKey {
    annex_type: String,
    annex: String,
    account: String,
}

#[derive(Clone, Default)]
struct Balance {
    amount: i128,
}

pub fn emitir(
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    rates_path: Option<&Path>,
    ctanar_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_reference_annex_range(selection)?;

    let mut cost_report = Vec::new();
    ctpres12::emitir(
        budget_path,
        journal_path,
        accounts_path,
        Some(centers_path),
        rates_path,
        ctpres12::Selection {
            currency: selection.currency,
            month_limit: selection.month_limit,
            rate_date: selection.rate_date,
            account_digits: "8",
            break_by_center: "S",
            cost_center_start: selection.cost_center_start,
            cost_center_end: selection.cost_center_end,
            spacing: "1",
        },
        &mut cost_report,
    )?;

    let account_names = plan_de_cuentas::load_active_account_names(&fs::read(accounts_path)?)?;
    let annex_names = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let balances = load_reference_balances(ctanar_path, selection)?;
    let budget_currency = report_budget_currency(&cost_report)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, &budget_currency))?;
    write_cost_report(&cost_report, selection, &mut writer)?;
    write_reference_balances(
        &balances,
        &account_names,
        &annex_names,
        selection,
        &mut writer,
    )?;
    writer.flush()?;
    Ok(())
}

fn validate_reference_annex_range(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    let start_all = selection.reference_annex_start == "-";
    let end_all = selection.reference_annex_end == "-";
    if start_all != end_all {
        return Err("reference-annex range must use two codes or - for both".into());
    }
    if start_all {
        return Ok(());
    }
    if selection.reference_annex_start.is_empty()
        || selection.reference_annex_end.is_empty()
        || selection.reference_annex_start.len() > 18
        || selection.reference_annex_end.len() > 18
        || selection.reference_annex_start > selection.reference_annex_end
    {
        return Err("reference-annex range must be ordered and use at most 18 characters".into());
    }
    Ok(())
}

fn criteria_row(selection: Selection<'_>, budget_currency: &str) -> [String; 28] {
    let mut row = std::array::from_fn(|_| String::new());
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = "selection".to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = budget_currency.to_owned();
    row[5] = selection.month_limit.to_owned();
    row[6] = selection.rate_date.to_owned();
    row[7] = selection.cost_center_start.to_owned();
    row[8] = selection.cost_center_end.to_owned();
    row[9] = selection.reference_annex_start.to_owned();
    row[10] = selection.reference_annex_end.to_owned();
    row[27] = "1".to_owned();
    row
}

fn report_budget_currency(data: &[u8]) -> Result<String, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let budget_currency = column(&headers, "budget_currency")?;
    for record in reader.records() {
        let row = record?;
        if row.get(record_type) == Some("criteria") {
            return Ok(row[budget_currency].to_owned());
        }
    }
    Err("CTPRES12 output has no criteria row".into())
}

fn write_cost_report<W: Write>(
    data: &[u8],
    selection: Selection<'_>,
    writer: &mut csv::Writer<W>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let budget_currency = column(&headers, "budget_currency")?;
    let center = column(&headers, "cost_center")?;
    let center_name = column(&headers, "cost_center_name")?;
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "account_name")?;
    let month_budget = column(&headers, "month_budget")?;
    let month_execution = column(&headers, "month_executed")?;
    let month_variance = column(&headers, "month_variance")?;
    let month_percent = column(&headers, "month_percent_budget")?;
    let accumulated_budget = column(&headers, "accumulated_budget")?;
    let accumulated_execution = column(&headers, "accumulated_executed")?;
    let accumulated_variance = column(&headers, "accumulated_variance")?;
    let accumulated_percent = column(&headers, "accumulated_percent_budget")?;

    for (index, record) in reader.records().enumerate() {
        let source = record?;
        if source.len() != headers.len() {
            return Err(format!(
                "CTPRES12 cost row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let source_type = source[record_type].trim();
        if source_type == "criteria" {
            continue;
        }
        let mut row = row_template("costs", selection);
        row[0] = match source_type {
            "detail" => "cost_detail",
            "center_total" => "cost_center_total",
            "grand_total" => "cost_grand_total",
            other => return Err(format!("unexpected CTPRES12 row type {other}").into()),
        }
        .to_owned();
        row[4] = source[budget_currency].to_owned();
        row[11] = source[center].to_owned();
        row[12] = source[center_name].to_owned();
        row[13] = source[account].to_owned();
        row[14] = source[account_name].to_owned();
        row[15] = source[month_budget].to_owned();
        row[16] = source[month_execution].to_owned();
        row[17] = source[month_variance].to_owned();
        row[18] = source[month_percent].to_owned();
        row[19] = source[accumulated_budget].to_owned();
        row[20] = source[accumulated_execution].to_owned();
        row[21] = source[accumulated_variance].to_owned();
        row[22] = source[accumulated_percent].to_owned();
        writer.write_record(row)?;
    }
    Ok(())
}

fn row_template(section: &str, selection: Selection<'_>) -> [String; 28] {
    let mut row = criteria_row(selection, "");
    row[0].clear();
    row[2] = section.to_owned();
    row
}

fn load_reference_balances(
    path: &Path,
    selection: Selection<'_>,
) -> Result<BTreeMap<BalanceKey, Balance>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let annex = column(&headers, "A1CODANE")?;
    let annex_type = column(&headers, "A1VANEXO")?;
    let account = column(&headers, "A1CUENTA")?;
    let mn_balance = column(&headers, "A1MNSALDO")?;
    let us_balance = column(&headers, "A1USSALDO")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::<BalanceKey, Balance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTANAR row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let annex_code = row[annex].trim();
        let annex_type_code = row[annex_type].trim();
        let account_code = row[account].trim();
        if annex_code.is_empty() || annex_type_code.is_empty() || account_code.is_empty() {
            continue;
        }
        if selection.reference_annex_start != "-"
            && (annex_code < selection.reference_annex_start
                || annex_code > selection.reference_annex_end)
        {
            continue;
        }
        let amount = if selection.currency == "MN" {
            &row[mn_balance]
        } else if selection.currency == "US" {
            &row[us_balance]
        } else {
            return Err("currency must be MN or US".into());
        };
        let amount = if amount.trim().is_empty() {
            0
        } else {
            cents(amount.trim()).map_err(|error| format!("CTANAR row {row_number}: {error}"))?
        };
        let key = BalanceKey {
            annex_type: annex_type_code.to_owned(),
            annex: annex_code.to_owned(),
            account: account_code.to_owned(),
        };
        let balance = balances.entry(key).or_default();
        balance.amount = balance
            .amount
            .checked_add(amount)
            .ok_or("CTANAR balance overflow")?;
    }

    Ok(balances)
}

fn write_reference_balances<W: Write>(
    balances: &BTreeMap<BalanceKey, Balance>,
    account_names: &std::collections::HashMap<String, String>,
    annex_names: &BTreeMap<(String, String), anexos::ReportIdentity>,
    selection: Selection<'_>,
    writer: &mut csv::Writer<W>,
) -> Result<(), Box<dyn Error>> {
    let mut annex_totals = BTreeMap::<(String, String), i128>::new();
    let mut total = 0_i128;
    for (key, balance) in balances {
        let annex_total = annex_totals
            .entry((key.annex_type.clone(), key.annex.clone()))
            .or_default();
        *annex_total = annex_total
            .checked_add(balance.amount)
            .ok_or("CTANAR annex total overflow")?;
        total = total
            .checked_add(balance.amount)
            .ok_or("CTANAR grand total overflow")?;
        let mut row = row_template("reference_balances", selection);
        row[0] = "reference_balance".to_owned();
        row[13] = key.account.clone();
        row[14] = account_names.get(&key.account).cloned().unwrap_or_default();
        row[23] = key.annex_type.clone();
        row[24] = key.annex.clone();
        row[25] = annex_names
            .get(&(key.annex_type.clone(), key.annex.clone()))
            .map(|annex| annex.name.clone())
            .unwrap_or_default();
        row[26] = money(balance.amount);
        writer.write_record(row)?;
    }
    for ((annex_type, annex), amount) in annex_totals {
        let mut row = row_template("reference_balances", selection);
        row[0] = "reference_annex_total".to_owned();
        row[23] = annex_type;
        row[24] = annex;
        row[25] = annex_names
            .get(&(row[23].clone(), row[24].clone()))
            .map(|annex| annex.name.clone())
            .unwrap_or_default();
        row[26] = money(amount);
        writer.write_record(row)?;
    }
    if !balances.is_empty() {
        let mut row = row_template("reference_balances", selection);
        row[0] = "reference_total".to_owned();
        row[26] = money(total);
        writer.write_record(row)?;
    }
    Ok(())
}
