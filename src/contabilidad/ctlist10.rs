use crate::{
    contabilidad::ganancias_perdidas::{Totals, load_workpaper},
    contabilidad::importes::money,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let workpaper = load_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        "71",
        cost_centers,
        annexes,
        document_types,
    )?;
    let mut rubrics = BTreeMap::<String, (String, Totals)>::new();
    for (account_code, totals) in workpaper.totals {
        let account = workpaper
            .accounts
            .get(&account_code)
            .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
        if account.format_code.is_empty() {
            continue;
        }
        let Some(name) = workpaper.format_names.get(&account.format_code) else {
            continue;
        };
        let rubric = rubrics
            .entry(account.format_code.clone())
            .or_insert_with(|| (name.clone(), Totals::default()));
        rubric.1.month_debit = rubric
            .1
            .month_debit
            .checked_add(totals.month_debit)
            .ok_or("income and expense debit total overflow")?;
        rubric.1.month_credit = rubric
            .1
            .month_credit
            .checked_add(totals.month_credit)
            .ok_or("income and expense credit total overflow")?;
        rubric.1.accumulated_debit = rubric
            .1
            .accumulated_debit
            .checked_add(totals.accumulated_debit)
            .ok_or("income and expense accumulated debit total overflow")?;
        rubric.1.accumulated_credit = rubric
            .1
            .accumulated_credit
            .checked_add(totals.accumulated_credit)
            .ok_or("income and expense accumulated credit total overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "parity",
        "format_table",
        "format_code",
        "format_name",
        "month",
        "currency",
        "month_debit",
        "month_credit",
        "year_to_date_debit",
        "year_to_date_credit",
    ])?;
    for (format_code, (format_name, totals)) in rubrics {
        writer.write_record([
            "partial".to_owned(),
            "71".to_owned(),
            format_code,
            format_name,
            month.to_owned(),
            currency.to_owned(),
            money(totals.month_debit),
            money(totals.month_credit),
            money(totals.accumulated_debit),
            money(totals.accumulated_credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
