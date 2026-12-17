use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, tipo_cambio},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 31] = [
    "declaration_period",
    "voucher_subjournal",
    "voucher",
    "sequence_type",
    "sequence",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "document_date",
    "due_date",
    "rectified_period",
    "identity_type",
    "customer_name",
    "currency",
    "isc",
    "export_value",
    "igv",
    "taxable_base",
    "other_taxes",
    "exempt",
    "unaffected",
    "total_amount",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "state",
    "parity",
    "customer_identity_number",
];

const DECLARATION_PERIOD: usize = 0;
const VOUCHER_SUBJOURNAL: usize = 1;
const VOUCHER: usize = 2;
const SEQUENCE_TYPE: usize = 3;
const SEQUENCE: usize = 4;
const DOCUMENT_TYPE: usize = 5;
const SERIES: usize = 6;
const DOCUMENT_NUMBER: usize = 7;
const DOCUMENT_NUMBER_END: usize = 8;
const DOCUMENT_DATE: usize = 9;
const DUE_DATE: usize = 10;
const RECTIFIED_PERIOD: usize = 11;
const IDENTITY_TYPE: usize = 12;
const CUSTOMER_NAME: usize = 13;
const CURRENCY: usize = 14;
const ISC: usize = 15;
const EXPORT_VALUE: usize = 16;
const IGV: usize = 17;
const TAXABLE_BASE: usize = 18;
const OTHER_TAXES: usize = 19;
const EXEMPT: usize = 20;
const UNAFFECTED: usize = 21;
const TOTAL_AMOUNT: usize = 22;
const EXCHANGE_RATE: usize = 23;
const REFERENCE_DATE: usize = 24;
const REFERENCE_TYPE: usize = 25;
const REFERENCE_SERIES: usize = 26;
const REFERENCE_NUMBER: usize = 27;
const STATE: usize = 28;
const PARITY: usize = 29;
const CUSTOMER_IDENTITY_NUMBER: usize = 30;

type Key = (String, String, String, String, String);
type Records = BTreeMap<Key, Vec<String>>;

pub struct Selection<'a> {
    pub declaration_period: &'a str,
    pub voucher_subjournal: &'a str,
    pub voucher: &'a str,
    pub sequence_type: &'a str,
    pub sequence: &'a str,
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&Records::new(), out)
}

