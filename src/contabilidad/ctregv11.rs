use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctregv12},
    vouchers::{self, column},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    path::Path,
};

const RECEIVABLE_HEADERS: [&str; 2] = ["account", "currency"];
const DOCUMENT_HEADERS: [&str; 2] = ["document_type", "side"];
const SUBJOURNAL_HEADERS: [&str; 5] = [
    "subjournal",
    "igv_rate",
    "register_column",
    "pdb_destination",
    "external_sale",
];
const SALES_ACCOUNT_HEADERS: [&str; 2] = ["account", "sales_type"];
const SALES_SETTINGS_HEADERS: [&str; 6] = [
    "igv_account",
    "isc_account",
    "other_non_base_account",
    "discount_account",
    "voided_client",
    "generic_client",
];
const SALES_METADATA: [&str; 19] = [
    "sales_ruc",
    "sales_customer_name",
    "sales_document_type",
    "sales_document_number",
    "sales_document_date",
    "sales_due_date",
    "sales_base_amount",
    "sales_discount_amount",
    "sales_isc_amount",
    "sales_igv_amount",
    "sales_other_non_base_amount",
    "sales_total_amount",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_isc_rate_code",
    "sales_isc_rate",
    "sales_tax_base",
    "sales_reference_igv_amount",
    "sales_reference_base_amount",
];
const OPTIONAL_SALES_METADATA: [&str; 2] = ["sales_icbper_amount", "sales_icbper_account"];

pub struct Selection<'a> {
    pub month: &'a str,
    pub recalculate_base: &'a str,
    pub cents_adjustment: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BaseRecalculation {
    None,
    Normal,
    Adjusted { cents: i128 },
}

struct Columns {
    date: usize,
    subjournal: usize,
    voucher: usize,
    currency: usize,
    account: usize,
    side: usize,
    amount: usize,
    annex: usize,
    memo: usize,
    document_reference_2_type: usize,
    document_reference_2_number: usize,
    document_reference_2_date: usize,
    sales: HashMap<&'static str, usize>,
}

struct VoucherState {
    date: String,
    status: String,
    hash: String,
    conversion: String,
    conversion_type: String,
    exchange_rate: String,
    source_currency: String,
}

