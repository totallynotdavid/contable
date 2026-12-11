use crate::contabilidad::{pdb, tipo_cambio};
use std::{error::Error, fs::OpenOptions, io::Write, path::Path};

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

pub fn exportar(
    rates_path: &Path,
    period: &str,
    company_ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    pdb::validar_seleccion(period, company_ruc)?;
    let rates: Vec<_> = tipo_cambio::rates_for_month(rates_path, period)?
        .into_iter()
        .filter(|rate| rate.1 == "US")
        .collect();
    if rates.is_empty() {
        return Err(format!("no US exchange rates found for {period}").into());
    }

    let mut contents = String::new();
    for (date, _, buy, sell) in rates {
        contents.push_str(&format!(
            "{}/{}/{}|{}|{}|\r\n",
            &date[8..10],
            &date[5..7],
            &date[..4],
            pdb_rate(&buy)?,
            pdb_rate(&sell)?
        ));
    }

    let path = output_dir.join(format!("{company_ruc}.tc"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    file.write_all(contents.as_bytes())?;
    writeln!(out, "{}", path.display())?;
    Ok(())
}

fn pdb_rate(value: &str) -> Result<String, Box<dyn Error>> {
    let units = tipo_cambio::rate_units(value)?;
    let thousandths = units / 10_000;
    let remainder = units % 10_000;
    let rounded = thousandths
        .checked_add(i128::from(remainder >= 5_000))
        .ok_or("PDB exchange rate overflow")?;
    Ok(format!("{}.{:03}", rounded / 1_000, rounded % 1_000))
}
