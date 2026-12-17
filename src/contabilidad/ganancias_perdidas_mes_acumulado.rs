use crate::{
    contabilidad::ganancias_perdidas::{Workpaper, load_workpaper},
    contabilidad::importes::money,
};
use std::{error::Error, io::Write, path::Path};

#[derive(Clone, Copy)]
enum Columns {
    Month,
    Accumulated,
    Both,
}

impl Columns {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "mes" => Ok(Self::Month),
            "acumulado" => Ok(Self::Accumulated),
            "ambos" => Ok(Self::Both),
            _ => Err("columns must be mes, acumulado, or ambos".into()),
        }
    }

    fn includes_month(self) -> bool {
        matches!(self, Self::Month | Self::Both)
    }

    fn includes_accumulated(self) -> bool {
        matches!(self, Self::Accumulated | Self::Both)
    }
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
    columns: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let columns = Columns::parse(columns)?;
    let Workpaper {
        accounts,
        format_names,
        totals,
    } = load_workpaper(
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
    let mut header = vec![
        "format_table",
        "format_code",
        "format_name",
        "account",
        "account_name",
        "type",
        "currency",
    ];
    if columns.includes_month() {
        header.extend(["month_debit", "month_credit"]);
    }
    if columns.includes_accumulated() {
        header.extend(["accumulated_debit", "accumulated_credit"]);
    }
    writer.write_record(header)?;

    let mut rows = Vec::new();
    for (code, totals) in totals {
        let account = accounts
            .get(&code)
            .ok_or_else(|| format!("account {code} is missing from the chart"))?;
        let Some(format_name) = format_names.get(&account.format_code) else {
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
        let mut row = vec![
            format_table.to_owned(),
            format_code,
            format_name,
            code,
            account_name,
            kind,
            currency.to_owned(),
        ];
        if columns.includes_month() {
            row.extend([money(totals.month_debit), money(totals.month_credit)]);
        }
        if columns.includes_accumulated() {
            row.extend([
                money(totals.accumulated_debit),
                money(totals.accumulated_credit),
            ]);
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
