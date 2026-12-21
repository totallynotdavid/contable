use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes::conversion::convert_amount, ctregc22, pdb, tipo_cambio},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

pub const PDB_IMPORT_HEADERS: [&str; 30] = [
    "purchase_type",
    "voucher_type",
    "issue_date",
    "series",
    "document_number",
    "person_type",
    "identity_document_type",
    "identity_document_number",
    "legal_name",
    "paternal_surname",
    "maternal_surname",
    "given_name_1",
    "given_name_2",
    "currency_code",
    "destination_code",
    "destination_number",
    "taxable_base",
    "isc_amount",
    "igv_amount",
    "other_amount",
    "detraction_indicator",
    "detraction_rate_code",
    "detraction_certificate",
    "retention_indicator",
    "reference_voucher_type",
    "reference_series",
    "reference_document_number",
    "reference_date",
    "reference_taxable_base",
    "reference_igv_amount",
];

const HEADERS: [&str; 34] = [
    "record_type",
    "parity",
    "period",
    "company_ruc",
    "pdb_filename",
    "provider",
    "provider_name",
    "ruc",
    "person_type",
    "identity_document_type",
    "identity_document_number",
    "currency",
    "pdb_destination",
    "external_purchase",
    "document_type",
    "sunat_document_type",
    "document_number",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "taxable_base",
    "unaffected_base",
    "igv_amount",
    "isc_amount",
    "perception_amount",
    "total_amount",
    "document_count",
    "PJSR",
    "PNSN",
    "PNSDOC",
    "identity_status",
    "review_status",
    "other_taxes_amount",
];

const PROVIDER: usize = 10;
const RUC: usize = 11;
const PROVIDER_NAME: usize = 12;
const PURCHASE_CURRENCY: usize = 9;
const DOCUMENT_TYPE: usize = 13;
const DOCUMENT_NUMBER: usize = 14;
const DOCUMENT_DATE: usize = 15;
const TAXABLE_BASE: usize = 17;
const UNAFFECTED_BASE: usize = 18;
const IGV_AMOUNT: usize = 20;
const ISC_AMOUNT: usize = 21;
const PERCEPTION_AMOUNT: usize = 22;
const TOTAL_AMOUNT: usize = 23;
const EXTERNAL_PURCHASE: usize = 29;
const PDB_DESTINATION: usize = 31;

const PERIOD: usize = 2;
const COMPANY_RUC: usize = 3;
const FILENAME: usize = 4;
const OUT_PROVIDER: usize = 5;
const OUT_PROVIDER_NAME: usize = 6;
const OUT_RUC: usize = 7;
const PERSON_TYPE: usize = 8;
const ID_TYPE: usize = 9;
const ID_NUMBER: usize = 10;
const OUT_CURRENCY: usize = 11;
const OUT_DESTINATION: usize = 12;
const OUT_EXTERNAL: usize = 13;
const OUT_DOCUMENT_TYPE: usize = 14;
const SUNAT_DOCUMENT_TYPE: usize = 15;
const OUT_DOCUMENT_NUMBER: usize = 16;
const OUT_DOCUMENT_DATE: usize = 17;
const OUT_VOUCHER_DATE: usize = 18;
const OUT_SUBJOURNAL: usize = 19;
const OUT_VOUCHER: usize = 20;
const OUT_TAXABLE_BASE: usize = 21;
const OUT_UNAFFECTED_BASE: usize = 22;
const OUT_IGV: usize = 23;
const OUT_ISC: usize = 24;
const OUT_PERCEPTION: usize = 25;
const OUT_TOTAL: usize = 26;
const DOCUMENT_COUNT: usize = 27;
const PJSR: usize = 28;
const PNSN: usize = 29;
const PNSDOC: usize = 30;
const IDENTITY_STATUS: usize = 31;
const REVIEW_STATUS: usize = 32;
const OUT_OTHER_TAXES: usize = 33;

