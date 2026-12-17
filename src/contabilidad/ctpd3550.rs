use crate::{
    contabilidad::ctregv12,
    contabilidad::importes::{cents, money},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::PathBuf,
};

const HEADERS: [&str; 17] = [
    "record_type",
    "parity",
    "year",
    "company_ruc",
    "month",
    "document_type",
    "series",
    "document_date",
    "document_number",
    "customer_ruc",
    "customer_name",
    "total_sales_mn",
    "taxable_sales_mn",
    "export_sales_mn",
    "unaffected_sales_mn",
    "igv_mn",
    "source_month",
];

const ARCHIVE_COUNT: usize = 12;

#[derive(Default)]
struct Totals {
    total_sales: i128,
    taxable_sales: i128,
}

impl Totals {
    fn add(&mut self, total_sales: i128, taxable_sales: i128) -> Result<(), Box<dyn Error>> {
        self.total_sales = self
            .total_sales
            .checked_add(total_sales)
            .ok_or("annual sales total overflows")?;
        self.taxable_sales = self
            .taxable_sales
            .checked_add(taxable_sales)
            .ok_or("annual taxable sales total overflows")?;
        Ok(())
    }
}

struct Detail {
    month: String,
    document_type: String,
    series: String,
    document_date: String,
    document_number: String,
    customer_ruc: String,
    customer_name: String,
    total_sales: i128,
    taxable_sales: i128,
    export_sales: i128,
    unaffected_sales: i128,
    igv: i128,
    source_month: String,
}

pub fn emitir(
    year: &str,
    company_ruc: &str,
    monthly_registers: &[Option<PathBuf>],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(year, company_ruc, monthly_registers)?;

    let mut monthly_totals: BTreeMap<(String, String, String), Totals> = BTreeMap::new();
    let mut details = Vec::new();
    let mut months_with_sales = HashSet::new();

    for (index, path) in monthly_registers.iter().enumerate() {
        let Some(path) = path else { continue };
        let source_month = format!("{:02}", index + 1);
        let rows = ctregv12::leer(path)?;
        for (row_index, row) in rows.iter().enumerate() {
            let document_date = value(row, "VT_FECDOC")?;
            if document_date.is_empty() {
                return Err(format!(
                    "{} row {}: VT_FECDOC is required for CTPD3550",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            if !document_date.starts_with(&format!("{year}-")) {
                continue;
            }

            let month_number = document_date
                .get(5..7)
                .and_then(|month| month.parse::<u8>().ok())
                .filter(|month| (1..=12).contains(month))
                .ok_or_else(|| {
                    format!(
                        "{} row {}: VT_FECDOC has an invalid month",
                        path.display(),
                        row_index + 2
                    )
                })?;
            let month = format!("{month_number:02}");
            let document_type = value(row, "VT_TIPDOC")?.to_owned();
            let series = value(row, "VT_SERDOC")?.to_owned();
            let document_number = value(row, "VT_NUMDOC")?.to_owned();
            let total_sales = parse_amount(value(row, "VT_MNTOTAL")?, "VT_MNTOTAL")?;
            let taxable_sales = parse_amount(value(row, "VT_MNAFEC")?, "VT_MNAFEC")?;
            let export_sales = parse_amount(value(row, "VT_MNEXPO")?, "VT_MNEXPO")?;
            let unaffected_sales = parse_amount(value(row, "VT_MNINAF")?, "VT_MNINAF")?;
            let igv = parse_amount(value(row, "VT_MNIGV")?, "VT_MNIGV")?;

            monthly_totals
                .entry((document_type.clone(), series.clone(), month.clone()))
                .or_default()
                .add(total_sales, taxable_sales)?;
            months_with_sales.insert(month.clone());
            details.push(Detail {
                month,
                document_type,
                series,
                document_date: document_date.to_owned(),
                document_number,
                customer_ruc: value(row, "VT_RUC")?.to_owned(),
                customer_name: value(row, "VT_NOMBRE")?.to_owned(),
                total_sales,
                taxable_sales,
                export_sales,
                unaffected_sales,
                igv,
                source_month: source_month.clone(),
            });
        }
    }

    details.sort_by(|left, right| {
        (
            &left.document_type,
            &left.series,
            &left.document_number,
            &left.month,
        )
            .cmp(&(
                &right.document_type,
                &right.series,
                &right.document_number,
                &right.month,
            ))
    });

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    let mut criteria = blank_row();
    criteria[0] = "criteria".into();
    criteria[1] = "partial".into();
    criteria[2] = year.into();
    criteria[3] = company_ruc.into();
    writer.write_record(criteria)?;

    for month in 1..=ARCHIVE_COUNT {
        let month = format!("{month:02}");
        if !months_with_sales.contains(&month) {
            let mut row = blank_row();
            row[0] = "missing_month".into();
            row[1] = "partial".into();
            row[2] = year.into();
            row[3] = company_ruc.into();
            row[4] = month;
            writer.write_record(row)?;
        }
    }

    for detail in details {
        let mut row = blank_row();
        row[0] = "detail".into();
        row[1] = "partial".into();
        row[2] = year.into();
        row[3] = company_ruc.into();
        row[4] = detail.month;
        row[5] = detail.document_type;
        row[6] = detail.series;
        row[7] = detail.document_date;
        row[8] = detail.document_number;
        row[9] = detail.customer_ruc;
        row[10] = detail.customer_name;
        row[11] = money(detail.total_sales);
        row[12] = money(detail.taxable_sales);
        row[13] = money(detail.export_sales);
        row[14] = money(detail.unaffected_sales);
        row[15] = money(detail.igv);
        row[16] = detail.source_month;
        writer.write_record(row)?;
    }

    let mut annual_totals = Totals::default();
    for ((document_type, series, month), totals) in monthly_totals {
        annual_totals.add(totals.total_sales, totals.taxable_sales)?;
        let mut row = blank_row();
        row[0] = "monthly_summary".into();
        row[1] = "partial".into();
        row[2] = year.into();
        row[3] = company_ruc.into();
        row[4] = month;
        row[5] = document_type;
        row[6] = series;
        row[11] = money(totals.total_sales);
        row[12] = money(totals.taxable_sales);
        writer.write_record(row)?;
    }

    let mut total = blank_row();
    total[0] = "annual_total".into();
    total[1] = "partial".into();
    total[2] = year.into();
    total[3] = company_ruc.into();
    total[11] = money(annual_totals.total_sales);
    total[12] = money(annual_totals.taxable_sales);
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

fn validate_selection(
    year: &str,
    company_ruc: &str,
    monthly_registers: &[Option<PathBuf>],
) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must contain four digits".into());
    }
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain eleven digits".into());
    }
    if monthly_registers.len() != ARCHIVE_COUNT {
        return Err("CTPD3550 needs one monthly archive slot for each month".into());
    }
    Ok(())
}

fn value<'a>(row: &'a [String], field: &str) -> Result<&'a str, Box<dyn Error>> {
    let index = ctregv12::indice(field).ok_or_else(|| format!("unknown CTREGV12 field {field}"))?;
    row.get(index)
        .map(String::as_str)
        .ok_or_else(|| format!("CTREGV12 row is missing {field}").into())
}

fn parse_amount(value: &str, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| format!("{field}: {error}").into())
}

fn blank_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}