#[derive(Default)]
struct RegisterAmounts {
    taxable: i128,
    unaffected: i128,
    inaffected: i128,
    export: i128,
    discount: i128,
    isc: i128,
    igv: i128,
    other: i128,
    icbper: i128,
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    journal_path: &Path,
    receivable_accounts_path: &Path,
    sales_documents_path: &Path,
    sales_subjournals_path: &Path,
    sales_accounts_path: &Path,
    sales_settings_path: Option<&Path>,
    states_path: &Path,
    selection: Selection<'_>,
    out: impl std::io::Write,
) -> Result<(), Box<dyn Error>> {
    let recalculation = validate_selection(&selection)?;
    let states = read_states(states_path)?;
    let receivable_accounts = read_catalog(receivable_accounts_path, &RECEIVABLE_HEADERS)?;
    let sales_documents = read_catalog(sales_documents_path, &DOCUMENT_HEADERS)?;
    let sales_subjournals = read_catalog(sales_subjournals_path, &SUBJOURNAL_HEADERS)?;
    let sales_accounts = read_catalog(sales_accounts_path, &SALES_ACCOUNT_HEADERS)?;
    let sales_settings = sales_settings_path
        .map(|path| read_catalog(path, &SALES_SETTINGS_HEADERS))
        .transpose()?;
    if sales_settings.as_ref().is_some_and(|rows| rows.len() != 1) {
        return Err("sales settings CSV must contain exactly one row".into());
    }
    unique_keys(&receivable_accounts, "receivable accounts")?;
    unique_keys(&sales_documents, "sales document types")?;
    unique_keys(&sales_subjournals, "sales subjournals")?;
    unique_keys(&sales_accounts, "sales accounts")?;

    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let columns = columns(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut groups = Vec::<(String, String, String, Vec<(usize, csv::StringRecord)>)>::new();
    let mut positions = HashMap::<(String, String, String), usize>::new();
    for (row_index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "journal row {} has the wrong number of fields",
                row_index + 2
            )
            .into());
        }
        let key = (
            record[columns.date].to_owned(),
            record[columns.subjournal].to_owned(),
            record[columns.voucher].to_owned(),
        );
        let index = *positions.entry(key.clone()).or_insert_with(|| {
            groups.push((key.0.clone(), key.1.clone(), key.2.clone(), Vec::new()));
            groups.len() - 1
        });
        groups[index].3.push((row_index + 2, record));
    }

    let mut output = Vec::new();
    let mut document_keys = HashSet::new();
    for (date, subjournal, voucher, indexed_rows) in groups {
        if !comprobantes::valid_date(&date) {
            return Err(
                format!("journal voucher {subjournal}/{voucher} has an invalid date").into(),
            );
        }
        if date.get(..7) != Some(selection.month) {
            continue;
        }
        let mut rows = Vec::with_capacity(indexed_rows.len());
        let mut active_rows = Vec::with_capacity(indexed_rows.len());
        for (row_number, row) in indexed_rows {
            if !vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
                active_rows.push(row.clone());
            }
            rows.push(row);
        }
        if active_rows.is_empty() {
            continue;
        }
        if active_rows
            .iter()
            .all(|row| row[columns.sales["sales_document_type"]].is_empty())
        {
            continue;
        }
        let state = states
            .get(&(subjournal.clone(), voucher.clone()))
            .ok_or_else(|| format!("sales voucher {subjournal}/{voucher} has no status row"))?;
        if state.date != date {
            return Err(format!(
                "sales voucher {subjournal}/{voucher} date does not match its status row"
            )
            .into());
        }
        if state.status != "F" {
            continue;
        }
        comprobantes::validar_comprobante_finalizado(&headers, &rows, &state.hash)?;
        let row = if state.conversion == "S" || !state.conversion_type.is_empty() {
            let settings = sales_settings
                .as_ref()
                .and_then(|rows| rows.first())
                .ok_or("converted sales vouchers require SALES_SETTINGS.csv")?;
            make_converted_register_row(
                &date,
                &subjournal,
                &voucher,
                &active_rows,
                &columns,
                &receivable_accounts,
                &sales_documents,
                &sales_subjournals,
                &sales_accounts,
                settings,
                state,
                recalculation,
            )?
        } else {
            make_register_row(
                &date,
                &subjournal,
                &voucher,
                &active_rows,
                &columns,
                &receivable_accounts,
                &sales_documents,
                &sales_subjournals,
                &sales_accounts,
                recalculation,
            )?
        };
        let key = (
            row[ctregv12::indice("VT_TIPDOC").ok_or("VT_TIPDOC is missing")?].clone(),
            row[ctregv12::indice("VT_SERDOC").ok_or("VT_SERDOC is missing")?].clone(),
            row[ctregv12::indice("VT_NUMDOC").ok_or("VT_NUMDOC is missing")?].clone(),
        );
        if !document_keys.insert(key) {
            return Err(format!(
                "month {} contains a duplicate sales document key",
                selection.month
            )
            .into());
        }
        output.push(row);
    }
    ctregv12::escribir(&output, out)
}

fn read_states(path: &Path) -> Result<HashMap<(String, String), VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let date = column(&headers, "date")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let conversion = headers.iter().position(|header| header == "conversion");
    let conversion_type = headers
        .iter()
        .position(|header| header == "conversion_type");
    let exchange_rate = headers.iter().position(|header| header == "exchange_rate");
    let source_currency = headers
        .iter()
        .position(|header| header == "source_currency");
    let mut states = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("status row {row_number} has the wrong number of fields").into());
        }
        let key = (record[subjournal].to_owned(), record[voucher].to_owned());
        let status_value = &record[status];
        let hash_value = &record[hash];
        if key.0.is_empty()
            || key.1.is_empty()
            || !comprobantes::valid_date(&record[date])
            || !matches!(status_value, "P" | "F")
            || (status_value == "P" && !hash_value.is_empty())
            || (status_value == "F" && hash_value.is_empty())
        {
            return Err(format!("status row {row_number} is invalid").into());
        }
        let state = VoucherState {
            date: record[date].to_owned(),
            status: status_value.to_owned(),
            hash: hash_value.to_owned(),
            conversion: conversion
                .map(|index| record[index].to_owned())
                .unwrap_or_default(),
            conversion_type: conversion_type
                .map(|index| record[index].to_owned())
                .unwrap_or_default(),
            exchange_rate: exchange_rate
                .map(|index| record[index].to_owned())
                .unwrap_or_default(),
            source_currency: source_currency
                .map(|index| record[index].to_owned())
                .unwrap_or_default(),
        };
        if states.insert(key, state).is_some() {
            return Err(format!("status row {row_number} duplicates a voucher").into());
        }
    }
    Ok(states)
}