pub fn plantilla_pdb(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(PDB_IMPORT_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn exportar_pdb(
    input_path: &Path,
    period: &str,
    company_ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    pdb::validar_seleccion(period, company_ruc)?;
    if !output_dir.is_dir() {
        return Err(format!("output directory does not exist: {}", output_dir.display()).into());
    }

    let mut reader = csv::Reader::from_path(input_path)?;
    if reader
        .headers()?
        .iter()
        .ne(PDB_IMPORT_HEADERS.iter().copied())
    {
        return Err("input must use the CTPDB01 PDB import CSV schema".into());
    }

    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != PDB_IMPORT_HEADERS.len() {
            return Err(
                format!("PDB import row {row_number} has the wrong number of fields").into(),
            );
        }
        let row = record.iter().map(str::to_owned).collect::<Vec<_>>();
        for (field_index, value) in row.iter().enumerate() {
            if value.contains('|')
                || value.chars().any(char::is_control)
                || value
                    .chars()
                    .any(|character| matches!(character, '\u{2028}' | '\u{2029}'))
            {
                return Err(format!(
                    "PDB import row {row_number} field {} contains a record separator",
                    PDB_IMPORT_HEADERS[field_index]
                )
                .into());
            }
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("PDB import CSV must contain at least one purchase row".into());
    }

    let path = output_dir.join(pdb::nombre_archivo("C", company_ruc, period));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    let write_result = (|| -> Result<(), Box<dyn Error>> {
        for row in &rows {
            for (index, field) in row.iter().enumerate() {
                if index > 0 {
                    file.write_all(b"|")?;
                }
                file.write_all(field.as_bytes())?;
            }
            file.write_all(b"|\r\n")?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        drop(file);
        return match fs::remove_file(&path) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{error}; failed to remove partial output {}: {cleanup_error}",
                path.display()
            )
            .into()),
        };
    }
    writeln!(out, "{}", path.display())?;
    Ok(())
}

const SOLES_HEADERS: [&str; 40] = [
    "record_type",
    "parity",
    "period",
    "company_ruc",
    "pdb_filename",
    "provider",
    "provider_name",
    "ruc",
    "currency",
    "pdb_destination",
    "external_purchase",
    "sunat_document_type",
    "document_number",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "rate_date",
    "rate_selection",
    "rate",
    "source_taxable_base",
    "source_unaffected_base",
    "source_igv_amount",
    "source_isc_amount",
    "source_perception_amount",
    "source_other_taxes_amount",
    "source_total_amount",
    "soles_taxable_base",
    "soles_unaffected_base",
    "soles_igv_amount",
    "soles_isc_amount",
    "soles_perception_amount",
    "soles_other_taxes_amount",
    "soles_total_amount",
    "document_count",
    "PJSR",
    "PNSN",
    "PNSDOC",
    "identity_status",
    "review_status",
];

const SOLES_PERIOD: usize = 2;
const SOLES_COMPANY_RUC: usize = 3;
const SOLES_FILENAME: usize = 4;
const SOLES_PROVIDER: usize = 5;
const SOLES_PROVIDER_NAME: usize = 6;
const SOLES_RUC: usize = 7;
const SOLES_CURRENCY: usize = 8;
const SOLES_DESTINATION: usize = 9;
const SOLES_EXTERNAL: usize = 10;
const SOLES_SUNAT_TYPE: usize = 11;
const SOLES_DOCUMENT_NUMBER: usize = 12;
const SOLES_DOCUMENT_DATE: usize = 13;
const SOLES_VOUCHER_DATE: usize = 14;
const SOLES_SUBJOURNAL: usize = 15;
const SOLES_VOUCHER: usize = 16;
const SOLES_RATE_DATE: usize = 17;
const SOLES_RATE_SELECTION: usize = 18;
const SOLES_RATE: usize = 19;
const SOLES_SOURCE_AMOUNTS: [usize; 7] = [20, 21, 22, 23, 24, 25, 26];
const SOLES_AMOUNTS: [usize; 7] = [27, 28, 29, 30, 31, 32, 33];
const SOLES_DOCUMENT_COUNT: usize = 34;
const SOLES_PJSR: usize = 35;
const SOLES_PNSN: usize = 36;
const SOLES_PNSDOC: usize = 37;
const SOLES_IDENTITY_STATUS: usize = 38;
const SOLES_REVIEW_STATUS: usize = 39;

type GroupKey = (String, String, String, String);
type SolesGroupKey = (String, String, String);

#[derive(Clone, Copy)]
enum View<'a> {
    All,
    Alphabetical,
    Search(&'a str),
    Consistency,
}

#[derive(Default)]
struct Totals {
    documents: u64,
    taxable_base: i128,
    unaffected_base: i128,
    igv: i128,
    isc: i128,
    perception: i128,
    other_taxes: i128,
    total: i128,
}

impl Totals {
    fn add(&mut self, row: &[String]) -> Result<(), Box<dyn Error>> {
        self.documents = self
            .documents
            .checked_add(1)
            .ok_or("PDB purchase document count overflows")?;
        self.taxable_base = add_amount(self.taxable_base, &row[TAXABLE_BASE], "taxable_base")?;
        self.unaffected_base = add_amount(
            self.unaffected_base,
            &row[UNAFFECTED_BASE],
            "unaffected_base",
        )?;
        self.igv = add_amount(self.igv, &row[IGV_AMOUNT], "igv_amount")?;
        self.isc = add_amount(self.isc, &row[ISC_AMOUNT], "isc_amount")?;
        self.perception = add_amount(
            self.perception,
            &row[PERCEPTION_AMOUNT],
            "perception_amount",
        )?;
        self.other_taxes = self
            .other_taxes
            .checked_add(optional_cents(&row[ctregc22::OTHER_TAXES_AMOUNT])?)
            .ok_or("other_taxes_amount total overflows")?;
        self.total = add_amount(self.total, &row[TOTAL_AMOUNT], "total_amount")?;
        Ok(())
    }
}

struct SupplierGroup {
    provider: String,
    provider_name: String,
    ruc: String,
    person_type: String,
    identity_document_type: String,
    identity_document_number: String,
    currency: String,
    pdb_destination: String,
    external_purchase: String,
    pjsr: String,
    pnsn: String,
    pnsdoc: String,
    identity_status: String,
    review_status: String,
    totals: Totals,
}

pub fn emitir(
    purchases_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        purchases_path,
        annexes_path,
        table_general_path,
        period,
        company_ruc,
        View::All,
        out,
    )
}

