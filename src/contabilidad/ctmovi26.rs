pub use super::comprobantes::reporte_totales;

use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const MONTH_COLUMNS: [&str; 12] = [
    "month_01", "month_02", "month_03", "month_04", "month_05", "month_06", "month_07", "month_08",
    "month_09", "month_10", "month_11", "month_12",
];

pub fn reporte_anual(
    general_tables: &Path,
    states: &Path,
    journal: &Path,
    year: &str,
    measure: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("report year must contain four digits".into());
    }
    if !matches!(measure, "comprobantes" | "registros") {
        return Err("measure must be comprobantes or registros".into());
    }

    let mut catalog_data = Vec::new();
    super::subdiarios::importar(general_tables, &mut catalog_data)?;
    let mut catalog_reader = csv::Reader::from_reader(catalog_data.as_slice());
    let mut subjournals = BTreeMap::new();
    for row in catalog_reader.records() {
        let row = row?;
        subjournals.insert(row[0].to_owned(), row[1].to_owned());
    }

    let mut monthly_counts = subjournals
        .keys()
        .cloned()
        .map(|code| (code, [0_usize; 12]))
        .collect::<BTreeMap<_, _>>();
    let year_prefix = format!("{year}-");
    for voucher in super::comprobantes::conteos_por_comprobante(states, journal)? {
        if !voucher.date.starts_with(&year_prefix) {
            continue;
        }
        let month = voucher
            .date
            .get(5..7)
            .ok_or("voucher date has no month")?
            .parse::<usize>()?
            .checked_sub(1)
            .ok_or("voucher month must be between 01 and 12")?;
        let counts = monthly_counts
            .get_mut(&voucher.subjournal)
            .ok_or_else(|| format!("subjournal {} is missing from Table 02", voucher.subjournal))?;
        let count = counts
            .get_mut(month)
            .ok_or("voucher month must be between 01 and 12")?;
        let amount = if measure == "comprobantes" {
            1
        } else {
            voucher.lines
        };
        *count = count.checked_add(amount).ok_or("annual count overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    let mut headers = vec![
        "record_type".to_owned(),
        "year".to_owned(),
        "measure".to_owned(),
        "parity".to_owned(),
        "subjournal".to_owned(),
        "subjournal_name".to_owned(),
    ];
    headers.extend(MONTH_COLUMNS.map(str::to_owned));
    headers.push("year_total".to_owned());
    writer.write_record(&headers)?;

    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = year.to_owned();
    criteria[2] = measure.to_owned();
    criteria[3] = "partial".to_owned();
    writer.write_record(&criteria)?;

    let mut year_totals = [0_usize; 12];
    for (code, name) in &subjournals {
        let counts = monthly_counts
            .get(code)
            .ok_or_else(|| format!("subjournal {code} is missing from Table 02"))?;
        for (total, count) in year_totals.iter_mut().zip(counts) {
            *total = total.checked_add(*count).ok_or("annual count overflow")?;
        }
        writer.write_record(annual_row("detail", year, measure, code, name, counts)?)?;
    }
    writer.write_record(annual_row("total", year, measure, "", "", &year_totals)?)?;
    writer.flush()?;
    Ok(())
}

fn annual_row(
    record_type: &str,
    year: &str,
    measure: &str,
    subjournal: &str,
    name: &str,
    counts: &[usize; 12],
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut row = vec![
        record_type.to_owned(),
        year.to_owned(),
        measure.to_owned(),
        "partial".to_owned(),
        subjournal.to_owned(),
        name.to_owned(),
    ];
    let mut total = 0_usize;
    for count in counts {
        total = total.checked_add(*count).ok_or("annual count overflow")?;
        row.push(count.to_string());
    }
    row.push(total.to_string());
    Ok(row)
}