fn validate_selection(selection: &Selection<'_>) -> Result<BaseRecalculation, Box<dyn Error>> {
    let bytes = selection.month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&selection.month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM format".into());
    }
    match selection.recalculate_base.to_ascii_lowercase().as_str() {
        "n" | "none" if selection.cents_adjustment.trim().is_empty() => Ok(BaseRecalculation::None),
        "n" | "none" => Err("CENTS_ADJUSTMENT requires adjusted recalculation".into()),
        "normal" if selection.cents_adjustment.trim().is_empty() => Ok(BaseRecalculation::Normal),
        "normal" => Err("CENTS_ADJUSTMENT is only valid for adjusted recalculation".into()),
        "s" | "adjusted" => {
            let cap = if selection.cents_adjustment.trim().is_empty() {
                20
            } else {
                nonnegative_amount(selection.cents_adjustment, "centavos adjustment")?
            };
            if cap > 99 {
                return Err("centavos adjustment must be between 0.00 and 0.99".into());
            }
            Ok(BaseRecalculation::Adjusted { cents: cap })
        }
        _ => Err("RECALCULATE_BASE must be normal, adjusted, or none".into()),
    }
}

fn columns(headers: &csv::StringRecord) -> Result<Columns, Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("journal has empty or duplicate column names".into());
    }
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| {
                format!("journal is missing {name}; create a sales voucher with CTMOVI12 first")
                    .into()
            })
    };
    let mut sales: HashMap<_, _> = SALES_METADATA
        .iter()
        .map(|field| Ok((*field, index(field)?)))
        .collect::<Result<HashMap<_, _>, Box<dyn Error>>>()?;
    for field in OPTIONAL_SALES_METADATA {
        if let Some(index) = headers.iter().position(|header| header == field) {
            sales.insert(field, index);
        }
    }
    Ok(Columns {
        date: index("date")?,
        subjournal: index("subjournal")?,
        voucher: index("voucher")?,
        currency: index("currency")?,
        account: index("account")?,
        side: index("side")?,
        amount: index("amount")?,
        annex: index("annex")?,
        memo: index("memo")?,
        document_reference_2_type: index("document_reference_2_type")?,
        document_reference_2_number: index("document_reference_2_number")?,
        document_reference_2_date: index("document_reference_2_date")?,
        sales,
    })
}