pub fn ordenar(
    purchases_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        purchases_path,
        annexes_path,
        table_general_path,
        period,
        company_ruc,
        View::Alphabetical,
        out,
    )
}

pub fn consistencia(
    purchases_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        purchases_path,
        annexes_path,
        table_general_path,
        period,
        company_ruc,
        View::Consistency,
        out,
    )
}

pub fn buscar(
    purchases_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    period: &str,
    company_ruc: &str,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let query = query.trim();
    if query.is_empty() {
        return Err("supplier RUC or identity document must not be empty".into());
    }
    emitir_vista(
        purchases_path,
        annexes_path,
        table_general_path,
        period,
        company_ruc,
        View::Search(query),
        out,
    )
}

pub fn convertir_soles(
    rates_path: &Path,
    review_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(review_path)?;
    if reader.headers()?.iter().ne(HEADERS.iter().copied()) {
        return Err("input must use the CTPDB01 review CSV schema".into());
    }

    let mut summaries = BTreeMap::<SolesGroupKey, SolesGroup>::new();
    let mut details = Vec::new();
    let mut criteria = None;
    let mut resolved_rates = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != HEADERS.len() {
            return Err(format!("review row {row_number} has the wrong number of fields").into());
        }
        let source = record.iter().map(str::to_owned).collect::<Vec<_>>();
        match source[0].as_str() {
            "criteria" => {
                if criteria.replace(source.clone()).is_some() {
                    return Err("review CSV must contain one criteria row".into());
                }
            }
            "detail" | "excluded_detail" | "unclassified_detail" => {
                let row =
                    convertir_detalle_soles(&source, rates_path, row_number, &mut resolved_rates)?;
                if row[0] == "detail" {
                    acumular_resumen_soles(&mut summaries, &row)?;
                }
                details.push(row);
            }
            record_type => {
                return Err(format!(
                    "review row {row_number}: unsupported record type {record_type}"
                )
                .into());
            }
        }
    }

    let criteria = criteria.ok_or("review CSV must contain one criteria row")?;
    if criteria[1] != "partial" || details.is_empty() {
        return Err("review CSV must contain document detail rows".into());
    }
    pdb::validar_seleccion(&criteria[PERIOD], &criteria[COMPANY_RUC])?;
    if details.iter().any(|row| {
        row[SOLES_PERIOD] != criteria[PERIOD] || row[SOLES_COMPANY_RUC] != criteria[COMPANY_RUC]
    }) {
        return Err("review detail rows must match the criteria period and company RUC".into());
    }
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(SOLES_HEADERS)?;
    let mut criteria_row = vec![String::new(); SOLES_HEADERS.len()];
    criteria_row[0] = "criteria".into();
    criteria_row[1] = "partial".into();
    criteria_row[SOLES_PERIOD] = criteria[PERIOD].clone();
    criteria_row[SOLES_COMPANY_RUC] = criteria[COMPANY_RUC].clone();
    criteria_row[SOLES_FILENAME] = criteria[FILENAME].clone();
    criteria_row[SOLES_RATE_SELECTION] = "document_date/sell".into();
    criteria_row[SOLES_REVIEW_STATUS] =
        "USD uses the document-date sell rate from RATES.csv; legacy parity is unverified".into();
    writer.write_record(criteria_row)?;
    for mut group in summaries.into_values() {
        for (index, amount_column) in SOLES_AMOUNTS.iter().enumerate() {
            group.row[*amount_column] = money(group.totals[index]);
        }
        group.row[SOLES_DOCUMENT_COUNT] = group.documents.to_string();
        writer.write_record(group.row)?;
    }
    for detail in details {
        writer.write_record(detail)?;
    }
    writer.flush()?;
    Ok(())
}

