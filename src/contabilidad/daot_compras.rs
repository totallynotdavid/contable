use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, ctregc22, ctregc23},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const HEADERS: [&str; 20] = [
    "record_type",
    "parity",
    "year",
    "mode",
    "archive_months",
    "foreign_provider_filter",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "identity_conflict",
    "purchase_count",
    "month",
    "document_type",
    "document_number",
    "document_date",
    "taxable_base",
    "unaffected_base",
    "igv",
    "total_amount",
];
const SEARCH_HEADERS: [&str; 22] = [
    "search_field",
    "search_value",
    "record_type",
    "parity",
    "year",
    "mode",
    "archive_months",
    "foreign_provider_filter",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "identity_conflict",
    "purchase_count",
    "month",
    "document_type",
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
    fn add(&mut self, row: &[String]) -> Result<(), Box<dyn Error>> {
        self.taxable_base
            .add(&row[ctregc22::TAXABLE_BASE], "taxable base")?;
        self.unaffected_base
            .add(&row[ctregc22::UNAFFECTED_BASE], "unaffected base")?;
        self.igv.add(&row[ctregc22::IGV_AMOUNT], "IGV")?;
        self.total
            .add(&row[ctregc22::TOTAL_AMOUNT], "total amount")?;
        Ok(())
    }
}

#[derive(Clone)]
struct PurchaseDetail {
    month: String,
    document_type: String,
    document_number: String,
    document_date: String,
    taxable_base: String,
    unaffected_base: String,
    igv: String,
    total: String,
}

#[derive(Default)]
struct ProviderSummary {
    currency: String,
    provider: String,
    ruc: String,
    name: String,
    identity_conflict: bool,
    purchase_count: u64,
    amounts: Amounts,
    details: Vec<PurchaseDetail>,
}