#[allow(clippy::too_many_arguments)]
fn make_register_row(
    date: &str,
    subjournal: &str,
    voucher: &str,
    rows: &[csv::StringRecord],
    columns: &Columns,
    receivable_accounts: &[Vec<String>],
    sales_documents: &[Vec<String>],
    sales_subjournals: &[Vec<String>],
    sales_accounts: &[Vec<String>],
    recalculation: BaseRecalculation,
) -> Result<Vec<String>, Box<dyn Error>> {
    let first = rows.first().ok_or("sales voucher has no journal rows")?;
    let metadata = |field: &str| {
        columns
            .sales
            .get(field)
            .map(|index| &first[*index])
            .unwrap_or("")
    };
    for row in rows.iter().skip(1) {
        for field in SALES_METADATA.iter().chain(OPTIONAL_SALES_METADATA.iter()) {
            let Some(index) = columns.sales.get(field) else {
                continue;
            };
            if &row[*index] != &first[*index] {
                return Err(format!(
                    "sales voucher {subjournal}/{voucher} has inconsistent {field}"
                )
                .into());
            }
        }
    }
    let document_type = metadata("sales_document_type");
    let document = sales_documents
        .iter()
        .find(|row| row[0] == document_type)
        .ok_or_else(|| format!("sales document type {document_type} is not configured"))?;
    let credit_side_document = match document[1].as_str() {
        "D" => false,
        "H" => true,
        _ => {
            return Err(format!(
                "sales document type {document_type} has an invalid debit/credit setting"
            )
            .into());
        }
    };

    let subjournal_config = sales_subjournals
        .iter()
        .find(|row| row[0] == subjournal)
        .ok_or_else(|| format!("sales subjournal {subjournal} is not configured"))?;
    if subjournal_config[2].is_empty() {
        return Err(
            format!("sales subjournal {subjournal} has no register column configured").into(),
        );
    }
    let external_sale = match subjournal_config[4].as_str() {
        "S" => true,
        "N" => false,
        _ => {
            return Err(format!(
                "sales subjournal {subjournal} has an invalid external_sale setting"
            )
            .into());
        }
    };
    let receivable_codes: HashMap<_, _> = receivable_accounts
        .iter()
        .map(|row| (row[0].as_str(), row[1].as_str()))
        .collect();
    let receivable_rows: Vec<_> = rows
        .iter()
        .filter(|row| receivable_codes.contains_key(&row[columns.account]))
        .collect();
    if receivable_rows.len() != 1 {
        return Err(
            format!("sales voucher {subjournal}/{voucher} must have one receivable line").into(),
        );
    }
    let receivable = receivable_rows[0];
    if receivable[columns.annex].is_empty() {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no customer annex on its receivable line"
        )
        .into());
    }
    let currency = receivable_codes[&receivable[columns.account]];
    if !matches!(currency, "MN" | "US") || &receivable[columns.currency] != currency {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} currency does not match its receivable account"
        )
        .into());
    }

    let sales_account_types: HashMap<_, _> = sales_accounts
        .iter()
        .map(|row| (row[0].as_str(), row[1].as_str()))
        .collect();
    let sales_lines: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            sales_account_types
                .get(&row[columns.account])
                .map(|kind| (row, *kind))
        })
        .collect();
    if sales_lines.is_empty() {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no configured sales-account line"
        )
        .into());
    }
    let expected_sales_side = if credit_side_document { "D" } else { "H" };
    let mut taxable_base = 0i128;
    let mut unaffected_base = 0i128;
    let mut inaffected_base = 0i128;
    let mut export_base = 0i128;
    for (row, kind) in &sales_lines {
        if &row[columns.side] != expected_sales_side {
            return Err(format!(
                "sales voucher {subjournal}/{voucher} sales account lines must be on the {expected_sales_side} side for document type {document_type}"
            )
            .into());
        }
        let accumulator = match (external_sale, *kind) {
            (true, "" | "EXPORTACION") => &mut export_base,
            (true, _) => {
                return Err(format!(
                    "CTREGV11 cannot combine external-sale subjournal {subjournal} with sales type {kind}"
                )
                .into());
            }
            (false, "") => &mut taxable_base,
            (false, "EXONERADA" | "INAFECTA") => {
                if *kind == "INAFECTA" {
                    add_register_amount(
                        &mut inaffected_base,
                        nonnegative_amount(&row[columns.amount], "sales detail amount")?,
                        "inaffected sales base",
                    )?;
                }
                &mut unaffected_base
            }
            (false, _) => {
                return Err(format!(
                    "CTREGV11 does not map sales type {kind} for ordinary subjournal {subjournal}"
                )
                .into());
            }
        };
        let amount = nonnegative_amount(&row[columns.amount], "sales detail amount")?;
        *accumulator = accumulator
            .checked_add(amount)
            .ok_or_else(|| Box::<dyn Error>::from("sales detail total overflow"))?;
    }
    let base = nonnegative_amount(metadata("sales_base_amount"), "sales base")?;
    let detail_base = taxable_base
        .checked_add(unaffected_base)
        .and_then(|value| value.checked_add(export_base))
        .ok_or("sales detail total overflow")?;
    let unclassified_base = base
        .checked_sub(detail_base)
        .ok_or("sales detail total exceeds the stored sales base")?;
    let normal_adjustment_allowed =
        recalculation == BaseRecalculation::Normal && inaffected_base > 0;
    if base <= 0 || unclassified_base < 0 || (unclassified_base > 0 && !normal_adjustment_allowed) {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} detail lines do not equal the stored sales base"
        )
        .into());
    }

    let mut result = ctregv12::blank_record();
    set(&mut result, "VT_SUBDIA", subjournal)?;
    set(&mut result, "VT_COMPRO", voucher)?;
    set(&mut result, "VT_COLUM", &subjournal_config[2])?;
    set(&mut result, "VT_FECCOM", date)?;
    set(&mut result, "VT_FECDOC", metadata("sales_document_date"))?;
    set(&mut result, "VT_TIPDOC", document_type)?;
    let (series, number) =
        split_document_number(metadata("sales_document_number"), "sales document")?;
    set(&mut result, "VT_SERDOC", &series)?;
    set(&mut result, "VT_NUMDOC", &number)?;
    set(&mut result, "VT_CODMON", currency)?;
    let discount = nonnegative_amount(metadata("sales_discount_amount"), "sales discount")?;
    let isc = nonnegative_amount(metadata("sales_isc_amount"), "sales ISC")?;
    let igv = nonnegative_amount(metadata("sales_igv_amount"), "sales IGV")?;
    let other = nonnegative_amount(metadata("sales_other_non_base_amount"), "other sales taxes")?;
    let icbper = nonnegative_amount(metadata("sales_icbper_amount"), "sales ICBPER")?;
    let total = amount(metadata("sales_total_amount"), "sales total")?;
    let expected_total = base
        .checked_sub(discount)
        .and_then(|value| value.checked_add(isc))
        .and_then(|value| value.checked_add(igv))
        .and_then(|value| value.checked_add(other))
        .and_then(|value| value.checked_add(icbper))
        .ok_or("sales total overflow")?;
    if total <= 0 || total != expected_total {
        return Err(format!("sales voucher {subjournal}/{voucher} stored total does not match its persisted components").into());
    }
    let expected_receivable_side = if credit_side_document { "H" } else { "D" };
    if &receivable[columns.side] != expected_receivable_side
        || nonnegative_amount(&receivable[columns.amount], "receivable amount")? != total
    {
        return Err(format!("sales voucher {subjournal}/{voucher} receivable line does not match the {expected_receivable_side}-side document total").into());
    }
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    for (suffix, value) in [
        ("IMPOR", total),
        ("AFEC", taxable_base),
        ("INAF", unaffected_base),
        ("IGV", igv),
        ("TOTAL", total),
        ("ISC", isc),
        ("OTR", other),
        ("EXPO", export_base),
        ("ICBPER", icbper),
    ] {
        set(
            &mut result,
            &format!("{prefix}{suffix}"),
            &money(signed_amount(value, credit_side_document)?),
        )?;
    }
    if let Some(base) = recalculated_base(
        recalculation,
        taxable_base,
        inaffected_base,
        unclassified_base,
    )? {
        let field = if currency == "MN" {
            "VT_MNBAIMR"
        } else {
            "VT_USBAIMR"
        };
        set(
            &mut result,
            field,
            &money(signed_amount(base, credit_side_document)?),
        )?;
    }
    let discount_field = if currency == "MN" {
        "VT_MDESCT"
    } else {
        "VT_UDESCT"
    };
    set(
        &mut result,
        discount_field,
        &money(signed_amount(discount, credit_side_document)?),
    )?;
    set(&mut result, "VT_IGVPOR", metadata("sales_igv_rate"))?;
    set(&mut result, "VT_NOMBRE", metadata("sales_customer_name"))?;
    set(&mut result, "VT_RUC", metadata("sales_ruc"))?;
    set(&mut result, "VT_CODANE", &receivable[columns.annex])?;
    set(&mut result, "VT_VANEXO", "C")?;
    set(&mut result, "VT_GLOSA", &receivable[columns.memo])?;
    set(&mut result, "VT_TIPTAS", metadata("sales_igv_rate_code"))?;
    set(&mut result, "VT_FECVEN", metadata("sales_due_date"))?;
    let reference_type = &receivable[columns.document_reference_2_type];
    if !reference_type.is_empty() {
        set(&mut result, "VT_REFTD", reference_type)?;
        let (reference_series, reference_number) = split_document_number(
            &receivable[columns.document_reference_2_number],
            "referenced document",
        )?;
        set(&mut result, "VT_REFSER", &reference_series)?;
        set(&mut result, "VT_REFERE", &reference_number)?;
        set(
            &mut result,
            "VT_REFFEC",
            &receivable[columns.document_reference_2_date],
        )?;
    }
    if metadata("sales_customer_name").is_empty() || metadata("sales_ruc").is_empty() {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no customer name or tax identifier"
        )
        .into());
    }
    if !comprobantes::valid_date(metadata("sales_document_date")) {
        return Err(
            format!("sales voucher {subjournal}/{voucher} has an invalid document date").into(),
        );
    }
    if !metadata("sales_due_date").is_empty()
        && !comprobantes::valid_date(metadata("sales_due_date"))
    {
        return Err(format!("sales voucher {subjournal}/{voucher} has an invalid due date").into());
    }
    if !reference_type.is_empty()
        && !comprobantes::valid_date(&receivable[columns.document_reference_2_date])
    {
        return Err(
            format!("sales voucher {subjournal}/{voucher} has an invalid reference date").into(),
        );
    }
    ctregv12::validar_fila(&result)?;
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn make_converted_register_row(
    date: &str,
    subjournal: &str,
    voucher: &str,
    rows: &[csv::StringRecord],
    columns: &Columns,
    receivable_accounts: &[Vec<String>],
    sales_documents: &[Vec<String>],
    sales_subjournals: &[Vec<String>],
    sales_accounts: &[Vec<String>],
    sales_settings: &[String],
    state: &VoucherState,
    recalculation: BaseRecalculation,
) -> Result<Vec<String>, Box<dyn Error>> {
    if !matches!(state.conversion.as_str(), "" | "S") {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has inconsistent conversion metadata"
        )
        .into());
    }
    if !matches!(state.conversion_type.as_str(), "M" | "V" | "F" | "C") {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no supported conversion type"
        )
        .into());
    }
    if !matches!(state.source_currency.as_str(), "MN" | "US") {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no source currency in its status row"
        )
        .into());
    }
    if state.exchange_rate.trim().is_empty() {
        return Err(format!(
            "sales voucher {subjournal}/{voucher} has no exchange rate in its status row"
        )
        .into());
    }
    if crate::contabilidad::tipo_cambio::rate_units(&state.exchange_rate)? == 0 {
        return Err(
            format!("sales voucher {subjournal}/{voucher} has a zero exchange rate").into(),
        );
    }
    let first = rows.first().ok_or("sales voucher has no journal rows")?;
    for row in rows {
        if !matches!(row[columns.currency].as_ref(), "MN" | "US") {
            return Err(format!(
                "sales voucher {subjournal}/{voucher} has an invalid journal currency"
            )
            .into());
        }
        for field in SALES_METADATA.iter().chain(OPTIONAL_SALES_METADATA.iter()) {
            let Some(index) = columns.sales.get(field) else {
                continue;
            };
            if &row[*index] != &first[*index] {
                return Err(format!(
                    "sales voucher {subjournal}/{voucher} has inconsistent {field}"
                )
                .into());
            }
        }
    }

    let source_currency = state.source_currency.as_str();
    let opposite_currency = if source_currency == "MN" { "US" } else { "MN" };
    let source_rows: Vec<_> = rows
        .iter()
        .filter(|row| row.get(columns.currency) == Some(source_currency))
        .cloned()
        .collect();
    let opposite_rows: Vec<_> = rows
        .iter()
        .filter(|row| row.get(columns.currency) == Some(opposite_currency))
        .collect();
    if source_rows.is_empty() || opposite_rows.is_empty() {
        return Err(format!(
            "converted sales voucher {subjournal}/{voucher} is missing one currency's journal rows"
        )
        .into());
    }
    let mut result = make_register_row(
        date,
        subjournal,
        voucher,
        &source_rows,
        columns,
        receivable_accounts,
        sales_documents,
        sales_subjournals,
        sales_accounts,
        recalculation,
    )?;

    let metadata = |field: &str| {
        columns
            .sales
            .get(field)
            .map(|index| &first[*index])
            .unwrap_or("")
    };
    let document_type = metadata("sales_document_type");
    let document = sales_documents
        .iter()
        .find(|row| row[0] == document_type)
        .ok_or_else(|| format!("sales document type {document_type} is not configured"))?;
    let credit_side_document = match document[1].as_str() {
        "D" => false,
        "H" => true,
        _ => {
            return Err(format!(
                "sales document type {document_type} has an invalid debit/credit setting"
            )
            .into());
        }
    };
    let expected_sales_side = if credit_side_document { "D" } else { "H" };
    let expected_receivable_side = if credit_side_document { "H" } else { "D" };
    let subjournal_config = sales_subjournals
        .iter()
        .find(|row| row[0] == subjournal)
        .ok_or_else(|| format!("sales subjournal {subjournal} is not configured"))?;
    let external_sale = match subjournal_config[4].as_str() {
        "S" => true,
        "N" => false,
        _ => {
            return Err(format!(
                "sales subjournal {subjournal} has an invalid external_sale setting"
            )
            .into());
        }
    };

    let receivable_codes: HashMap<_, _> = receivable_accounts
        .iter()
        .map(|row| (row[0].as_str(), row[1].as_str()))
        .collect();
    let receivable_account = source_rows
        .iter()
        .find(|row| receivable_codes.contains_key(&row[columns.account]))
        .map(|row| row[columns.account].as_ref())
        .ok_or_else(|| {
            format!("sales voucher {subjournal}/{voucher} has no source-currency receivable line")
        })?;
    let configured_currency = receivable_codes[receivable_account];
    if configured_currency != source_currency {
        return Err(format!("sales voucher {subjournal}/{voucher} source currency does not match its receivable account").into());
    }
    let opposite_receivables: Vec<_> = opposite_rows
        .iter()
        .filter(|row| receivable_codes.contains_key(&row[columns.account]))
        .collect();
    if opposite_receivables.len() != 1
        || opposite_receivables[0].get(columns.account) != Some(receivable_account)
    {
        return Err(format!("converted sales voucher {subjournal}/{voucher} must have one {opposite_currency}-currency receivable line").into());
    }
    let opposite_receivable = opposite_receivables[0];
    if &opposite_receivable[columns.side] != expected_receivable_side {
        return Err(format!(
            "converted sales voucher {subjournal}/{voucher} receivable line has the wrong side"
        )
        .into());
    }
    let total = nonnegative_amount(
        &opposite_receivable[columns.amount],
        "converted receivable amount",
    )?;

    let sales_account_types: HashMap<_, _> = sales_accounts
        .iter()
        .map(|row| (row[0].as_str(), row[1].as_str()))
        .collect();
    let icbper_account = metadata("sales_icbper_account");
    let role_accounts = [
        (
            "discount",
            sales_settings[3].as_str(),
            expected_receivable_side,
        ),
        ("isc", sales_settings[1].as_str(), expected_sales_side),
        ("igv", sales_settings[0].as_str(), expected_sales_side),
        ("other", sales_settings[2].as_str(), expected_sales_side),
        ("icbper", icbper_account, expected_sales_side),
    ];
    let mut roles_by_account = HashMap::new();
    for (role, account, side) in role_accounts {
        if account.is_empty() {
            continue;
        }
        if account == receivable_account || sales_account_types.contains_key(account) {
            return Err(format!("sales account {account} has conflicting register roles").into());
        }
        if roles_by_account.insert(account, (role, side)).is_some() {
            return Err(format!("sales account {account} has conflicting register roles").into());
        }
    }
    for (role, setting_index, metadata_field) in [
        ("discount", 3, "sales_discount_amount"),
        ("isc", 1, "sales_isc_amount"),
        ("igv", 0, "sales_igv_amount"),
        ("other", 2, "sales_other_non_base_amount"),
    ] {
        if sales_settings[setting_index].is_empty()
            && nonnegative_amount(metadata(metadata_field), metadata_field)? > 0
        {
            return Err(format!(
                "converted sales voucher {subjournal}/{voucher} needs a configured {role} account"
            )
            .into());
        }
    }
    if nonnegative_amount(metadata("sales_icbper_amount"), "sales ICBPER")? > 0
        && icbper_account.is_empty()
    {
        return Err(format!(
            "converted sales voucher {subjournal}/{voucher} has no persisted ICBPER account"
        )
        .into());
    }

    let mut amounts = RegisterAmounts::default();
    for row in opposite_rows {
        let account = row
            .get(columns.account)
            .ok_or("converted journal row is missing its account")?;
        if account == receivable_account {
            continue;
        }
        let value = nonnegative_amount(&row[columns.amount], "converted sales amount")?;
        if let Some(kind) = sales_account_types.get(account) {
            if &row[columns.side] != expected_sales_side {
                return Err(format!(
                    "sales voucher {subjournal}/{voucher} sales account line has the wrong side"
                )
                .into());
            }
            let target = match (external_sale, *kind) {
                (true, "" | "EXPORTACION") => &mut amounts.export,
                (true, _) => return Err(format!("CTREGV11 cannot combine external-sale subjournal {subjournal} with sales type {kind}").into()),
                (false, "") => &mut amounts.taxable,
                (false, "EXONERADA" | "INAFECTA") => &mut amounts.unaffected,
                (false, _) => return Err(format!("CTREGV11 does not map sales type {kind} for ordinary subjournal {subjournal}").into()),
            };
            add_register_amount(target, value, "converted sales base")?;
            if !external_sale && *kind == "INAFECTA" {
                add_register_amount(&mut amounts.inaffected, value, "converted inaffected base")?;
            }
            continue;
        }
        if let Some((role, expected_side)) = roles_by_account.get(account) {
            if &row[columns.side] != *expected_side {
                return Err(format!(
                    "sales voucher {subjournal}/{voucher} {role} line has the wrong side"
                )
                .into());
            }
            let target = match *role {
                "discount" => &mut amounts.discount,
                "isc" => &mut amounts.isc,
                "igv" => &mut amounts.igv,
                "other" => &mut amounts.other,
                "icbper" => &mut amounts.icbper,
                _ => return Err("unknown converted sales amount role".into()),
            };
            add_register_amount(target, value, "converted sales component")?;
            continue;
        }
        return Err(format!(
            "converted sales voucher {subjournal}/{voucher} has an unmapped {opposite_currency} line for account {account}"
        )
        .into());
    }

    let base = amounts
        .taxable
        .checked_add(amounts.unaffected)
        .and_then(|value| value.checked_add(amounts.export))
        .ok_or("converted sales base overflow")?;
    let expected_total = base
        .checked_sub(amounts.discount)
        .and_then(|value| value.checked_add(amounts.isc))
        .and_then(|value| value.checked_add(amounts.igv))
        .and_then(|value| value.checked_add(amounts.other))
        .and_then(|value| value.checked_add(amounts.icbper))
        .ok_or("converted sales total overflow")?;
    if total <= 0 || total != expected_total {
        return Err(format!("converted {opposite_currency} sales voucher {subjournal}/{voucher} components do not equal its receivable total").into());
    }
    write_currency_amounts(
        &mut result,
        opposite_currency,
        total,
        &amounts,
        credit_side_document,
        recalculation,
    )?;
    set(&mut result, "VT_TIPCAM", &state.exchange_rate)?;
    ctregv12::validar_fila(&result)?;
    Ok(result)
}