fn convertir_detalle_soles(
    source: &[String],
    rates_path: &Path,
    row_number: usize,
    resolved_rates: &mut BTreeMap<String, (String, i128)>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let currency = source[OUT_CURRENCY].as_str();
    let (rate_date, rate_selection, rate_text, rate) = match currency {
        "MN" => (
            String::new(),
            "identity",
            "1".to_owned(),
            tipo_cambio::RATE_SCALE,
        ),
        "US" => {
            let date = source[OUT_DOCUMENT_DATE].as_str();
            let (value, units) = if let Some(rate) = resolved_rates.get(date) {
                rate.clone()
            } else {
                let value = tipo_cambio::resolver_tasa(rates_path, date, "US", "sell")
                    .map_err(|error| {
                        format!(
                            "review row {row_number}: no sale rate for document date {date}: {error}"
                        )
                    })?;
                let units = tipo_cambio::rate_units(&value)?;
                resolved_rates.insert(date.to_owned(), (value.clone(), units));
                (value, units)
            };
            (date.to_owned(), "sell", value, units)
        }
        _ => {
            return Err(format!("review row {row_number}: currency must be MN or US").into());
        }
    };
    let mut row = vec![String::new(); SOLES_HEADERS.len()];
    row[0] = source[0].clone();
    row[1] = "partial".into();
    for (input, output) in [
        (PERIOD, SOLES_PERIOD),
        (COMPANY_RUC, SOLES_COMPANY_RUC),
        (FILENAME, SOLES_FILENAME),
        (OUT_PROVIDER, SOLES_PROVIDER),
        (OUT_PROVIDER_NAME, SOLES_PROVIDER_NAME),
        (OUT_RUC, SOLES_RUC),
        (OUT_CURRENCY, SOLES_CURRENCY),
        (OUT_DESTINATION, SOLES_DESTINATION),
        (OUT_EXTERNAL, SOLES_EXTERNAL),
        (SUNAT_DOCUMENT_TYPE, SOLES_SUNAT_TYPE),
        (OUT_DOCUMENT_NUMBER, SOLES_DOCUMENT_NUMBER),
        (OUT_DOCUMENT_DATE, SOLES_DOCUMENT_DATE),
        (OUT_VOUCHER_DATE, SOLES_VOUCHER_DATE),
        (OUT_SUBJOURNAL, SOLES_SUBJOURNAL),
        (OUT_VOUCHER, SOLES_VOUCHER),
        (PJSR, SOLES_PJSR),
        (PNSN, SOLES_PNSN),
        (PNSDOC, SOLES_PNSDOC),
        (IDENTITY_STATUS, SOLES_IDENTITY_STATUS),
        (REVIEW_STATUS, SOLES_REVIEW_STATUS),
    ] {
        row[output] = source[input].clone();
    }
    row[SOLES_RATE_DATE] = rate_date;
    row[SOLES_RATE_SELECTION] = rate_selection.into();
    row[SOLES_RATE] = rate_text;
    for (input, source_output, soles_output) in [
        (OUT_TAXABLE_BASE, SOLES_SOURCE_AMOUNTS[0], SOLES_AMOUNTS[0]),
        (
            OUT_UNAFFECTED_BASE,
            SOLES_SOURCE_AMOUNTS[1],
            SOLES_AMOUNTS[1],
        ),
        (OUT_IGV, SOLES_SOURCE_AMOUNTS[2], SOLES_AMOUNTS[2]),
        (OUT_ISC, SOLES_SOURCE_AMOUNTS[3], SOLES_AMOUNTS[3]),
        (OUT_PERCEPTION, SOLES_SOURCE_AMOUNTS[4], SOLES_AMOUNTS[4]),
        (OUT_OTHER_TAXES, SOLES_SOURCE_AMOUNTS[5], SOLES_AMOUNTS[5]),
        (OUT_TOTAL, SOLES_SOURCE_AMOUNTS[6], SOLES_AMOUNTS[6]),
    ] {
        let amount = cents(&source[input])
            .map_err(|error| format!("review row {row_number}: amount: {error}"))?;
        let converted = convert_amount(amount, rate, currency)
            .map_err(|error| format!("review row {row_number}: conversion: {error}"))?;
        row[source_output] = money(amount);
        row[soles_output] = money(converted);
    }
    Ok(row)
}

