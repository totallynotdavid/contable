use crate::{
    contabilidad::{anexos, comprobantes, ctregv12},
    vouchers::{cents, money},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "year",
    "mode",
    "archive_months",
    "foreign_customer_filter",
    "currency",
    "grouping",
    "annex_type",
    "customer_code",
    "ruc",
    "customer_name",
    "identity_conflict",
    "document_count",
    "month",
    "document_type",
    "series",
    "document_number",
    "document_date",
    "taxable_base",
    "unaffected_base",
    "igv",
    "total_amount",
];

const ARCHIVE_MONTHS: usize = 12;

struct Amount {
    cents: i128,
    complete: bool,
}

impl Default for Amount {
    fn default() -> Self {
        Self {
            cents: 0,
            complete: true,
        }
    }
}

impl Amount {
    fn add(&mut self, value: &str, label: &str) -> Result<(), Box<dyn Error>> {
        if value.is_empty() {
            self.complete = false;
            return Ok(());
        }
        let value = cents(value).map_err(|error| format!("{label}: {error}"))?;
        self.cents = self
            .cents
            .checked_add(value)
            .ok_or_else(|| format!("{label} total overflows"))?;
        Ok(())
    }

    fn display(&self) -> String {
        if self.complete {
            money(self.cents)
        } else {
            String::new()
        }
    }
}

#[derive(Default)]
struct Amounts {
    taxable_base: Amount,
    unaffected_base: Amount,
    igv: Amount,
    total: Amount,
}

impl Amounts {
    fn add(
        &mut self,
        row: &[String],
        columns: &Columns,
        currency: &str,
    ) -> Result<(), Box<dyn Error>> {
        let (taxable_base, unaffected_base, igv, total) = if currency == "MN" {
            (
                &row[columns.taxable_base_mn],
                &row[columns.unaffected_base_mn],
                &row[columns.igv_mn],
                &row[columns.total_mn],
            )
        } else {
            (
                &row[columns.taxable_base_us],
                &row[columns.unaffected_base_us],
                &row[columns.igv_us],
                &row[columns.total_us],
            )
        };
        self.taxable_base.add(taxable_base, "taxable base")?;
        self.unaffected_base
            .add(unaffected_base, "unaffected base")?;
        self.igv.add(igv, "IGV")?;
        self.total.add(total, "total amount")?;
        Ok(())
    }
}

#[derive(Clone)]
struct SalesDetail {
    month: String,
    document_type: String,
    series: String,
    number: String,
    date: String,
    taxable_base: String,
    unaffected_base: String,
    igv: String,
    total: String,
}

#[derive(Default)]
struct CustomerSummary {
    currency: String,
    grouping: String,
    key: String,
    annex_type: String,
    code: String,
    ruc: String,
    name: String,
    identity_conflict: bool,
    document_count: u64,
    amounts: Amounts,
    details: Vec<SalesDetail>,
}

#[derive(Default)]
pub(crate) struct CustomerIdentitySummary {
    pub(crate) code: String,
    pub(crate) ruc: String,
    pub(crate) name: String,
    pub(crate) identity_conflict: bool,
    pub(crate) document_count: u64,
}

struct Columns {
    accounting_date: usize,
    document_date: usize,
    currency: usize,
    annex_type: usize,
    customer_code: usize,
    ruc: usize,
    name: usize,
    subjournal: usize,
    voucher: usize,
    document_type: usize,
    series: usize,
    number: usize,
    taxable_base_mn: usize,
    unaffected_base_mn: usize,
    igv_mn: usize,
    total_mn: usize,
    taxable_base_us: usize,
    unaffected_base_us: usize,
    igv_us: usize,
    total_us: usize,
}