fn add_register_amount(total: &mut i128, value: i128, label: &str) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(value)
        .ok_or_else(|| format!("{label} overflow"))?;
    Ok(())
}

fn write_currency_amounts(
    result: &mut [String],
    currency: &str,
    total: i128,
    amounts: &RegisterAmounts,
    credit_side_document: bool,
    recalculation: BaseRecalculation,
) -> Result<(), Box<dyn Error>> {
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    for (suffix, value) in [
        ("IMPOR", total),
        ("AFEC", amounts.taxable),
        ("INAF", amounts.unaffected),
        ("IGV", amounts.igv),
        ("TOTAL", total),
        ("ISC", amounts.isc),
        ("OTR", amounts.other),
        ("EXPO", amounts.export),
        ("ICBPER", amounts.icbper),
    ] {
        set(
            result,
            &format!("{prefix}{suffix}"),
            &money(signed_amount(value, credit_side_document)?),
        )?;
    }
    if let Some(base) = recalculated_base(recalculation, amounts.taxable, amounts.inaffected, 0)? {
        let field = if currency == "MN" {
            "VT_MNBAIMR"
        } else {
            "VT_USBAIMR"
        };
        set(
            result,
            field,
            &money(signed_amount(base, credit_side_document)?),
        )?;
    }
    let discount_field = if currency == "MN" {
        "VT_MDESCT"
    } else {
        "VT_UDESCT"
    };
    set(
        result,
        discount_field,
        &money(signed_amount(amounts.discount, credit_side_document)?),
    )?;
    Ok(())
}

