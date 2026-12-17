use crate::{contabilidad::ganancias_perdidas::load_workpaper, contabilidad::importes::money};
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
enum AcmAccounts {
    Include,
    Exclude,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    include_acm: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let acm_accounts = match include_acm {
        "S" => AcmAccounts::Include,
        "N" => AcmAccounts::Exclude,
        _ => return Err("include-ACM must be S or N".into()),
    };
    let workpaper = load_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        format_table,
        cost_centers,
        annexes,
        document_types,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
        "month_debit",
        "month_credit",
    ])?;
    let mut rows = Vec::new();
    for (code, totals) in workpaper.totals {
        let account = workpaper
            .accounts
            .get(&code)
            .ok_or_else(|| format!("account {code} is missing from the chart"))?;
        if matches!(acm_accounts, AcmAccounts::Exclude) && account.inflation_adjustment != "N" {
            continue;
        }
        let Some(format_name) = workpaper.format_names.get(&account.format_code) else {
            continue;
        };
        rows.push((
            account.format_code.clone(),
            code,
            account.name.clone(),
            account.kind.clone(),
            format_name.clone(),
            totals,
        ));
    }
    rows.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    for (format_code, code, account_name, kind, format_name, totals) in rows {
        writer.write_record([
            format_table.to_owned(),
            format_code,
            format_name,
            code,
            account_name,
            kind,
            currency.to_owned(),
            money(totals.month_debit),
            money(totals.month_credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
