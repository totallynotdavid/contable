use crate::contabilidad::{pdb, tipo_cambio};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 9] = [
    "record_type",
    "parity",
    "period",
    "company_ruc",
    "pdb_filename",
    "date",
    "currency",
    "buy",
    "sell",
];

pub fn emitir(
    rates_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    pdb::validar_seleccion(period, company_ruc)?;
    let rates: Vec<_> = tipo_cambio::rates_for_month(rates_path, period)?
        .into_iter()
        .filter(|rate| rate.1 == "US")
        .collect();
    if rates.is_empty() {
        return Err(format!("no US exchange rates found for {period}").into());
    }

    let filename = format!("{company_ruc}.tc");
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        period,
        company_ruc,
        &filename,
        "",
        "",
        "",
        "",
    ])?;
    for (date, currency, buy, sell) in rates {
        writer.write_record([
            "rate",
            "partial",
            period,
            company_ruc,
            &filename,
            &date,
            &currency,
            &buy,
            &sell,
        ])?;
    }
    writer.flush()?;
    Ok(())
}