fn recalculated_base(
    recalculation: BaseRecalculation,
    taxable_base: i128,
    inaffected_base: i128,
    unclassified_base: i128,
) -> Result<Option<i128>, Box<dyn Error>> {
    let adjustment = match recalculation {
        BaseRecalculation::None => return Ok(None),
        BaseRecalculation::Normal if inaffected_base > 0 => unclassified_base.min(1_000),
        BaseRecalculation::Normal => 0,
        BaseRecalculation::Adjusted { cents } => (inaffected_base % 100).min(cents),
    };
    taxable_base
        .checked_add(adjustment)
        .map(Some)
        .ok_or_else(|| Box::<dyn Error>::from("recalculated sales base overflow"))
}

fn set(row: &mut [String], field: &str, value: &str) -> Result<(), Box<dyn Error>> {
    let index =
        ctregv12::indice(field).ok_or_else(|| format!("unknown sales register field {field}"))?;
    row[index] = value.to_owned();
    Ok(())
}

fn split_document_number(value: &str, label: &str) -> Result<(String, String), Box<dyn Error>> {
    let value = value.trim();
    let (series, number) = if let Some((series, number)) = value.split_once('-') {
        (series.trim().to_owned(), number.trim().to_owned())
    } else {
        // Sales-specific splitting is not recovered; this fallback is documented for purchase documents.
        let chars: Vec<char> = value.chars().collect();
        if chars.len() < 4 {
            return Err(
                format!("{label} must include a 3- or 4-character series and a number").into(),
            );
        }
        let (series, number) = chars.split_at(3);
        (
            series.iter().collect::<String>(),
            number.iter().collect::<String>(),
        )
    };
    if !(3..=4).contains(&series.chars().count()) || number.is_empty() {
        return Err(format!("{label} must include a 3- or 4-character series and a number").into());
    }
    Ok((series, number))
}

