use crate::{
    contabilidad::comprobantes,
    contabilidad::importes::{cents, money},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const LEGACY_HEADERS: [&str; 42] = [
    "declaration_period",
    "rectified_period",
    "original_subjournal",
    "original_voucher",
    "sequence_type",
    "sequence",
    "document_type",
    "series",
    "document_number",
    "dua_year",
    "document_date",
    "due_date",
    "identity_type",
    "identity_number",
    "supplier_name",
    "purchase_column",
    "currency",
    "taxable_base_1",
    "igv_1",
    "taxable_base_2",
    "igv_2",
    "taxable_base_3",
    "igv_3",
    "unaffected_amount",
    "isc",
    "other_taxes",
    "icbper",
    "total_amount",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "non_domiciled_payment_document",
    "detraction_date",
    "detraction_certificate_number",
    "retention",
    "state",
    "goods_service_type",
    "payment_method",
    "contract_project",
    "parity",
];
const HEADERS: [&str; 43] = [
    "declaration_period",
    "rectified_period",
    "original_subjournal",
    "original_voucher",
    "sequence_type",
    "sequence",
    "document_type",
    "series",
    "document_number",
    "dua_year",
    "document_date",
    "due_date",
    "identity_type",
    "identity_number",
    "supplier_name",
    "purchase_column",
    "currency",
    "taxable_base_1",
    "igv_1",
    "taxable_base_2",
    "igv_2",
    "taxable_base_3",
    "igv_3",
    "unaffected_amount",
    "isc",
    "other_taxes",
    "icbper",
    "total_amount",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "non_domiciled_payment_document",
    "detraction_date",
    "detraction_certificate_number",
    "retention",
    "state",
    "goods_service_type",
    "payment_method",
    "contract_project",
    "parity",
    "reference_customs_office",
];

const DECLARATION_PERIOD: usize = 0;
const RECTIFIED_PERIOD: usize = 1;
const ORIGINAL_SUBJOURNAL: usize = 2;
const ORIGINAL_VOUCHER: usize = 3;
const SEQUENCE_TYPE: usize = 4;
const SEQUENCE: usize = 5;
const DOCUMENT_TYPE: usize = 6;
const SERIES: usize = 7;
const DOCUMENT_NUMBER: usize = 8;
const DUA_YEAR: usize = 9;
const DOCUMENT_DATE: usize = 10;
const DUE_DATE: usize = 11;
const IDENTITY_TYPE: usize = 12;
const IDENTITY_NUMBER: usize = 13;
const SUPPLIER_NAME: usize = 14;
const PURCHASE_COLUMN: usize = 15;
const CURRENCY: usize = 16;
const TAXABLE_BASE_1: usize = 17;
const IGV_1: usize = 18;
const TAXABLE_BASE_2: usize = 19;
const IGV_2: usize = 20;
const TAXABLE_BASE_3: usize = 21;
const IGV_3: usize = 22;
const UNAFFECTED_AMOUNT: usize = 23;
const ISC: usize = 24;
const OTHER_TAXES: usize = 25;
const ICBPER: usize = 26;
const TOTAL_AMOUNT: usize = 27;
const EXCHANGE_RATE: usize = 28;
const REFERENCE_DATE: usize = 29;
const REFERENCE_TYPE: usize = 30;
const REFERENCE_SERIES: usize = 31;
const REFERENCE_NUMBER: usize = 32;
const NON_DOMICILED_PAYMENT_DOCUMENT: usize = 33;
const DETRACTION_DATE: usize = 34;
const DETRACTION_CERTIFICATE_NUMBER: usize = 35;
const RETENTION: usize = 36;
const STATE: usize = 37;
const GOODS_SERVICE_TYPE: usize = 38;
const PAYMENT_METHOD: usize = 39;
const CONTRACT_PROJECT: usize = 40;
const PARITY: usize = 41;
const REFERENCE_CUSTOMS_OFFICE: usize = 42;

type Key = (String, String, String, String, String);
type Records = BTreeMap<Key, Vec<String>>;

pub struct Selection<'a> {
    pub rectified_period: &'a str,
    pub original_subjournal: &'a str,
    pub original_voucher: &'a str,
    pub sequence_type: &'a str,
    pub sequence: &'a str,
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&Records::new(), out)
}