fn acumular_resumen_soles(
    summaries: &mut BTreeMap<SolesGroupKey, SolesGroup>,
    row: &[String],
) -> Result<(), Box<dyn Error>> {
    let key = (
        row[SOLES_PROVIDER].clone(),
        row[SOLES_DESTINATION].clone(),
        row[SOLES_EXTERNAL].clone(),
    );
    let group = summaries.entry(key).or_insert_with(|| {
        let mut summary = row.to_vec();
        summary[0] = "supplier_summary".into();
        summary[SOLES_CURRENCY] = "MN".into();
        for field in [
            SOLES_DOCUMENT_NUMBER,
            SOLES_DOCUMENT_DATE,
            SOLES_VOUCHER_DATE,
            SOLES_SUBJOURNAL,
            SOLES_VOUCHER,
            SOLES_RATE_DATE,
            SOLES_RATE_SELECTION,
            SOLES_RATE,
        ]
        .into_iter()
        .chain(SOLES_SOURCE_AMOUNTS)
        .chain(SOLES_AMOUNTS)
        {
            summary[field].clear();
        }
        SolesGroup {
            row: summary,
            totals: [0; 7],
            documents: 0,
        }
    });
    for (index, amount_column) in SOLES_AMOUNTS.iter().enumerate() {
        group.totals[index] = group.totals[index]
            .checked_add(cents(&row[*amount_column])?)
            .ok_or("PDB soles total overflows")?;
    }
    group.documents = group
        .documents
        .checked_add(1)
        .ok_or("PDB soles document count overflows")?;
    for column in [SOLES_PJSR, SOLES_PNSN, SOLES_PNSDOC] {
        if row[column] == "S" {
            group.row[column] = "S".into();
        }
    }
    if row[SOLES_REVIEW_STATUS] == "review" {
        group.row[SOLES_REVIEW_STATUS] = "review".into();
    }
    Ok(())
}

struct SolesGroup {
    row: Vec<String>,
    totals: [i128; 7],
    documents: u64,
}

