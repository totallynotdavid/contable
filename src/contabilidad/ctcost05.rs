use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{centros_costo, consolidacion, periodos},
    vouchers::{self, column},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct Windows {
    prior: Totals,
    month: Totals,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: &Path,
    month: &str,
    currency: &str,
    center_start: &str,
    center_end: &str,
    sign_change: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let change_sign = match sign_change {
        "S" => true,
        "N" => false,
        _ => return Err("sign change must be S or N".into()),
    };
    periodos::validar_consolidado_mes(periods, periodos::MesContable::parse(month)?)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    if center_start > center_end {
        return Err("cost center start must not be greater than end".into());
    }
    if !centers.contains_key(center_start) || !centers.contains_key(center_end) {
        return Err("cost center range endpoints must exist in the cost-center CSV".into());
    }
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Some(cost_centers),
        annexes,
        document_types,
    )?;

    let windows = accumulate(
        &fs::read(journal)?,
        month,
        currency,
        center_start,
        center_end,
        &centers,
        change_sign,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "month",
        "currency",
        "center_start",
        "center_end",
        "sign_change",
        "scope",
        "cost_center",
        "cost_center_name",
        "prior_debit",
        "prior_credit",
        "month_debit",
        "month_credit",
        "current_debit",
        "current_credit",
    ])?;
    for (center, name) in centers.range(center_start.to_owned()..=center_end.to_owned()) {
        let windows = windows.get(center).copied().unwrap_or_default();
        let current = Totals {
            debit: windows
                .prior
                .debit
                .checked_add(windows.month.debit)
                .ok_or("cost total overflow")?,
            credit: windows
                .prior
                .credit
                .checked_add(windows.month.credit)
                .ok_or("cost total overflow")?,
        };
        writer.write_record([
            month,
            currency,
            center_start,
            center_end,
            sign_change,
            "partial",
            center,
            name,
            &money(windows.prior.debit),
            &money(windows.prior.credit),
            &money(windows.month.debit),
            &money(windows.month.credit),
            &money(current.debit),
            &money(current.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn accumulate(
    journal: &[u8],
    month: &str,
    currency: &str,
    center_start: &str,
    center_end: &str,
    centers: &BTreeMap<String, String>,
    change_sign: bool,
) -> Result<BTreeMap<String, Windows>, Box<dyn Error>> {
    let first_month = format!("{}-01", &month[..4]);
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut windows = BTreeMap::<String, Windows>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let row_month = row[date]
            .get(..7)
            .ok_or("journal date must use YYYY-MM-DD")?;
        if row_month < first_month.as_str()
            || row_month > month
            || row[source_currency] != *currency
        {
            continue;
        }
        let center_code = &row[center];
        if center_code.is_empty() || center_code < center_start || center_code > center_end {
            continue;
        }
        if !centers.contains_key(center_code) {
            return Err(format!("unknown cost center {center_code} in journal").into());
        }
        let mut value = cents(&row[amount])?;
        if change_sign {
            value = value.checked_neg().ok_or("cost amount overflow")?;
        }
        let totals = match row_month == month {
            true => &mut windows.entry(center_code.to_owned()).or_default().month,
            false => &mut windows.entry(center_code.to_owned()).or_default().prior,
        };
        let side_total = match &row[side] {
            "D" | "+" => &mut totals.debit,
            "H" | "-" => &mut totals.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *side_total = side_total.checked_add(value).ok_or("cost total overflow")?;
    }
    Ok(windows)
}