pub fn listar(
    path: &Path,
    rectified_period: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if let Some(period) = rectified_period {
        validate_period(period)?;
    }
    let records = read(path)?;
    let filtered = records
        .into_iter()
        .filter(|((period, _, _, _, _), _)| {
            rectified_period.is_none_or(|selected| selected == period)
        })
        .collect();
    write(&filtered, out)
}

pub fn buscar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("search query must not be empty".into());
    }
    let records = read(path)?
        .into_iter()
        .filter(|(_, row)| {
            row.iter()
                .any(|field| field.to_lowercase().contains(&needle))
        })
        .collect();
    write(&records, out)
}

pub fn consultar(
    path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = parse_selection(&selection)?;
    let records = read(path)?;
    let row = records
        .get(&key)
        .ok_or("additional purchase record not found")?;
    write(&Records::from([(key, row.clone())]), out)
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    let key = key(&row);
    if records.contains_key(&key) {
        return Err("additional purchase record already exists".into());
    }
    records.insert(key, row);
    write(&records, out)
}

pub fn modificar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    let key = key(&row);
    if !records.contains_key(&key) {
        return Err("additional purchase record not found".into());
    }
    records.insert(key, row);
    write(&records, out)
}

pub fn eliminar(
    path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut records = read(path)?;
    let key = parse_selection(&selection)?;
    if records.remove(&key).is_none() {
        return Err("additional purchase record not found".into());
    }
    write(&records, out)
}

fn read(path: &Path) -> Result<Records, Box<dyn Error>> {
    read_records(&fs::read(path)?)
}

fn read_entry(path: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut records = read_records(&data)?;
    if records.len() != 1 {
        return Err("entry CSV must contain exactly one record".into());
    }
    Ok(records.pop_first().expect("one record was checked").1)
}

fn read_records(data: &[u8]) -> Result<Records, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let has_reference_customs_office = headers.iter().eq(HEADERS);
    if !has_reference_customs_office && headers.iter().ne(LEGACY_HEADERS) {
        return Err(format!(
            "additional purchase CSV columns must be {} or {}",
            LEGACY_HEADERS.join(","),
            HEADERS.join(","),
        )
        .into());
    }
    let mut records = Records::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        let mut row: Vec<_> = record.iter().map(|field| field.trim().to_owned()).collect();
        if !has_reference_customs_office {
            row.push(String::new());
        }
        validate_row(&mut row).map_err(|error| format!("row {row_number}: {error}"))?;
        let key = key(&row);
        if records.insert(key, row).is_some() {
            return Err(format!("row {row_number}: duplicate additional purchase record").into());
        }
    }
    Ok(records)
}