fn emitir_vista(
    purchases_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    period: &str,
    company_ruc: &str,
    view: View<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    pdb::validar_seleccion(period, company_ruc)?;
    let archive = ctregc22::leer(purchases_path)?;
    let identities = anexos::load_pdb_identities(&fs::read(annexes_path)?)?;
    let document_types = pdb::leer_tipos_sunat(table_general_path)?;
    let filename = pdb::nombre_archivo("C", company_ruc, period);

    let mut groups = BTreeMap::<GroupKey, SupplierGroup>::new();
    let mut details = Vec::new();
    for (index, row) in archive.rows.iter().enumerate() {
        if row[ctregc22::MONTH] != period {
            continue;
        }
        let row_number = index + 2;
        let provider = row[PROVIDER].trim();
        if provider.is_empty() {
            return Err(format!("purchase archive row {row_number}: provider is required").into());
        }
        if !matches!(row[EXTERNAL_PURCHASE].as_str(), "S" | "N") {
            return Err(format!(
                "purchase archive row {row_number}: external_purchase must be S or N"
            )
            .into());
        }

        let sunat_type = document_types
            .get(&row[DOCUMENT_TYPE])
            .cloned()
            .unwrap_or_default();
        let identity = identities.get(&("P".to_owned(), provider.to_owned()));
        let person_type = identity
            .map(|value| value.person_type.trim())
            .unwrap_or_default();
        let ruc = identity
            .map(|value| value.ruc.trim())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| row[RUC].trim());
        let provider_name = identity
            .map(|value| value.name.trim())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| row[PROVIDER_NAME].trim());
        let identity_document_type = identity
            .map(|value| value.identity_document_type.trim())
            .unwrap_or_default();
        let identity_document_number = identity
            .map(|value| value.identity_document_number.trim())
            .unwrap_or_default();
        let family_names_missing = identity.map_or(true, |value| {
            value.paternal_surname.trim().is_empty() || value.maternal_surname.trim().is_empty()
        });
        let given_names_missing =
            identity.map_or(true, |value| value.given_names.trim().is_empty());
        let pjsr = if person_type == "J" && ruc.is_empty() {
            "S"
        } else {
            ""
        };
        let pnsn = if person_type == "N" && (family_names_missing || given_names_missing) {
            "S"
        } else {
            ""
        };
        let identity_document_missing =
            identity_document_type.is_empty() || identity_document_number.is_empty();
        let pnsdoc = if person_type == "N" && ruc.is_empty() && identity_document_missing {
            "S"
        } else {
            ""
        };
        let identity_status = if identity.is_none() || person_type.is_empty() {
            "missing-person-data"
        } else {
            "available"
        };
        let destination = row[PDB_DESTINATION].trim();
        let review_status = if sunat_type.is_empty()
            || destination.is_empty()
            || row[PURCHASE_CURRENCY] == "US"
            || identity_status != "available"
            || pjsr == "S"
            || pnsn == "S"
            || pnsdoc == "S"
        {
            "review"
        } else {
            "ready-for-review"
        };

        let record_type = if sunat_type == "02" {
            "excluded_detail"
        } else if sunat_type.is_empty() {
            "unclassified_detail"
        } else {
            "detail"
        };
        let mut detail = blank_row();
        set_common(
            &mut detail,
            period,
            company_ruc,
            &filename,
            provider,
            provider_name,
            ruc,
            person_type,
            identity_document_type,
            identity_document_number,
            &row[PURCHASE_CURRENCY],
            destination,
            &row[EXTERNAL_PURCHASE],
            &row[DOCUMENT_TYPE],
            &sunat_type,
            pjsr,
            pnsn,
            pnsdoc,
            identity_status,
            review_status,
        );
        detail[0] = record_type.into();
        detail[OUT_DOCUMENT_NUMBER] = row[DOCUMENT_NUMBER].clone();
        detail[OUT_DOCUMENT_DATE] = row[DOCUMENT_DATE].clone();
        detail[OUT_VOUCHER_DATE] = row[ctregc22::VOUCHER_DATE].clone();
        detail[OUT_SUBJOURNAL] = row[ctregc22::SUBJOURNAL].clone();
        detail[OUT_VOUCHER] = row[ctregc22::VOUCHER].clone();
        for (input, output, name) in [
            (ctregc22::TAXABLE_BASE, OUT_TAXABLE_BASE, "taxable_base"),
            (
                ctregc22::UNAFFECTED_BASE,
                OUT_UNAFFECTED_BASE,
                "unaffected_base",
            ),
            (ctregc22::IGV_AMOUNT, OUT_IGV, "igv_amount"),
            (ctregc22::ISC_AMOUNT, OUT_ISC, "isc_amount"),
            (
                ctregc22::PERCEPTION_AMOUNT,
                OUT_PERCEPTION,
                "perception_amount",
            ),
            (ctregc22::TOTAL_AMOUNT, OUT_TOTAL, "total_amount"),
        ] {
            let value = cents(&row[input])
                .map_err(|error| format!("purchase archive row {row_number}: {name}: {error}"))?;
            detail[output] = money(value);
        }
        detail[OUT_OTHER_TAXES] = money(optional_cents(&row[ctregc22::OTHER_TAXES_AMOUNT])?);
        if sunat_type != "02" && !sunat_type.is_empty() {
            let key = (
                provider.to_owned(),
                row[PURCHASE_CURRENCY].clone(),
                destination.to_owned(),
                row[EXTERNAL_PURCHASE].clone(),
            );
            let group = groups.entry(key).or_insert_with(|| SupplierGroup {
                provider: provider.to_owned(),
                provider_name: provider_name.to_owned(),
                ruc: ruc.to_owned(),
                person_type: person_type.to_owned(),
                identity_document_type: identity_document_type.to_owned(),
                identity_document_number: identity_document_number.to_owned(),
                currency: row[PURCHASE_CURRENCY].clone(),
                pdb_destination: destination.to_owned(),
                external_purchase: row[EXTERNAL_PURCHASE].clone(),
                pjsr: pjsr.to_owned(),
                pnsn: pnsn.to_owned(),
                pnsdoc: pnsdoc.to_owned(),
                identity_status: identity_status.to_owned(),
                review_status: review_status.to_owned(),
                totals: Totals::default(),
            });
            group.totals.add(&row)?;
            if review_status == "review" {
                group.review_status = "review".into();
            }
        }
        details.push(detail);
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    let mut criteria = blank_row();
    criteria[0] = "criteria".into();
    criteria[1] = "partial".into();
    criteria[PERIOD] = period.into();
    criteria[COMPANY_RUC] = company_ruc.into();
    criteria[FILENAME] = filename.clone();
    criteria[REVIEW_STATUS] = if matches!(view, View::Consistency) {
        "annex-consistency-only"
    } else {
        "PDB text layout and soles conversion are not emitted"
    }
    .into();
    writer.write_record(criteria)?;

    let mut summaries = Vec::new();
    for group in groups.into_values() {
        let mut row = blank_row();
        row[0] = "supplier_summary".into();
        row[1] = "partial".into();
        set_common(
            &mut row,
            period,
            company_ruc,
            &filename,
            &group.provider,
            &group.provider_name,
            &group.ruc,
            &group.person_type,
            &group.identity_document_type,
            &group.identity_document_number,
            &group.currency,
            &group.pdb_destination,
            &group.external_purchase,
            "",
            "",
            &group.pjsr,
            &group.pnsn,
            &group.pnsdoc,
            &group.identity_status,
            &group.review_status,
        );
        row[OUT_TAXABLE_BASE] = money(group.totals.taxable_base);
        row[OUT_UNAFFECTED_BASE] = money(group.totals.unaffected_base);
        row[OUT_IGV] = money(group.totals.igv);
        row[OUT_ISC] = money(group.totals.isc);
        row[OUT_PERCEPTION] = money(group.totals.perception);
        row[OUT_TOTAL] = money(group.totals.total);
        row[OUT_OTHER_TAXES] = money(group.totals.other_taxes);
        row[DOCUMENT_COUNT] = group.totals.documents.to_string();
        summaries.push(row);
    }

    if matches!(view, View::Consistency) {
        let mut records = BTreeMap::new();
        for summary in summaries {
            if !has_annex_gap(&summary) {
                continue;
            }
            records
                .entry(summary[OUT_PROVIDER].clone())
                .or_insert_with(|| consistency_row(&summary));
        }
        summaries = records.into_values().collect();
        details.clear();
    } else if let View::Search(query) = view {
        let providers = details
            .iter()
            .filter(|row| row[OUT_RUC].trim() == query || row[ID_NUMBER].trim() == query)
            .map(|row| row[OUT_PROVIDER].clone())
            .collect::<BTreeSet<_>>();
        summaries.retain(|row| providers.contains(&row[OUT_PROVIDER]));
        details.retain(|row| providers.contains(&row[OUT_PROVIDER]));
    }

    if matches!(view, View::Alphabetical) {
        ordenar_por_nombre(&mut summaries);
        ordenar_por_nombre(&mut details);
    } else {
        summaries.sort_by(|left, right| left[OUT_PROVIDER].cmp(&right[OUT_PROVIDER]));
        details.sort_by(|left, right| {
            (
                &left[OUT_PROVIDER],
                &left[OUT_VOUCHER_DATE],
                &left[OUT_DOCUMENT_TYPE],
                &left[OUT_DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[OUT_PROVIDER],
                    &right[OUT_VOUCHER_DATE],
                    &right[OUT_DOCUMENT_TYPE],
                    &right[OUT_DOCUMENT_NUMBER],
                ))
        });
    }
    for summary in summaries {
        writer.write_record(summary)?;
    }
    for detail in details {
        writer.write_record(detail)?;
    }
    writer.flush()?;
    Ok(())
}

