use crate::{
    contabilidad::{comprobantes, ctregv12},
    vouchers::{cents, column, money},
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
const OPTIONAL_SALES_METADATA: [&str; 1] = ["sales_icbper_amount"];

pub struct Selection<'a> {
    pub month: &'a str,
    pub recalculate_base: &'a str,
    pub cents_adjustment: &'a str,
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
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    journal_path: &Path,
    receivable_accounts_path: &Path,
    sales_documents_path: &Path,
    sales_subjournals_path: &Path,
    sales_accounts_path: &Path,
    states_path: &Path,
    selection: Selection<'_>,
    out: impl std::io::Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let states = read_states(states_path)?;
    let receivable_accounts = read_catalog(receivable_accounts_path, &RECEIVABLE_HEADERS)?;
    let sales_documents = read_catalog(sales_documents_path, &DOCUMENT_HEADERS)?;
    let sales_subjournals = read_catalog(sales_subjournals_path, &SUBJOURNAL_HEADERS)?;
    let sales_accounts = read_catalog(sales_accounts_path, &SALES_ACCOUNT_HEADERS)?;
    unique_keys(&receivable_accounts, "receivable accounts")?;
    unique_keys(&sales_documents, "sales document types")?;
    unique_keys(&sales_subjournals, "sales subjournals")?;
    unique_keys(&sales_accounts, "sales accounts")?;

    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let columns = columns(&headers)?;
    let mut groups = Vec::<(String, String, String, Vec<csv::StringRecord>)>::new();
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
        groups[index].3.push(record);
    }

    let mut output = Vec::new();
    let mut document_keys = HashSet::new();
    for (date, subjournal, voucher, rows) in groups {
        if !comprobantes::valid_date(&date) {
            return Err(
                format!("journal voucher {subjournal}/{voucher} has an invalid date").into(),
            );
        }
        if date.get(..7) != Some(selection.month) {
            continue;
        }
        if rows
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
        let row = make_register_row(
            &date,
            &subjournal,
            &voucher,
            &rows,
            &columns,
            &receivable_accounts,
            &sales_documents,
            &sales_subjournals,
            &sales_accounts,
        )?;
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
        };
        if states.insert(key, state).is_some() {
            return Err(format!("status row {row_number} duplicates a voucher").into());
        }
    }
    Ok(states)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    let bytes = selection.month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&selection.month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM format".into());
    }
    if selection.recalculate_base != "N" {
        return Err("CTREGV11 currently supports only RECALCULATE_BASE=N; the legacy recalculation formula is not recovered".into());
    }
    if !selection.cents_adjustment.trim().is_empty() {
        return Err(
            "centavos adjustment cannot be applied because CTREGV11 supports only RECALCULATE_BASE=N"
                .into(),
        );
    }
    Ok(())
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
            (false, "EXONERADA" | "INAFECTA") => &mut unaffected_base,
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
    if base <= 0 || detail_base != base {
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