pub fn listar(
    path: &Path,
    declaration_period: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if let Some(period) = declaration_period {
        validate_period(period)?;
    }
    let records = read(path)?;
    let filtered = records
        .into_iter()
        .filter(|((period, _, _, _, _), _)| {
            declaration_period.is_none_or(|selected| selected == period)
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
        .ok_or("additional sales record not found")?;
    write(&Records::from([(key, row.clone())]), out)
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    let key = key(&row);
    if records.contains_key(&key) {
        return Err("additional sales record already exists".into());
    }
    records.insert(key, row);
    write(&records, out)
}

pub fn modificar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut records = read(path)?;
    let row = read_entry(entry_path)?;
    let key = key(&row);
    if !records.contains_key(&key) {
        return Err("additional sales record not found".into());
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
        return Err("additional sales record not found".into());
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
    let legacy_headers = headers
        .iter()
        .eq(HEADERS.iter().take(CUSTOMER_IDENTITY_NUMBER).copied());
    if !legacy_headers && headers.iter().ne(HEADERS) {
        return Err(format!("additional sales CSV columns must be {}", HEADERS.join(",")).into());
    }
    let mut records = Records::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        let mut row: Vec<_> = record.iter().map(|field| field.trim().to_owned()).collect();
        if legacy_headers {
            row.push(String::new());
        }
        validate_row(&mut row).map_err(|error| format!("row {row_number}: {error}"))?;
        let key = key(&row);
        if records.insert(key.clone(), row).is_some() {
            return Err(format!("row {row_number}: duplicate additional sales record").into());
        }
    }
    Ok(records)
}

fn validate_row(row: &mut [String]) -> Result<(), Box<dyn Error>> {
    if row.len() != HEADERS.len() {
        return Err("additional sales row has the wrong number of columns".into());
    }
    validate_period(&row[DECLARATION_PERIOD])?;
    if !matches!(row[VOUCHER_SUBJOURNAL].as_str(), "05" | "06") {
        return Err("voucher subjournal must be 05 or 06".into());
    }
    required(&row[VOUCHER], "voucher")?;
    if row[SEQUENCE_TYPE].is_empty() {
        row[SEQUENCE_TYPE] = "M".to_owned();
    }
    if row[SEQUENCE_TYPE].len() != 1
        || !row[SEQUENCE_TYPE]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("sequence type must be one letter or digit; M is the manual default".into());
    }
    required(&row[SEQUENCE], "sequence")?;
    required(&row[DOCUMENT_TYPE], "document type")?;
    required(&row[SERIES], "document series")?;
    required(&row[DOCUMENT_NUMBER], "document number")?;
    required(&row[IDENTITY_TYPE], "customer identity type")?;
    required(&row[CUSTOMER_NAME], "customer name")?;
    if !matches!(row[CURRENCY].as_str(), "MN" | "US") {
        return Err("declaration currency must be MN or US".into());
    }
    for index in [
        DOCUMENT_TYPE,
        VOUCHER,
        SERIES,
        DOCUMENT_NUMBER,
        DOCUMENT_NUMBER_END,
        SEQUENCE,
        IDENTITY_TYPE,
        CUSTOMER_NAME,
        CUSTOMER_IDENTITY_NUMBER,
        REFERENCE_TYPE,
        REFERENCE_SERIES,
        REFERENCE_NUMBER,
    ] {
        validate_text(&row[index], HEADERS[index])?;
    }
    if !row[CUSTOMER_IDENTITY_NUMBER].is_empty() {
        validate_customer_identity(&row[IDENTITY_TYPE], &row[CUSTOMER_IDENTITY_NUMBER])
            .map_err(|error| format!("row customer identity: {error}"))?;
    }

    validate_period_date(
        &row[DOCUMENT_DATE],
        &row[DECLARATION_PERIOD],
        "document date",
    )?;
    validate_period_date(&row[DUE_DATE], &row[DECLARATION_PERIOD], "due date")?;
    let rectified_period = row[DOCUMENT_DATE][..7].to_owned();
    if !row[RECTIFIED_PERIOD].is_empty() && row[RECTIFIED_PERIOD] != rectified_period {
        return Err("rectified period must match the document date".into());
    }
    row[RECTIFIED_PERIOD] = rectified_period;

    let mut total = 0_i128;
    for index in [
        ISC,
        EXPORT_VALUE,
        IGV,
        TAXABLE_BASE,
        OTHER_TAXES,
        EXEMPT,
        UNAFFECTED,
    ] {
        let value = parse_amount(&row[index], HEADERS[index])?;
        total = total
            .checked_add(value)
            .ok_or("additional sales total overflow")?;
        row[index] = money(value);
    }
    if !row[TOTAL_AMOUNT].is_empty() {
        let supplied = parse_amount(&row[TOTAL_AMOUNT], "total amount")?;
        if supplied != total {
            return Err("total amount must equal the sum of the sales components".into());
        }
    }
    row[TOTAL_AMOUNT] = money(total);

    if !row[EXCHANGE_RATE].is_empty() {
        tipo_cambio::rate_units(&row[EXCHANGE_RATE])?;
    }
    let has_reference = [
        REFERENCE_DATE,
        REFERENCE_TYPE,
        REFERENCE_SERIES,
        REFERENCE_NUMBER,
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
        if !comprobantes::valid_date(&row[REFERENCE_DATE]) {
            return Err("reference date must be a valid YYYY-MM-DD date".into());
        }
    } else if has_reference {
        if row[REFERENCE_DATE].is_empty()
            || row[REFERENCE_TYPE].is_empty()
            || row[REFERENCE_SERIES].is_empty()
            || row[REFERENCE_NUMBER].is_empty()
        {
            return Err("reference fields must be provided together".into());
        }
        if !comprobantes::valid_date(&row[REFERENCE_DATE]) {
            return Err("reference date must be a valid YYYY-MM-DD date".into());
        }
    }
    if !matches!(row[STATE].as_str(), "8" | "9") {
        return Err("state must be 8 (omission) or 9 (correction)".into());
    }
    if !row[PARITY].is_empty() && row[PARITY] != "partial" {
        return Err("parity must be blank or partial".into());
    }
    row[PARITY] = "partial".to_owned();
    Ok(())
}

pub(crate) fn validate_customer_identity(
    identity_type: &str,
    identity_number: &str,
) -> Result<(), String> {
    let expected_length = match identity_type {
        "1" => 8,
        "6" => 11,
        _ => return Err("customer identity type must be 1 (DNI) or 6 (RUC)".into()),
    };
    if identity_number.len() != expected_length
        || !identity_number.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!(
            "customer identity type {identity_type} requires {expected_length} digits"
        ));
    }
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

fn validate_text(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.chars().count() > 100
        || value
            .chars()
            .any(|character| character == '|' || character.is_control())
    {
        return Err(
            format!("{label} is too long or contains a PLE delimiter/control character").into(),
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
        row[DECLARATION_PERIOD].clone(),
        row[VOUCHER_SUBJOURNAL].clone(),
        row[VOUCHER].clone(),
        row[SEQUENCE_TYPE].clone(),
        row[SEQUENCE].clone(),
    )
}

fn parse_selection(selection: &Selection<'_>) -> Result<Key, Box<dyn Error>> {
    validate_period(selection.declaration_period)?;
    if !matches!(selection.voucher_subjournal, "05" | "06") {
        return Err("voucher subjournal must be 05 or 06".into());
    }
    required(selection.voucher, "voucher")?;
    if selection.sequence_type.len() != 1
        || !selection
            .sequence_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("sequence type must be one letter or digit; M is the manual default".into());
    }
    required(selection.sequence, "sequence")?;
    Ok((
        selection.declaration_period.to_owned(),
        selection.voucher_subjournal.to_owned(),
        selection.voucher.to_owned(),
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
