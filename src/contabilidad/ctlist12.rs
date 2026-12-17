use crate::{contabilidad::ganancias_perdidas::load_workpaper, contabilidad::importes::money};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    initial_month: &str,
    final_month: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (year, first) = parse_month(initial_month)?;
    let (final_year, last) = parse_month(final_month)?;
    if year != final_year {
        return Err("initial and final months must be in the same year".into());
    }
    if first > last {
        return Err("initial month must not be after final month".into());
    }

    let mut rubrics = BTreeMap::<String, (String, BTreeMap<String, (i128, i128)>)>::new();
    for number in first..=last {
        let month = format!("{year}-{number:02}");
        let workpaper = load_workpaper(
            periods,
            states,
            journal,
            accounts,
            rates,
            formats,
            &month,
            currency,
            "72",
            cost_centers,
            annexes,
            document_types,
        )?;

        for account in workpaper.accounts.values() {
            if account.format_code.is_empty() {
                continue;
            }
            let Some(name) = workpaper.format_names.get(&account.format_code) else {
                continue;
            };
            rubrics
                .entry(account.format_code.clone())
                .or_insert_with(|| (name.clone(), BTreeMap::new()));
        }

        let mut totals = BTreeMap::<String, (i128, i128)>::new();
        for (account_code, account_totals) in workpaper.totals {
            let account = workpaper
                .accounts
                .get(&account_code)
                .ok_or_else(|| format!("account {account_code} is missing from the chart"))?;
            if account.format_code.is_empty()
                || !workpaper.format_names.contains_key(&account.format_code)
            {
                continue;
            }
            let entry = totals.entry(account.format_code.clone()).or_default();
            entry.0 = entry
                .0
                .checked_add(account_totals.month_debit)
                .ok_or("annual comparison debit total overflow")?;
            entry.1 = entry
                .1
                .checked_add(account_totals.month_credit)
                .ok_or("annual comparison credit total overflow")?;
        }
        for (code, (_, months)) in &mut rubrics {
            months.insert(month.clone(), totals.get(code).copied().unwrap_or_default());
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "parity",
        "format_table",
        "format_code",
        "format_name",
        "month",
        "currency",
        "debit",
        "credit",
    ])?;
    for (code, (name, months)) in rubrics {
        for number in first..=last {
            let month = format!("{year}-{number:02}");
            let (debit, credit) = months.get(&month).copied().unwrap_or_default();
            writer.write_record([
                "partial".to_owned(),
                "72".to_owned(),
                code.clone(),
                name.clone(),
                month,
                currency.to_owned(),
                money(debit),
                money(credit),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn parse_month(month: &str) -> Result<(String, u8), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must be YYYY-MM".into());
    }
    let number = (bytes[5] - b'0') * 10 + bytes[6] - b'0';
    if !(1..=12).contains(&number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok((month[..4].to_owned(), number))
}