fn validate_row(row: &mut [String]) -> Result<(), Box<dyn Error>> {
    if row.len() != HEADERS.len() {
        return Err("additional purchase row has the wrong number of columns".into());
    }
    validate_period(&row[DECLARATION_PERIOD])?;
    required(&row[ORIGINAL_SUBJOURNAL], "original voucher subjournal")?;
    validate_text(&row[ORIGINAL_SUBJOURNAL], "original subjournal", 2)?;
    required(&row[ORIGINAL_VOUCHER], "original voucher")?;
    validate_text(&row[ORIGINAL_VOUCHER], "original voucher", 40)?;
    if row[SEQUENCE_TYPE].is_empty() {
        row[SEQUENCE_TYPE] = "M".to_owned();
    }
    if !matches!(row[SEQUENCE_TYPE].as_str(), "A" | "C" | "M") {
        return Err("sequence type must be A, C, or M; M is the manual default".into());
    }
    required(&row[SEQUENCE], "original sequence")?;
    validate_text(&row[SEQUENCE], "sequence", 10)?;
    required(&row[DOCUMENT_TYPE], "document type")?;
    required(&row[SERIES], "document series")?;
    required(&row[DOCUMENT_NUMBER], "document number")?;
    required(&row[IDENTITY_TYPE], "supplier identity type")?;
    if !matches!(
        row[IDENTITY_TYPE].as_str(),
        "0" | "1" | "2" | "3" | "4" | "6" | "7"
    ) {
        return Err("supplier identity type must be one of the supported document codes".into());
    }
    required(&row[IDENTITY_NUMBER], "supplier identity number")?;
    required(&row[SUPPLIER_NAME], "supplier name")?;
    required(&row[PURCHASE_COLUMN], "purchase column")?;
    if !matches!(row[CURRENCY].as_str(), "MN" | "US") {
        return Err("declaration currency must be MN or US".into());
    }
    if row[STATE].is_empty() {
        row[STATE] = "9".to_owned();
    }
    if row[STATE] != "9" {
        return Err("additional purchase records must use state 9 (correction)".into());
    }
    if row[RETENTION].is_empty() {
        row[RETENTION] = "0".to_owned();
    }
    if !matches!(row[RETENTION].as_str(), "0" | "1") {
        return Err("retention must be 0 (not affected) or 1 (affected)".into());
    }

    for (index, max_chars) in [
        (DOCUMENT_TYPE, 2),
        (SERIES, 20),
        (DOCUMENT_NUMBER, 20),
        (DUA_YEAR, 4),
        (IDENTITY_TYPE, 1),
        (IDENTITY_NUMBER, 15),
        (SUPPLIER_NAME, 60),
        (PURCHASE_COLUMN, 1),
        (REFERENCE_TYPE, 2),
        (REFERENCE_SERIES, 20),
        (REFERENCE_NUMBER, 20),
        (REFERENCE_CUSTOMS_OFFICE, 3),
        (NON_DOMICILED_PAYMENT_DOCUMENT, 20),
        (DETRACTION_CERTIFICATE_NUMBER, 20),
        (GOODS_SERVICE_TYPE, 40),
        (PAYMENT_METHOD, 1),
        (CONTRACT_PROJECT, 12),
    ] {
        validate_text(&row[index], HEADERS[index], max_chars)?;
    }

    validate_period_date(
        &row[DOCUMENT_DATE],
        &row[DECLARATION_PERIOD],
        "document date",
    )?;
    validate_optional_date(&row[DUE_DATE], "due date")?;
    if row[DOCUMENT_TYPE] == "14" && !row[DUE_DATE].is_empty() {
        validate_period_date(&row[DUE_DATE], &row[DECLARATION_PERIOD], "due date")?;
    }
    let rectified_period = row[DOCUMENT_DATE][..7].to_owned();
    if !row[RECTIFIED_PERIOD].is_empty() && row[RECTIFIED_PERIOD] != rectified_period {
        return Err("rectified period must match the document date".into());
    }
    row[RECTIFIED_PERIOD] = rectified_period;

    let mut total = 0_i128;
    for index in [
        TAXABLE_BASE_1,
        IGV_1,
        TAXABLE_BASE_2,
        IGV_2,
        TAXABLE_BASE_3,
        IGV_3,
        UNAFFECTED_AMOUNT,
        ISC,
        OTHER_TAXES,
        ICBPER,
    ] {
        let value = parse_amount(&row[index], HEADERS[index])?;
        total = total
            .checked_add(value)
            .ok_or("additional purchase total overflow")?;
        row[index] = money(value);
    }
    if !row[TOTAL_AMOUNT].is_empty() && parse_amount(&row[TOTAL_AMOUNT], "total amount")? != total {
        return Err("total amount must equal the sum of the purchase components".into());
    }
    row[TOTAL_AMOUNT] = money(total);

    if !row[EXCHANGE_RATE].is_empty() {
        if !crate::contabilidad::tipo_cambio::positive_decimal(&row[EXCHANGE_RATE]) {
            return Err(
                "exchange rate must be a positive decimal with at most seven fractional digits"
                    .into(),
            );
        }
    }
    for (index, label) in [
        (REFERENCE_DATE, "reference date"),
        (DETRACTION_DATE, "detraction date"),
    ] {
        validate_optional_date(&row[index], label)?;
    }
    let has_reference = [
        REFERENCE_DATE,
        REFERENCE_TYPE,
        REFERENCE_SERIES,
        REFERENCE_NUMBER,
        REFERENCE_CUSTOMS_OFFICE,
    ]
    .iter()
    .any(|index| !row[*index].is_empty());
    if matches!(row[DOCUMENT_TYPE].as_str(), "07" | "08") {
        if [
            REFERENCE_DATE,
            REFERENCE_TYPE,
            REFERENCE_SERIES,
            REFERENCE_NUMBER,
        ]
        .iter()
        .any(|index| row[*index].is_empty())
        {
            return Err("credit and debit notes require the referenced document fields".into());
        }
    } else if has_reference
        && [
            REFERENCE_DATE,
            REFERENCE_TYPE,
            REFERENCE_SERIES,
            REFERENCE_NUMBER,
        ]
        .iter()
        .any(|index| row[*index].is_empty())
    {
        return Err("reference fields must be provided together".into());
    }
    if matches!(row[REFERENCE_TYPE].as_str(), "50" | "52")
        && row[REFERENCE_CUSTOMS_OFFICE].is_empty()
    {
        return Err("DUA and DSI references require a customs office code".into());
    }
    if row[PARITY] != "" && row[PARITY] != "partial" {
        return Err("parity must be blank or partial".into());
    }
    row[PARITY] = "partial".to_owned();
    Ok(())
}