fn amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| format!("{label}: {error}").into())
}

fn nonnegative_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    let amount = amount(value, label)?;
    if amount < 0 {
        return Err(format!("{label} cannot be negative").into());
    }
    Ok(amount)
}

fn signed_amount(value: i128, credit_side_document: bool) -> Result<i128, Box<dyn Error>> {
    if credit_side_document {
        value
            .checked_neg()
            .ok_or_else(|| Box::<dyn Error>::from("sales register amount overflow"))
    } else {
        Ok(value)
    }
}

fn read_catalog(path: &Path, expected: &[&str]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected.iter().copied()) {
        return Err(format!("{} columns must be {}", path.display(), expected.join(",")).into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != expected.len() {
            return Err(format!(
                "{} row {} has the wrong number of fields",
                path.display(),
                index + 2
            )
            .into());
        }
        rows.push(
            record
                .iter()
                .map(|value| {
                    if value == "-" {
                        String::new()
                    } else {
                        value.to_owned()
                    }
                })
                .collect::<Vec<_>>(),
        );
    }
    Ok(rows)
}

fn unique_keys(rows: &[Vec<String>], label: &str) -> Result<(), Box<dyn Error>> {
    let mut keys = std::collections::HashSet::new();
    for row in rows {
        if row[0].trim().is_empty() || !keys.insert(row[0].as_str()) {
            return Err(format!("{label} has an empty or duplicate key").into());
        }
    }
    Ok(())
}