pub fn emitir(
    year: &str,
    mode: &str,
    archives: &[PathBuf],
    annexes_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = annexes_path
        .map(|path| {
            let data = fs::read(path)?;
            anexos::load_pdb_identities(&data)
        })
        .transpose()?;
    let foreign_filter = if identities.is_some() {
        "exclude-non-domiciled"
    } else {
        "unavailable-in-monthly-archive"
    };
    let customers = customer_summaries_with_identities(year, mode, archives, identities.as_ref())?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(year, mode, foreign_filter))?;
    for summary in customers {
        writer.write_record(summary_row(year, mode, foreign_filter, &summary))?;
        if mode == "D" {
            let mut details = summary.details.clone();
            details.sort_by_key(|detail| {
                (
                    detail.month.clone(),
                    detail.date.clone(),
                    detail.document_type.clone(),
                    detail.series.clone(),
                    detail.number.clone(),
                )
            });
            for detail in details {
                writer.write_record(detail_row(year, mode, foreign_filter, &summary, detail))?;
            }
        }
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn customer_identity_summaries(
    year: &str,
    archives: &[PathBuf],
) -> Result<Vec<CustomerIdentitySummary>, Box<dyn Error>> {
    let summaries = customer_summaries(year, "R", archives)?;
    let mut customers = BTreeMap::<(String, String, String), CustomerIdentitySummary>::new();
    for summary in summaries {
        let key = (
            summary.annex_type.clone(),
            summary.grouping.clone(),
            summary.key.clone(),
        );
        let customer = customers.entry(key).or_default();
        merge_field(
            &mut customer.code,
            &summary.code,
            &mut customer.identity_conflict,
        );
        merge_field(
            &mut customer.ruc,
            &summary.ruc,
            &mut customer.identity_conflict,
        );
        merge_field(
            &mut customer.name,
            &summary.name,
            &mut customer.identity_conflict,
        );
        customer.identity_conflict |= summary.identity_conflict;
        customer.document_count = customer
            .document_count
            .checked_add(summary.document_count)
            .ok_or("customer document count overflows")?;
    }
    let mut customers = customers.into_iter().collect::<Vec<_>>();
    customers.sort_by_key(|(key, customer)| (customer.name.to_lowercase(), key.clone()));
    Ok(customers
        .into_iter()
        .map(|(_, customer)| customer)
        .collect())
}

fn customer_summaries(
    year: &str,
    mode: &str,
    archives: &[PathBuf],
) -> Result<Vec<CustomerSummary>, Box<dyn Error>> {
    customer_summaries_with_identities(year, mode, archives, None)
}

fn customer_summaries_with_identities(
    year: &str,
    mode: &str,
    archives: &[PathBuf],
    identities: Option<&BTreeMap<(String, String), anexos::PdbIdentity>>,
) -> Result<Vec<CustomerSummary>, Box<dyn Error>> {
    validate_selection(year, mode, archives.len())?;
    let columns = columns()?;
    let mut customers = BTreeMap::<(String, String, String, String), CustomerSummary>::new();
    let mut documents = HashSet::new();

    for (index, path) in archives.iter().enumerate() {
        let expected_month = format!("{year}-{:02}", index + 1);
        let rows = ctregv12::leer(path).map_err(|error| format!("{}: {error}", path.display()))?;
        for (row_index, row) in rows.iter().enumerate() {
            let accounting_date = &row[columns.accounting_date];
            if accounting_date.get(..7) != Some(expected_month.as_str()) {
                return Err(format!(
                    "{} row {} belongs to {}, expected {expected_month}",
                    path.display(),
                    row_index + 2,
                    accounting_date.get(..7).unwrap_or("a date without a month")
                )
                .into());
            }

            let document_date = &row[columns.document_date];
            if document_date.is_empty() || !comprobantes::valid_date(document_date) {
                return Err(format!(
                    "{} row {} has no valid sales document date",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            if document_date.get(..4) != Some(year) {
                continue;
            }

            if row[columns.annex_type].trim() != "C" {
                return Err(format!(
                    "{} row {} is not a customer annex",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            let customer_code = row[columns.customer_code].trim();
            if let Some(identities) = identities {
                let key = ("C".to_owned(), customer_code.to_owned());
                let identity = identities.get(&key).ok_or_else(|| {
                    format!(
                        "{} row {}: customer {} has no active type-C annex",
                        path.display(),
                        row_index + 2,
                        customer_code
                    )
                })?;
                if identity.status != "V" {
                    return Err(format!(
                        "{} row {}: customer {} does not have an active type-C annex",
                        path.display(),
                        row_index + 2,
                        customer_code
                    )
                    .into());
                }
                match identity.person_type.as_str() {
                    "D" => continue,
                    "J" | "N" => {}
                    value => {
                        return Err(format!(
                            "{} row {}: customer {} has unsupported person type {:?}",
                            path.display(),
                            row_index + 2,
                            customer_code,
                            value
                        )
                        .into());
                    }
                }
            }
            let currency = row[columns.currency].trim();
            if !matches!(currency, "MN" | "US") {
                return Err(format!(
                    "{} row {} has unsupported currency {currency}",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            let document_key = (
                row[columns.document_type].trim().to_owned(),
                row[columns.series].trim().to_owned(),
                row[columns.number].trim().to_owned(),
            );
            if !documents.insert(document_key) {
                return Err(format!(
                    "{} row {} duplicates a sales document from another monthly archive",
                    path.display(),
                    row_index + 2
                )
                .into());
            }
            let (grouping, key) = customer_key(row, &columns);
            let map_key = (
                currency.to_owned(),
                row[columns.annex_type].trim().to_owned(),
                grouping.clone(),
                key.clone(),
            );
            let summary = customers.entry(map_key).or_insert_with(|| CustomerSummary {
                currency: currency.to_owned(),
                grouping,
                key,
                annex_type: row[columns.annex_type].trim().to_owned(),
                code: row[columns.customer_code].trim().to_owned(),
                ruc: row[columns.ruc].trim().to_owned(),
                name: row[columns.name].trim().to_owned(),
                ..CustomerSummary::default()
            });
            merge_identity(summary, row, &columns);
            summary.document_count = summary
                .document_count
                .checked_add(1)
                .ok_or("customer document count overflows")?;
            summary.amounts.add(row, &columns, currency)?;
            if mode == "D" {
                summary
                    .details
                    .push(detail(row, &columns, &expected_month)?);
            }
        }
    }

    let mut customers = customers.into_values().collect::<Vec<_>>();
    customers.sort_by_key(|summary| {
        (
            summary.name.to_lowercase(),
            summary.key.clone(),
            summary.currency.clone(),
        )
    });
    Ok(customers)
}

fn validate_selection(year: &str, mode: &str, archive_count: usize) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be YYYY".into());
    }
    if !matches!(mode, "R" | "D") {
        return Err("mode must be R (summary) or D (detail)".into());
    }
    if archive_count != ARCHIVE_MONTHS {
        return Err("provide one sales archive for each month, January through December".into());
    }
    Ok(())
}

fn columns() -> Result<Columns, Box<dyn Error>> {
    Ok(Columns {
        accounting_date: index("VT_FECCOM")?,
        document_date: index("VT_FECDOC")?,
        currency: index("VT_CODMON")?,
        annex_type: index("VT_VANEXO")?,
        customer_code: index("VT_CODANE")?,
        ruc: index("VT_RUC")?,
        name: index("VT_NOMBRE")?,
        subjournal: index("VT_SUBDIA")?,
        voucher: index("VT_COMPRO")?,
        document_type: index("VT_TIPDOC")?,
        series: index("VT_SERDOC")?,
        number: index("VT_NUMDOC")?,
        taxable_base_mn: index("VT_MNAFEC")?,
        unaffected_base_mn: index("VT_MNINAF")?,
        igv_mn: index("VT_MNIGV")?,
        total_mn: index("VT_MNTOTAL")?,
        taxable_base_us: index("VT_USAFEC")?,
        unaffected_base_us: index("VT_USINAF")?,
        igv_us: index("VT_USIGV")?,
        total_us: index("VT_USTOTAL")?,
    })
}

fn index(name: &str) -> Result<usize, Box<dyn Error>> {
    ctregv12::indice(name).ok_or_else(|| format!("sales archive is missing {name}").into())
}

fn customer_key(row: &[String], columns: &Columns) -> (String, String) {
    let code = row[columns.customer_code].trim();
    if !code.is_empty() {
        return ("annex".to_owned(), code.to_owned());
    }
    let ruc = row[columns.ruc].trim();
    if !ruc.is_empty() {
        return ("ruc".to_owned(), ruc.to_owned());
    }
    let name = row[columns.name].trim();
    if !name.is_empty() {
        return ("name".to_owned(), name.to_lowercase());
    }
    (
        "document".to_owned(),
        format!(
            "{}:{}:{}:{}",
            row[columns.accounting_date],
            row[columns.subjournal],
            row[columns.voucher],
            row[columns.number]
        ),
    )
}

fn merge_identity(summary: &mut CustomerSummary, row: &[String], columns: &Columns) {
    merge_field(
        &mut summary.annex_type,
        &row[columns.annex_type],
        &mut summary.identity_conflict,
    );
    merge_field(
        &mut summary.code,
        &row[columns.customer_code],
        &mut summary.identity_conflict,
    );
    merge_field(
        &mut summary.ruc,
        &row[columns.ruc],
        &mut summary.identity_conflict,
    );
    merge_field(
        &mut summary.name,
        &row[columns.name],
        &mut summary.identity_conflict,
    );
}

fn merge_field(current: &mut String, incoming: &str, conflict: &mut bool) {
    let incoming = incoming.trim();
    if incoming.is_empty() {
        return;
    }
    if current.is_empty() {
        current.push_str(incoming);
    } else if current != incoming {
        *conflict = true;
    }
}

fn detail(row: &[String], columns: &Columns, month: &str) -> Result<SalesDetail, Box<dyn Error>> {
    let currency = row[columns.currency].trim();
    let (taxable_base, unaffected_base, igv, total) = if currency == "MN" {
        (
            &row[columns.taxable_base_mn],
            &row[columns.unaffected_base_mn],
            &row[columns.igv_mn],
            &row[columns.total_mn],
        )
    } else {
        (
            &row[columns.taxable_base_us],
            &row[columns.unaffected_base_us],
            &row[columns.igv_us],
            &row[columns.total_us],
        )
    };
    Ok(SalesDetail {
        month: month.to_owned(),
        document_type: row[columns.document_type].clone(),
        series: row[columns.series].clone(),
        number: row[columns.number].clone(),
        date: row[columns.document_date].clone(),
        taxable_base: normalized_amount(taxable_base, "taxable base")?,
        unaffected_base: normalized_amount(unaffected_base, "unaffected base")?,
        igv: normalized_amount(igv, "IGV")?,
        total: normalized_amount(total, "total amount")?,
    })
}

fn normalized_amount(value: &str, label: &str) -> Result<String, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(String::new());
    }
    Ok(money(
        cents(value).map_err(|error| format!("{label}: {error}"))?,
    ))
}

fn criteria_row(year: &str, mode: &str, foreign_filter: &str) -> Vec<String> {
    let mut row = blank_row("criteria", year, mode);
    row[4] = "12".to_owned();
    row[5] = foreign_filter.to_owned();
    row
}

fn summary_row(
    year: &str,
    mode: &str,
    foreign_filter: &str,
    summary: &CustomerSummary,
) -> Vec<String> {
    let mut row = blank_row("customer_total", year, mode);
    row[4] = "12".to_owned();
    row[5] = foreign_filter.to_owned();
    row[6] = summary.currency.clone();
    row[7] = summary.grouping.clone();
    row[8] = summary.annex_type.clone();
    row[9] = summary.code.clone();
    row[10] = summary.ruc.clone();
    row[11] = summary.name.clone();
    row[12] = if summary.identity_conflict { "S" } else { "N" }.to_owned();
    row[13] = summary.document_count.to_string();
    row[19] = summary.amounts.taxable_base.display();
    row[20] = summary.amounts.unaffected_base.display();
    row[21] = summary.amounts.igv.display();
    row[22] = summary.amounts.total.display();
    row
}

fn detail_row(
    year: &str,
    mode: &str,
    foreign_filter: &str,
    summary: &CustomerSummary,
    detail: SalesDetail,
) -> Vec<String> {
    let mut row = blank_row("detail", year, mode);
    row[4] = "12".to_owned();
    row[5] = foreign_filter.to_owned();
    row[6] = summary.currency.clone();
    row[7] = summary.grouping.clone();
    row[8] = summary.annex_type.clone();
    row[9] = summary.code.clone();
    row[10] = summary.ruc.clone();
    row[11] = summary.name.clone();
    row[12] = if summary.identity_conflict { "S" } else { "N" }.to_owned();
    row[13] = "1".to_owned();
    row[14] = detail.month;
    row[15] = detail.document_type;
    row[16] = detail.series;
    row[17] = detail.number;
    row[18] = detail.date;
    row[19] = detail.taxable_base;
    row[20] = detail.unaffected_base;
    row[21] = detail.igv;
    row[22] = detail.total;
    row
}

fn blank_row(record_type: &str, year: &str, mode: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = year.to_owned();
    row[3] = mode.to_owned();
    row
}