fn validate_period_date(date: &str, period: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(date) {
        return Err(format!("{label} must be a valid YYYY-MM-DD date").into());
    }
    if date
        .get(..7)
        .is_none_or(|date_period| date_period >= period)
    {
        return Err(format!("{label} must precede the declaration period").into());
    }
    Ok(())
}

fn validate_optional_date(date: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if !date.is_empty() && !comprobantes::valid_date(date) {
        return Err(format!("{label} must be a valid YYYY-MM-DD date").into());
    }
    Ok(())
}

fn validate_period(period: &str) -> Result<(), Box<dyn Error>> {
    if period.len() != 7
        || period.as_bytes()[4] != b'-'
        || !period
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{period}-01"))
    {
        return Err(format!("invalid declaration period {period}").into());
    }
    Ok(())
}

fn validate_text(value: &str, label: &str, max_chars: usize) -> Result<(), Box<dyn Error>> {
    if value.chars().count() > max_chars
        || value
            .chars()
            .any(|character| character == '|' || character.is_control())
    {
        return Err(
            format!("{label} is too long or contains a delimiter/control character").into(),
        );
    }
    Ok(())
}

fn required(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() {
        return Err(format!("{label} is required").into());
    }
    Ok(())
}

fn parse_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| format!("invalid {label}: {error}").into())
    }
}

fn key(row: &[String]) -> Key {
    (
        row[RECTIFIED_PERIOD].clone(),
        row[ORIGINAL_SUBJOURNAL].clone(),
        row[ORIGINAL_VOUCHER].clone(),
        row[SEQUENCE_TYPE].clone(),
        row[SEQUENCE].clone(),
    )
}

fn parse_selection(selection: &Selection<'_>) -> Result<Key, Box<dyn Error>> {
    validate_period(selection.rectified_period)?;
    required(selection.original_subjournal, "original voucher subjournal")?;
    validate_text(selection.original_subjournal, "original subjournal", 2)?;
    required(selection.original_voucher, "original voucher")?;
    validate_text(selection.original_voucher, "original voucher", 40)?;
    if !matches!(selection.sequence_type, "A" | "C" | "M") {
        return Err("sequence type must be A, C, or M; M is the manual default".into());
    }
    required(selection.sequence, "original sequence")?;
    validate_text(selection.sequence, "sequence", 10)?;
    Ok((
        selection.rectified_period.to_owned(),
        selection.original_subjournal.to_owned(),
        selection.original_voucher.to_owned(),
        selection.sequence_type.to_owned(),
        selection.sequence.to_owned(),
    ))
}

fn write<W: Write>(records: &Records, out: W) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in records.values() {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
