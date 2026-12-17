use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, ctregv12, pdb},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 46] = [
    "record_type",
    "parity",
    "period",
    "company_ruc",
    "pdb_filename",
    "customer",
    "customer_name",
    "ruc",
    "person_type",
    "identity_document_type",
    "identity_document_number",
    "document_type",
    "sunat_document_type",
    "series",
    "document_number",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "currency",
    "pdb_destination",
    "external_sale",
    "taxable_base_mn",
    "unaffected_base_mn",
    "exports_mn",
    "igv_mn",
    "isc_mn",
    "other_taxes_mn",
    "discount_mn",
    "icbper_mn",
    "total_mn",
    "taxable_base_us",
    "unaffected_base_us",
    "exports_us",
    "igv_us",
    "isc_us",
    "other_taxes_us",
    "discount_us",
    "icbper_us",
    "total_us",
    "document_count",
    "PJSR",
    "PNSN",
    "PNSDOC",
    "identity_status",
    "review_status",
];

const PERIOD: usize = 2;
const COMPANY_RUC: usize = 3;
const FILENAME: usize = 4;
const CUSTOMER: usize = 5;
const CUSTOMER_NAME: usize = 6;
const RUC: usize = 7;
const PERSON_TYPE: usize = 8;
const ID_TYPE: usize = 9;
const ID_NUMBER: usize = 10;
const DOCUMENT_TYPE: usize = 11;
const SUNAT_DOCUMENT_TYPE: usize = 12;
const SERIES: usize = 13;
const DOCUMENT_NUMBER: usize = 14;
const DOCUMENT_DATE: usize = 15;
const VOUCHER_DATE: usize = 16;
const SUBJOURNAL: usize = 17;
const VOUCHER: usize = 18;
const CURRENCY: usize = 19;
const DESTINATION: usize = 20;
const EXTERNAL_SALE: usize = 21;
const MN_AMOUNTS: [usize; 9] = [22, 23, 24, 25, 26, 27, 28, 29, 30];
const US_AMOUNTS: [usize; 9] = [31, 32, 33, 34, 35, 36, 37, 38, 39];
const DOCUMENT_COUNT: usize = 40;
const PJSR: usize = 41;
const PNSN: usize = 42;
const PNSDOC: usize = 43;
const IDENTITY_STATUS: usize = 44;
const REVIEW_STATUS: usize = 45;