pub fn emitir_con_anexos(
    year: &str,
    mode: &str,
    archives: &[PathBuf],
    annexes_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(year, mode, archives.len())?;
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
    let mut providers = BTreeMap::<(String, String), ProviderSummary>::new();

    for (index, path) in archives.iter().enumerate() {
        let expected_month = format!("{year}-{:02}", index + 1);
        let archive = ctregc22::leer(path)?;
        for (row_index, row) in archive.rows.iter().enumerate() {
            if row[ctregc22::MONTH] != expected_month {
                return Err(format!(
                    "{} row {} belongs to {}, expected {expected_month}",
                    path.display(),
                    row_index + 2,
                    row[ctregc22::MONTH]
                )
                .into());
            }
            let document_type = row[ctregc22::DOCUMENT_TYPE].trim();
            if document_type.eq_ignore_ascii_case("RL") || document_type.eq_ignore_ascii_case("RH")
            {
                continue;
            }
            let provider = row[ctregc22::PROVIDER].clone();
            if let Some(identities) = &identities {
                let key = ("P".to_owned(), provider.clone());
                let identity = identities.get(&key).ok_or_else(|| {
                    format!(
                        "{} row {}: provider {} has no active type-P annex",
                        path.display(),
                        row_index + 2,
                        provider
                    )
                })?;
                if identity.status != "V" {
                    return Err(format!(
                        "{} row {}: provider {} does not have an active type-P annex",
                        path.display(),
                        row_index + 2,
                        provider
                    )
                    .into());
                }
                match identity.person_type.as_str() {
                    "D" => continue,
                    "J" | "N" => {}
                    value => {
                        return Err(format!(
                            "{} row {}: provider {} has unsupported person type {:?}",
                            path.display(),
                            row_index + 2,
                            provider,
                            value
                        )
                        .into());
                    }
                }
            }
            ctregc23::validar_compra(row)
                .map_err(|error| format!("{} row {}: {error}", path.display(), row_index + 2))?;

            let currency = row[ctregc22::CURRENCY].clone();
            let key = (currency.clone(), provider.clone());
            let summary = providers.entry(key).or_insert_with(|| ProviderSummary {
                currency,
                provider,
                ..ProviderSummary::default()
            });
            merge_identity(summary, &row[ctregc22::RUC], &row[ctregc22::PROVIDER_NAME]);
            summary.purchase_count = summary
                .purchase_count
                .checked_add(1)
                .ok_or("provider purchase count overflows")?;
            summary.amounts.add(row)?;
            summary.details.push(detail(row)?);
        }
    }

    let mut providers = providers.into_values().collect::<Vec<_>>();
    providers.sort_by_key(|summary| {
        (
            summary.name.to_lowercase(),
            summary.provider.clone(),
            summary.currency.clone(),
        )
    });
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(year, mode, foreign_filter))?;
    for summary in providers {
        writer.write_record(summary_row(year, mode, foreign_filter, &summary))?;
        if mode == "D" {
            let mut details = summary.details.clone();
            details.sort_by_key(|detail| {
                (
                    detail.month.clone(),
                    detail.document_date.clone(),
                    detail.document_type.clone(),
                    detail.document_number.clone(),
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

pub fn buscar(
    path: &Path,
    field: &str,
    query: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(field, "ruc" | "document_number") {
        return Err("search field must be ruc or document_number".into());
    }
    let query = query.trim();
    if query.is_empty() {
        return Err("search value must not be empty".into());
    }

    let mut reader = csv::Reader::from_path(path)?;
    if !reader.headers()?.iter().eq(HEADERS) {
        return Err(format!(
            "DAOT purchase workpaper columns must be {}",
            HEADERS.join(",")
        )
        .into());
    }

    let mut rows = Vec::<Vec<String>>::new();
    let mut criteria = None;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != HEADERS.len() {
            return Err(
                format!("workpaper row {} has the wrong number of fields", index + 2).into(),
            );
        }
        let row = record.iter().map(str::to_owned).collect::<Vec<_>>();
        match row[0].as_str() {
            "criteria" => {
                if criteria.replace(row).is_some() {
                    return Err("DAOT purchase workpaper must have exactly one criteria row".into());
                }
            }
            "supplier_total" | "detail" => {
                if row[1] != "partial" {
                    return Err(format!(
                        "workpaper row {} is missing its partial marker",
                        index + 2
                    )
                    .into());
                }
                rows.push(row);
            }
            _ => {
                return Err(
                    format!("workpaper row {} has an unknown record type", index + 2).into(),
                );
            }
        }
    }
    let criteria = criteria.ok_or("DAOT purchase workpaper is missing its criteria row")?;
    if criteria[1] != "partial" || !matches!(criteria[3].as_str(), "R" | "D") || criteria[4] != "12"
    {
        return Err("DAOT purchase criteria row is malformed".into());
    }
    if field == "document_number" && criteria[3] != "D" {
        return Err("document number search requires a detailed DAOT workpaper".into());
    }

    let mut matched = BTreeSet::<(String, String)>::new();
    for row in &rows {
        let is_match = if field == "ruc" {
            row[0] == "supplier_total" && row[8].trim() == query
        } else {
            row[0] == "detail" && row[14].trim() == query
        };
        if is_match {
            matched.insert((row[6].clone(), row[7].clone()));
        }
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(SEARCH_HEADERS)?;
    let mut criteria_result = vec![field.to_owned(), query.to_owned()];
    criteria_result.extend(criteria);
    writer.write_record(criteria_result)?;
    for row in rows {
        let key = (row[6].clone(), row[7].clone());
        let include = if field == "ruc" {
            matched.contains(&key)
        } else if row[0] == "supplier_total" {
            matched.contains(&key)
        } else {
            row[14].trim() == query && matched.contains(&key)
        };
        if include {
            let mut result = vec![field.to_owned(), query.to_owned()];
            result.extend(row);
            writer.write_record(result)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn validate_selection(year: &str, mode: &str, archive_count: usize) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be YYYY".into());
    }
    if !matches!(mode, "R" | "D") {
        return Err("mode must be R (summary) or D (detail)".into());
    }
    if archive_count != ARCHIVE_MONTHS {
        return Err("provide one purchase archive for each month, January through December".into());
    }
    Ok(())
}

fn merge_identity(summary: &mut ProviderSummary, ruc: &str, name: &str) {
    merge_field(&mut summary.ruc, ruc, &mut summary.identity_conflict);
    merge_field(&mut summary.name, name, &mut summary.identity_conflict);
}

fn merge_field(current: &mut String, incoming: &str, conflict: &mut bool) {
    if incoming.trim().is_empty() {
        return;
    }
    if current.is_empty() {
        current.push_str(incoming);
    } else if current != incoming {
        *conflict = true;
    }
}

fn detail(row: &[String]) -> Result<PurchaseDetail, Box<dyn Error>> {
    Ok(PurchaseDetail {
        month: row[ctregc22::MONTH].clone(),
        document_type: row[ctregc22::DOCUMENT_TYPE].clone(),
        document_number: row[ctregc22::DOCUMENT_NUMBER].clone(),
        document_date: row[ctregc22::DOCUMENT_DATE].clone(),
        taxable_base: normalized_amount(&row[ctregc22::TAXABLE_BASE], "taxable base")?,
        unaffected_base: normalized_amount(&row[ctregc22::UNAFFECTED_BASE], "unaffected base")?,
        igv: normalized_amount(&row[ctregc22::IGV_AMOUNT], "IGV")?,
        total: normalized_amount(&row[ctregc22::TOTAL_AMOUNT], "total amount")?,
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
    summary: &ProviderSummary,
) -> Vec<String> {
    let mut row = blank_row("supplier_total", year, mode);
    row[4] = "12".to_owned();
    row[5] = foreign_filter.to_owned();
    row[6] = summary.currency.clone();
    row[7] = summary.provider.clone();
    row[8] = summary.ruc.clone();
    row[9] = summary.name.clone();
    row[10] = if summary.identity_conflict { "S" } else { "N" }.to_owned();
    row[11] = summary.purchase_count.to_string();
    row[16] = summary.amounts.taxable_base.display();
    row[17] = summary.amounts.unaffected_base.display();
    row[18] = summary.amounts.igv.display();
    row[19] = summary.amounts.total.display();
    row
}

fn detail_row(
    year: &str,
    mode: &str,
    foreign_filter: &str,
    summary: &ProviderSummary,
    detail: PurchaseDetail,
) -> Vec<String> {
    let mut row = blank_row("detail", year, mode);
    row[4] = "12".to_owned();
    row[5] = foreign_filter.to_owned();
    row[6] = summary.currency.clone();
    row[7] = summary.provider.clone();
    row[8] = summary.ruc.clone();
    row[9] = summary.name.clone();
    row[10] = if summary.identity_conflict { "S" } else { "N" }.to_owned();
    row[11] = "1".to_owned();
    row[12] = detail.month;
    row[13] = detail.document_type;
    row[14] = detail.document_number;
    row[15] = detail.document_date;
    row[16] = detail.taxable_base;
    row[17] = detail.unaffected_base;
    row[18] = detail.igv;
    row[19] = detail.total;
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