fn ordenar_por_nombre(rows: &mut [Vec<String>]) {
    rows.sort_by_cached_key(|row| {
        (
            pdb::clave_alfabetica(&row[OUT_PROVIDER_NAME]),
            row[OUT_PROVIDER].clone(),
            row[OUT_VOUCHER_DATE].clone(),
            row[OUT_DOCUMENT_TYPE].clone(),
            row[OUT_DOCUMENT_NUMBER].clone(),
        )
    });
}

fn has_annex_gap(row: &[String]) -> bool {
    row[PJSR] == "S"
        || row[PNSN] == "S"
        || row[PNSDOC] == "S"
        || row[IDENTITY_STATUS] != "available"
}

fn consistency_row(source: &[String]) -> Vec<String> {
    let mut row = blank_row();
    row[0] = "consistency".into();
    row[1] = "partial".into();
    for index in [
        PERIOD,
        COMPANY_RUC,
        FILENAME,
        OUT_PROVIDER,
        OUT_PROVIDER_NAME,
        OUT_RUC,
        PERSON_TYPE,
        ID_TYPE,
        ID_NUMBER,
        PJSR,
        PNSN,
        PNSDOC,
        IDENTITY_STATUS,
        REVIEW_STATUS,
    ] {
        row[index] = source[index].clone();
    }
    row
}