const SOLES_HEADERS: [&str; 34] = [
    "record_type",
    "parity",
    "period",
    "company_ruc",
    "pdb_filename",
    "customer",
    "customer_name",
    "ruc",
    "currency_basis",
    "pdb_destination",
    "external_sale",
    "document_type",
    "sunat_document_type",
    "series",
    "document_number",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "taxable_base",
    "unaffected_base",
    "exports",
    "igv",
    "isc",
    "other_taxes",
    "discount",
    "icbper",
    "total",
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
const SOLES_CUSTOMER: usize = 5;
const SOLES_CUSTOMER_NAME: usize = 6;
const SOLES_RUC: usize = 7;
const SOLES_CURRENCY_BASIS: usize = 8;
const SOLES_DESTINATION: usize = 9;
const SOLES_EXTERNAL_SALE: usize = 10;
const SOLES_DOCUMENT_TYPE: usize = 11;
const SOLES_SUNAT_DOCUMENT_TYPE: usize = 12;
const SOLES_SERIES: usize = 13;
const SOLES_DOCUMENT_NUMBER: usize = 14;
const SOLES_DOCUMENT_DATE: usize = 15;
const SOLES_VOUCHER_DATE: usize = 16;
const SOLES_SUBJOURNAL: usize = 17;
const SOLES_VOUCHER: usize = 18;
const SOLES_AMOUNT_COLUMNS: [usize; 9] = [19, 20, 21, 22, 23, 24, 25, 26, 27];
const SOLES_DOCUMENT_COUNT: usize = 28;
const SOLES_PJSR: usize = 29;
const SOLES_PNSN: usize = 30;
const SOLES_PNSDOC: usize = 31;
const SOLES_IDENTITY_STATUS: usize = 32;
const SOLES_REVIEW_STATUS: usize = 33;

const MN_AMOUNT_FIELDS: [&str; 9] = [
    "VT_MNAFEC",
    "VT_MNINAF",
    "VT_MNEXPO",
    "VT_MNIGV",
    "VT_MNISC",
    "VT_MNOTR",
    "VT_MDESCT",
    "VT_MNICBPER",
    "VT_MNTOTAL",
];
const US_AMOUNT_FIELDS: [&str; 9] = [
    "VT_USAFEC",
    "VT_USINAF",
    "VT_USEXPO",
    "VT_USIGV",
    "VT_USISC",
    "VT_USOTR",
    "VT_UDESCT",
    "VT_USICBPER",
    "VT_USTOTAL",
];
const SUBJOURNAL_HEADERS: [&str; 5] = [
    "subjournal",
    "igv_rate",
    "register_column",
    "pdb_destination",
    "external_sale",
];

type GroupKey = (String, String, String, String);

#[derive(Clone, Copy)]
enum View<'a> {
    All,
    Alphabetical,
    Search(&'a str),
    Consistency,
}

struct Columns {
    voucher_date: usize,
    document_date: usize,
    subjournal: usize,
    voucher: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    currency: usize,
    annex: usize,
    annex_type: usize,
    name: usize,
    ruc: usize,
    mn: [usize; 9],
    us: [usize; 9],
}

impl Columns {
    fn load() -> Result<Self, Box<dyn Error>> {
        let index = |name: &str| {
            ctregv12::indice(name).ok_or_else(|| format!("sales register is missing {name}"))
        };
        let indexes = |names: &[&str; 9]| -> Result<[usize; 9], Box<dyn Error>> {
            let mut values = [0; 9];
            for (position, name) in names.iter().enumerate() {
                values[position] = index(name)?;
            }
            Ok(values)
        };
        Ok(Self {
            voucher_date: index("VT_FECCOM")?,
            document_date: index("VT_FECDOC")?,
            subjournal: index("VT_SUBDIA")?,
            voucher: index("VT_COMPRO")?,
            document_type: index("VT_TIPDOC")?,
            series: index("VT_SERDOC")?,
            document_number: index("VT_NUMDOC")?,
            currency: index("VT_CODMON")?,
            annex: index("VT_CODANE")?,
            annex_type: index("VT_VANEXO")?,
            name: index("VT_NOMBRE")?,
            ruc: index("VT_RUC")?,
            mn: indexes(&MN_AMOUNT_FIELDS)?,
            us: indexes(&US_AMOUNT_FIELDS)?,
        })
    }
}

#[derive(Default)]
struct CurrencyTotals {
    values: [i128; 9],
}

impl CurrencyTotals {
    fn from_row(
        row: &[String],
        indexes: &[usize; 9],
        row_number: usize,
        currency: &str,
    ) -> Result<Self, Box<dyn Error>> {
        let mut totals = Self::default();
        for (position, index) in indexes.iter().enumerate() {
            totals.values[position] = amount(&row[*index], row_number, currency)?;
        }
        Ok(totals)
    }

    fn add(&mut self, other: &Self, currency: &str) -> Result<(), Box<dyn Error>> {
        for (position, value) in other.values.iter().enumerate() {
            self.values[position] = self.values[position]
                .checked_add(*value)
                .ok_or_else(|| format!("PDB Ventas {currency} amount total overflows"))?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Totals {
    documents: u64,
    mn: CurrencyTotals,
    us: CurrencyTotals,
}

impl Totals {
    fn add(&mut self, mn: &CurrencyTotals, us: &CurrencyTotals) -> Result<(), Box<dyn Error>> {
        self.documents = self
            .documents
            .checked_add(1)
            .ok_or("PDB Ventas document count overflows")?;
        self.mn.add(mn, "MN")?;
        self.us.add(us, "US")?;
        Ok(())
    }
}

#[derive(Clone)]
struct Customer {
    code: String,
    name: String,
    ruc: String,
    person_type: String,
    identity_document_type: String,
    identity_document_number: String,
    pjsr: String,
    pnsn: String,
    pnsdoc: String,
    identity_status: String,
}

struct Subjournal {
    destination: String,
    external_sale: String,
}

struct CustomerGroup {
    customer: Customer,
    destination: String,
    external_sale: String,
    review_status: String,
    totals: Totals,
}

struct OutputContext<'a> {
    period: &'a str,
    company_ruc: &'a str,
    filename: &'a str,
}

pub fn emitir(
    sales_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    subjournals_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        sales_path,
        annexes_path,
        table_general_path,
        subjournals_path,
        period,
        company_ruc,
        View::All,
        out,
    )
}

pub fn ordenar(
    sales_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    subjournals_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        sales_path,
        annexes_path,
        table_general_path,
        subjournals_path,
        period,
        company_ruc,
        View::Alphabetical,
        out,
    )
}

pub fn consistencia(
    sales_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    subjournals_path: &Path,
    period: &str,
    company_ruc: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_vista(
        sales_path,
        annexes_path,
        table_general_path,
        subjournals_path,
        period,
        company_ruc,
        View::Consistency,
        out,
    )
}

pub fn buscar(
    sales_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    subjournals_path: &Path,
    period: &str,
    company_ruc: &str,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let query = query.trim();
    if query.is_empty() {
        return Err("customer RUC or identity document must not be empty".into());
    }
    emitir_vista(
        sales_path,
        annexes_path,
        table_general_path,
        subjournals_path,
        period,
        company_ruc,
        View::Search(query),
        out,
    )
}

pub fn emitir_soles(review_path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(review_path)?;
    if reader.headers()?.iter().ne(HEADERS.iter().copied()) {
        return Err("input must use the CTPDB02 review CSV schema".into());
    }

    let mut criteria = None;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != HEADERS.len() {
            return Err(format!("review row {row_number} has the wrong number of fields").into());
        }
        let source = record.iter().map(str::to_owned).collect::<Vec<_>>();
        let mut row = vec![String::new(); SOLES_HEADERS.len()];
        match source[0].as_str() {
            "criteria" => {
                if criteria.replace(source.clone()).is_some() {
                    return Err("review CSV must contain one criteria row".into());
                }
                row[0] = "criteria".into();
                row[1] = "partial".into();
                row[SOLES_PERIOD] = source[PERIOD].clone();
                row[SOLES_COMPANY_RUC] = source[COMPANY_RUC].clone();
                row[SOLES_FILENAME] = source[FILENAME].clone();
                row[SOLES_CURRENCY_BASIS] = "MN".into();
                row[SOLES_REVIEW_STATUS] =
                    "selects stored MN amounts; official PDB text and legacy field parity remain open"
                        .into();
            }
            "customer_summary"
            | "detail"
            | "excluded_zero_total"
            | "unclassified_detail"
            | "consistency" => {
                row[0] = source[0].clone();
                row[1] = "partial".into();
                for (input, output) in [
                    (PERIOD, SOLES_PERIOD),
                    (COMPANY_RUC, SOLES_COMPANY_RUC),
                    (FILENAME, SOLES_FILENAME),
                    (CUSTOMER, SOLES_CUSTOMER),
                    (CUSTOMER_NAME, SOLES_CUSTOMER_NAME),
                    (RUC, SOLES_RUC),
                    (DESTINATION, SOLES_DESTINATION),
                    (EXTERNAL_SALE, SOLES_EXTERNAL_SALE),
                    (DOCUMENT_TYPE, SOLES_DOCUMENT_TYPE),
                    (SUNAT_DOCUMENT_TYPE, SOLES_SUNAT_DOCUMENT_TYPE),
                    (SERIES, SOLES_SERIES),
                    (DOCUMENT_NUMBER, SOLES_DOCUMENT_NUMBER),
                    (DOCUMENT_DATE, SOLES_DOCUMENT_DATE),
                    (VOUCHER_DATE, SOLES_VOUCHER_DATE),
                    (SUBJOURNAL, SOLES_SUBJOURNAL),
                    (VOUCHER, SOLES_VOUCHER),
                    (DOCUMENT_COUNT, SOLES_DOCUMENT_COUNT),
                    (PJSR, SOLES_PJSR),
                    (PNSN, SOLES_PNSN),
                    (PNSDOC, SOLES_PNSDOC),
                    (IDENTITY_STATUS, SOLES_IDENTITY_STATUS),
                    (REVIEW_STATUS, SOLES_REVIEW_STATUS),
                ] {
                    row[output] = source[input].clone();
                }
                row[SOLES_CURRENCY_BASIS] = "MN".into();
                for (input, output) in MN_AMOUNTS.iter().zip(SOLES_AMOUNT_COLUMNS) {
                    row[output] = source[*input].clone();
                }
            }
            record_type => {
                return Err(format!(
                    "review row {row_number}: unsupported record type {record_type}"
                )
                .into());
            }
        }
        rows.push(row);
    }

    let criteria = criteria.ok_or("review CSV must contain one criteria row")?;
    if criteria[1] != "partial" {
        return Err("CTPDB02 review row must be marked partial".into());
    }
    pdb::validar_seleccion(&criteria[PERIOD], &criteria[COMPANY_RUC])?;
    if rows.iter().any(|row| {
        row[0] != "criteria"
            && (row[SOLES_PERIOD] != criteria[PERIOD]
                || row[SOLES_COMPANY_RUC] != criteria[COMPANY_RUC])
    }) {
        return Err("review rows must match the criteria period and company RUC".into());
    }

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(SOLES_HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn emitir_vista(
    sales_path: &Path,
    annexes_path: &Path,
    table_general_path: &Path,
    subjournals_path: &Path,
    period: &str,
    company_ruc: &str,
    view: View<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    pdb::validar_seleccion(period, company_ruc)?;
    let columns = Columns::load()?;
    let sales = ctregv12::leer(sales_path)?;
    let identities = anexos::load_pdb_identities(&fs::read(annexes_path)?)?;
    let document_types = pdb::leer_tipos_sunat(table_general_path)?;
    let subjournals = leer_subjournals(subjournals_path)?;
    let filename = pdb::nombre_archivo("V", company_ruc, period);
    let context = OutputContext {
        period,
        company_ruc,
        filename: &filename,
    };

    let mut groups = BTreeMap::<GroupKey, CustomerGroup>::new();
    let mut details = Vec::new();
    for (index, row) in sales.iter().enumerate() {
        let row_number = index + 2;
        if !row[columns.voucher_date].starts_with(&format!("{period}-")) {
            continue;
        }
        let mn = CurrencyTotals::from_row(row, &columns.mn, row_number, "MN")?;
        let us = CurrencyTotals::from_row(row, &columns.us, row_number, "US")?;
        let zero_total = mn.values[8] == 0 && us.values[8] == 0;
        let document_type = row[columns.document_type].trim();
        let sunat_type = document_types
            .get(document_type)
            .cloned()
            .unwrap_or_default();
        let customer_code = row[columns.annex].trim();
        let annex_type = row[columns.annex_type].trim();
        let identity = identities.get(&(annex_type.to_owned(), customer_code.to_owned()));
        let ruc = identity
            .map(|value| value.ruc.trim())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| row[columns.ruc].trim());
        let name = identity
            .map(|value| value.name.trim())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| row[columns.name].trim());
        let person_type = identity
            .map(|value| value.person_type.trim())
            .unwrap_or_default();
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
        let customer = Customer {
            code: customer_code.to_owned(),
            name: name.to_owned(),
            ruc: ruc.to_owned(),
            person_type: person_type.to_owned(),
            identity_document_type: identity_document_type.to_owned(),
            identity_document_number: identity_document_number.to_owned(),
            pjsr: if person_type == "J" && ruc.is_empty() {
                "S".into()
            } else {
                String::new()
            },
            pnsn: if person_type == "N" && (family_names_missing || given_names_missing) {
                "S".into()
            } else {
                String::new()
            },
            pnsdoc: if person_type == "N"
                && ruc.is_empty()
                && (identity_document_type.is_empty() || identity_document_number.is_empty())
            {
                "S".into()
            } else {
                String::new()
            },
            identity_status: if identity.is_none() || person_type.is_empty() {
                "missing-person-data".into()
            } else {
                "available".into()
            },
        };
        let subjournal = subjournals.get(row[columns.subjournal].trim());
        let destination = subjournal
            .map(|value| value.destination.as_str())
            .unwrap_or_default();
        let external_sale = subjournal
            .map(|value| value.external_sale.as_str())
            .unwrap_or_default();
        let review_required = sunat_type.is_empty()
            || destination.is_empty()
            || !matches!(external_sale, "S" | "N")
            || !matches!(row[columns.currency].as_str(), "MN" | "US")
            || customer.code.is_empty()
            || customer.name.is_empty()
            || customer.ruc.is_empty()
            || customer.identity_status != "available"
            || customer.pjsr == "S"
            || customer.pnsn == "S"
            || customer.pnsdoc == "S";
        let review_status = if zero_total {
            "excluded-zero-total"
        } else if review_required {
            "review"
        } else {
            "ready-for-review"
        };
        let record_type = if zero_total {
            "excluded_zero_total"
        } else if sunat_type.is_empty() {
            "unclassified_detail"
        } else {
            "detail"
        };

        let mut detail = blank_row();
        set_common(
            &mut detail,
            &context,
            &customer,
            destination,
            external_sale,
            &row[columns.currency],
            document_type,
            &sunat_type,
            review_status,
        );
        detail[0] = record_type.into();
        detail[SERIES] = row[columns.series].clone();
        detail[DOCUMENT_NUMBER] = row[columns.document_number].clone();
        detail[DOCUMENT_DATE] = row[columns.document_date].clone();
        detail[VOUCHER_DATE] = row[columns.voucher_date].clone();
        detail[SUBJOURNAL] = row[columns.subjournal].clone();
        detail[VOUCHER] = row[columns.voucher].clone();
        write_amounts(&mut detail, &mn, &us);

        if !zero_total && !sunat_type.is_empty() {
            let group_customer = if !customer.code.is_empty() {
                customer.code.clone()
            } else if !customer.ruc.is_empty() {
                format!("RUC:{}", customer.ruc)
            } else {
                format!(
                    "DOC:{}:{}:{}:{}:{}",
                    row[columns.subjournal],
                    row[columns.voucher],
                    document_type,
                    row[columns.series],
                    row[columns.document_number]
                )
            };
            let key = (
                annex_type.to_owned(),
                group_customer,
                destination.to_owned(),
                external_sale.to_owned(),
            );
            let group = groups.entry(key).or_insert_with(|| CustomerGroup {
                customer: customer.clone(),
                destination: destination.to_owned(),
                external_sale: external_sale.to_owned(),
                review_status: review_status.to_owned(),
                totals: Totals::default(),
            });
            group.totals.add(&mn, &us)?;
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
        row[0] = "customer_summary".into();
        set_common(
            &mut row,
            &context,
            &group.customer,
            &group.destination,
            &group.external_sale,
            "",
            "",
            "",
            &group.review_status,
        );
        write_amounts(&mut row, &group.totals.mn, &group.totals.us);
        row[DOCUMENT_COUNT] = group.totals.documents.to_string();
        summaries.push(row);
    }

    if matches!(view, View::Consistency) {
        let mut records = BTreeMap::new();
        for summary in summaries {
            if !has_annex_gap(&summary) {
                continue;
            }
            let key = (
                summary[CUSTOMER].clone(),
                summary[RUC].clone(),
                summary[ID_NUMBER].clone(),
                summary[CUSTOMER_NAME].clone(),
            );
            records
                .entry(key)
                .or_insert_with(|| consistency_row(&summary));
        }
        summaries = records.into_values().collect();
        details.clear();
    } else if let View::Search(query) = view {
        let customers = details
            .iter()
            .filter(|row| row[RUC].trim() == query || row[ID_NUMBER].trim() == query)
            .map(|row| customer_profile(row))
            .collect::<BTreeSet<_>>();
        summaries.retain(|row| customers.contains(&customer_profile(row)));
        details.retain(|row| customers.contains(&customer_profile(row)));
    }

    if matches!(view, View::Alphabetical) {
        ordenar_por_nombre(&mut summaries);
        ordenar_por_nombre(&mut details);
    } else {
        details.sort_by(|left, right| {
            (
                &left[CUSTOMER_NAME],
                &left[VOUCHER_DATE],
                &left[DOCUMENT_TYPE],
                &left[SERIES],
                &left[DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[CUSTOMER_NAME],
                    &right[VOUCHER_DATE],
                    &right[DOCUMENT_TYPE],
                    &right[SERIES],
                    &right[DOCUMENT_NUMBER],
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

fn customer_profile(row: &[String]) -> (String, String, String) {
    (
        row[CUSTOMER].clone(),
        row[RUC].clone(),
        row[ID_NUMBER].clone(),
    )
}

fn ordenar_por_nombre(rows: &mut [Vec<String>]) {
    rows.sort_by_cached_key(|row| {
        (
            pdb::clave_alfabetica(&row[CUSTOMER_NAME]),
            row[CUSTOMER].clone(),
            row[VOUCHER_DATE].clone(),
            row[DOCUMENT_TYPE].clone(),
            row[SERIES].clone(),
            row[DOCUMENT_NUMBER].clone(),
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
        CUSTOMER,
        CUSTOMER_NAME,
        RUC,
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

fn leer_subjournals(path: &Path) -> Result<BTreeMap<String, Subjournal>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(SUBJOURNAL_HEADERS) {
        return Err(format!(
            "sales subjournal columns must be {}",
            SUBJOURNAL_HEADERS.join(",")
        )
        .into());
    }
    let mut result = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != SUBJOURNAL_HEADERS.len() {
            return Err(format!(
                "sales subjournal row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        let key = row[0].trim().to_owned();
        let external_sale = row[4].trim();
        if key.is_empty() || !matches!(external_sale, "S" | "N") {
            return Err(format!(
                "sales subjournal row {} has an empty key or invalid external-sale flag",
                index + 2
            )
            .into());
        }
        if result
            .insert(
                key,
                Subjournal {
                    destination: row[3].trim().to_owned(),
                    external_sale: external_sale.to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("sales subjournal row {} duplicates a key", index + 2).into());
        }
    }
    Ok(result)
}

fn amount(value: &str, row_number: usize, currency: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| {
        format!("sales register row {row_number}: {currency} amount: {error}").into()
    })
}

fn set_common(
    row: &mut [String],
    context: &OutputContext<'_>,
    customer: &Customer,
    destination: &str,
    external_sale: &str,
    currency: &str,
    document_type: &str,
    sunat_type: &str,
    review_status: &str,
) {
    row[1] = "partial".into();
    row[PERIOD] = context.period.into();
    row[COMPANY_RUC] = context.company_ruc.into();
    row[FILENAME] = context.filename.into();
    row[CUSTOMER] = customer.code.clone();
    row[CUSTOMER_NAME] = customer.name.clone();
    row[RUC] = customer.ruc.clone();
    row[PERSON_TYPE] = customer.person_type.clone();
    row[ID_TYPE] = customer.identity_document_type.clone();
    row[ID_NUMBER] = customer.identity_document_number.clone();
    row[DOCUMENT_TYPE] = document_type.into();
    row[SUNAT_DOCUMENT_TYPE] = sunat_type.into();
    row[CURRENCY] = currency.into();
    row[DESTINATION] = destination.into();
    row[EXTERNAL_SALE] = external_sale.into();
    row[PJSR] = customer.pjsr.clone();
    row[PNSN] = customer.pnsn.clone();
    row[PNSDOC] = customer.pnsdoc.clone();
    row[IDENTITY_STATUS] = customer.identity_status.clone();
    row[REVIEW_STATUS] = review_status.into();
}

fn write_amounts(row: &mut [String], mn: &CurrencyTotals, us: &CurrencyTotals) {
    for (index, value) in MN_AMOUNTS.iter().zip(mn.values) {
        row[*index] = money(value);
    }
    for (index, value) in US_AMOUNTS.iter().zip(us.values) {
        row[*index] = money(value);
    }
}

fn blank_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}