fn set_common(
    row: &mut [String],
    period: &str,
    company_ruc: &str,
    filename: &str,
    provider: &str,
    provider_name: &str,
    ruc: &str,
    person_type: &str,
    identity_document_type: &str,
    identity_document_number: &str,
    currency: &str,
    destination: &str,
    external_purchase: &str,
    document_type: &str,
    sunat_document_type: &str,
    pjsr: &str,
    pnsn: &str,
    pnsdoc: &str,
    identity_status: &str,
    review_status: &str,
) {
    row[1] = "partial".into();
    row[PERIOD] = period.into();
    row[COMPANY_RUC] = company_ruc.into();
    row[FILENAME] = filename.into();
    row[OUT_PROVIDER] = provider.into();
    row[OUT_PROVIDER_NAME] = provider_name.into();
    row[OUT_RUC] = ruc.into();
    row[PERSON_TYPE] = person_type.into();
    row[ID_TYPE] = identity_document_type.into();
    row[ID_NUMBER] = identity_document_number.into();
    row[OUT_CURRENCY] = currency.into();
    row[OUT_DESTINATION] = destination.into();
    row[OUT_EXTERNAL] = external_purchase.into();
    row[OUT_DOCUMENT_TYPE] = document_type.into();
    row[SUNAT_DOCUMENT_TYPE] = sunat_document_type.into();
    row[PJSR] = pjsr.into();
    row[PNSN] = pnsn.into();
    row[PNSDOC] = pnsdoc.into();
    row[IDENTITY_STATUS] = identity_status.into();
    row[REVIEW_STATUS] = review_status.into();
}

fn blank_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}

fn add_amount(total: i128, value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    total
        .checked_add(cents(value).map_err(|error| format!("{label}: {error}"))?)
        .ok_or_else(|| format!("{label} total overflows").into())
}

fn optional_cents(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| error.into())
    }
}
