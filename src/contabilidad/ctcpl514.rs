use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctcpl510, ctple, ctregv12},
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) const HEADERS: [&str; 35] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "customer_identity_type",
    "customer_identity_number",
    "customer_name",
    "export_value",
    "taxable_base",
    "base_discount",
    "igv",
    "igv_discount",
    "exempt",
    "unaffected",
    "isc",
    "rice_base",
    "rice_igv",
    "icbper",
    "other_taxes",
    "total",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "contract",
    "exchange_rate_error",
    "payment_method_indicator",
    "state",
];

const SIMPLIFIED_HEADERS: [&str; 26] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "customer_identity_type",
    "customer_identity_number",
    "customer_name",
    "taxable_base",
    "igv",
    "icbper",
    "other_taxes",
    "total",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "exchange_rate_error",
    "payment_method_indicator",
    "state",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Regimen {
    General,
    Rer,
}

struct VoucherReference {
    operation_number: String,
    entry_number: String,
}

pub(crate) fn emitir_con_regimen(
    sales_register: &Path,
    voucher_map: &Path,
    additions: &Path,
    month: &str,
    company_ruc: &str,
    output_dir: &Path,
    regimen: Regimen,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, company_ruc)?;
    let rows = period_records(sales_register, voucher_map, additions, month, regimen)?;
    write_outputs(
        output_dir,
        month,
        company_ruc,
        "00140100001",
        &HEADERS,
        &rows,
        out,
    )
}

pub(crate) fn emitir_simplificado_con_regimen(
    sales_register: &Path,
    voucher_map: &Path,
    additions: &Path,
    month: &str,
    company_ruc: &str,
    output_dir: &Path,
    regimen: Regimen,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, company_ruc)?;
    let source_rows = period_records(sales_register, voucher_map, additions, month, regimen)?;
    let rows = source_rows
        .iter()
        .map(|row| simplified_record(row))
        .collect::<Result<Vec<_>, _>>()?;
    write_outputs(
        output_dir,
        month,
        company_ruc,
        "00140200001",
        &SIMPLIFIED_HEADERS,
        &rows,
        out,
    )
}

pub(crate) fn period_records(
    sales_register: &Path,
    voucher_map: &Path,
    additions: &Path,
    month: &str,
    regimen: Regimen,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let references = load_voucher_references(voucher_map, regimen)?;
    let archive = ctregv12::leer(sales_register)?;
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name).ok_or_else(|| format!("sales archive is missing {name}").into())
    };
    let archive_date = index("VT_FECCOM")?;
    let archive_subjournal = index("VT_SUBDIA")?;
    let archive_voucher = index("VT_COMPRO")?;
    let archive_currency = index("VT_CODMON")?;
    let archive_sequence = index("VT_CSECUE")?;
    let mut rows = Vec::<Vec<String>>::new();
    let mut unique_entries = HashSet::new();

    for (row_number, row) in archive.iter().enumerate() {
        let journal_date = &row[archive_date];
        if !journal_date.starts_with(&format!("{month}-")) {
            continue;
        }
        if !comprobantes::valid_date(journal_date) {
            return Err(format!(
                "sales archive row {} has an invalid voucher date",
                row_number + 2
            )
            .into());
        }
        if !matches!(row[archive_currency].as_str(), "MN" | "US") {
            return Err(format!(
                "sales archive row {} uses unsupported currency {}",
                row_number + 2,
                row[archive_currency]
            )
            .into());
        }
        let key = (
            row[archive_subjournal].clone(),
            row[archive_voucher].clone(),
        );
        let reference = references.get(&key);
        if regimen == Regimen::General && reference.is_none() {
            return Err(format!(
                "sales archive row {} has no voucher mapping for {}/{}",
                row_number + 2,
                key.0,
                key.1
            )
            .into());
        }
        let output = make_record(
            row,
            reference,
            &row[archive_sequence],
            month,
            row_number + 2,
            regimen,
        )?;
        let record_key = (output[0].clone(), output[1].clone(), output[2].clone());
        if !unique_entries.insert(record_key) {
            return Err(format!(
                "sales archive row {} duplicates a PLE CUO and entry number",
                row_number + 2
            )
            .into());
        }
        rows.push(output);
    }

    for (row, row_number) in additional_records(additions, month, &references, &archive, regimen)? {
        let record_key = (row[0].clone(), row[1].clone(), row[2].clone());
        if !unique_entries.insert(record_key) {
            return Err(format!(
                "CTCPL510 row {row_number} duplicates a PLE period, CUO, and entry number"
            )
            .into());
        }
        rows.push(row);
    }

    Ok(rows)
}

fn load_voucher_references(
    path: &Path,
    regimen: Regimen,
) -> Result<BTreeMap<(String, String), VoucherReference>, Box<dyn Error>> {
    if regimen == Regimen::Rer && path == Path::new("-") {
        return Ok(BTreeMap::new());
    }
    let data = fs::read(path)?;
    if regimen == Regimen::General {
        return Ok(ctple::load_voucher_references(&data)?
            .into_iter()
            .map(|(key, reference)| {
                (
                    key,
                    VoucherReference {
                        operation_number: reference.cuo,
                        entry_number: reference.entry_number,
                    },
                )
            })
            .collect());
    }

    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let cuo = column(&headers, "cuo")?;
    let entry_number = headers.iter().position(|header| header == "entry_number");
    let mut references = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let get = |index: usize, name: &str| {
            row.get(index)
                .ok_or_else(|| format!("voucher mapping row {row_number} is missing {name}"))
        };
        let key = (
            get(subjournal, "subjournal")?.to_owned(),
            get(voucher, "voucher")?.to_owned(),
        );
        if key.0.trim().is_empty() || key.1.trim().is_empty() {
            return Err(format!("voucher mapping row {row_number} has no key").into());
        }
        let cuo_value = get(cuo, "cuo")?.to_owned();
        if cuo_value.chars().count() > 40 || cuo_value.contains('&') {
            return Err(format!(
                "voucher mapping row {row_number} has an invalid CUO or monthly number"
            )
            .into());
        }
        let entry_value = entry_number
            .and_then(|index| row.get(index))
            .unwrap_or_default()
            .to_owned();
        if references
            .insert(
                key,
                VoucherReference {
                    operation_number: cuo_value,
                    entry_number: entry_value,
                },
            )
            .is_some()
        {
            return Err(format!("voucher mapping row {row_number} duplicates a key").into());
        }
    }
    Ok(references)
}

fn is_ple_correction_entry_number(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=10).contains(&bytes.len())
        && matches!(bytes.first(), Some(b'A' | b'M' | b'C'))
        && bytes[1..].iter().all(u8::is_ascii_alphanumeric)
}

pub(crate) fn write_outputs(
    output_dir: &Path,
    month: &str,
    company_ruc: &str,
    format_code: &str,
    headers: &[&str],
    rows: &[Vec<String>],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }
    let review = review_csv(rows, headers)?;
    let text = ple_text(rows)?;
    let period = month.replace('-', "");
    let has_information = if rows.is_empty() { "0" } else { "1" };
    let filename = format!("LE{company_ruc}{period}{format_code}{has_information}11.TXT");
    let text_path = output_dir.join(&filename);
    let review_path = output_dir.join(filename.replace(".TXT", "-review.csv"));
    write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

fn simplified_record(source: &[String]) -> Result<Vec<String>, Box<dyn Error>> {
    if source.len() != HEADERS.len() {
        return Err("CTCPL514 source record has an invalid field count".into());
    }
    for (index, field) in [
        (12, "export value"),
        (14, "base discount"),
        (16, "IGV discount"),
        (17, "exempt sales"),
        (18, "unaffected sales"),
        (19, "ISC"),
        (20, "rice base"),
        (21, "rice IGV"),
    ] {
        if source[index] != "0.00" {
            return Err(format!(
                "PLE 14.2 has no {field} field for CUO {} entry {}",
                source[1], source[2]
            )
            .into());
        }
    }

    let indexes = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33,
        34,
    ];
    let row = indexes
        .into_iter()
        .map(|index| source[index].clone())
        .collect::<Vec<_>>();
    validate_simplified_record(&row)
        .map_err(|error| format!("PLE 14.2 CUO {} entry {}: {error}", row[1], row[2]))?;
    Ok(row)
}

fn validate_simplified_record(row: &[String]) -> Result<(), String> {
    if row.len() != SIMPLIFIED_HEADERS.len() {
        return Err(format!(
            "PLE 14.2 record must have {} fields",
            SIMPLIFIED_HEADERS.len()
        ));
    }
    for (index, value) in row.iter().enumerate() {
        if value
            .chars()
            .any(|character| matches!(character, '|' | '\r' | '\n'))
        {
            return Err(format!(
                "PLE 14.2 field {} contains a forbidden character",
                index + 1
            ));
        }
    }
    if row[1].is_empty() || row[1].chars().count() > 40 || row[2].len() > 10 {
        return Err("PLE CUO or entry number has an invalid length".into());
    }
    if !matches!(row[17].as_str(), "PEN" | "USD") {
        return Err("PLE 14.2 currency must be PEN or USD".into());
    }
    let exchange_rate = ple_exchange_rate(&row[18]).map_err(|error| error.to_string())?;
    if row[18] != exchange_rate {
        return Err("PLE exchange rate must use one integer and exactly three decimals".into());
    }
    if row[6].is_empty()
        || row[6].chars().count() > 20
        || row[7].is_empty()
        || row[7].chars().count() > 20
        || row[8].chars().count() > 20
    {
        return Err("invoice series or number has an invalid length".into());
    }
    if row[10].chars().count() > 15 || row[11].chars().count() > 100 {
        return Err("customer identity or name exceeds the PLE field length".into());
    }
    if matches!(row[5].as_str(), "07" | "08") && row[19..23].iter().any(|field| field.is_empty()) {
        return Err("PLE 14.2 notes require all referenced document fields".into());
    }
    Ok(())
}

pub(crate) fn validate_selection(month: &str, company_ruc: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM format".into());
    }
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    Ok(())
}

fn additional_records(
    path: &Path,
    month: &str,
    references: &BTreeMap<(String, String), VoucherReference>,
    archive: &[Vec<String>],
    regimen: Regimen,
) -> Result<Vec<(Vec<String>, usize)>, Box<dyn Error>> {
    if path == Path::new("-") {
        return Err("provide SALES_ADDITIONS.csv so the selected period can be checked".into());
    }
    let mut listing = Vec::new();
    ctcpl510::listar(path, Some(month), &mut listing)?;
    let mut reader = csv::Reader::from_reader(listing.as_slice());
    let headers = reader.headers()?.clone();
    let addition_column =
        |name: &str| -> Result<usize, Box<dyn Error>> { Ok(column(&headers, name)?) };
    let declaration_period = addition_column("declaration_period")?;
    let voucher_subjournal = addition_column("voucher_subjournal")?;
    let voucher = addition_column("voucher")?;
    let sequence_type = addition_column("sequence_type")?;
    let sequence = addition_column("sequence")?;
    let document_type = addition_column("document_type")?;
    let series = addition_column("series")?;
    let document_number = addition_column("document_number")?;
    let identity_type_column = addition_column("identity_type")?;
    let identity_number_column = headers
        .iter()
        .position(|header| header == "customer_identity_number");
    let archive_column = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name).ok_or_else(|| format!("sales archive is missing {name}").into())
    };
    let archive_subjournal = archive_column("VT_SUBDIA")?;
    let archive_voucher = archive_column("VT_COMPRO")?;
    let archive_sequence_type = archive_column("VT_XTIPO")?;
    let archive_sequence = archive_column("VT_CSECUE")?;
    let archive_document_type = archive_column("VT_TIPDOC")?;
    let archive_series = archive_column("VT_SERDOC")?;
    let archive_document_number = archive_column("VT_NUMDOC")?;
    let archive_identity_number = archive_column("VT_RUC")?;
    let mut output = Vec::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.get(declaration_period) != Some(month) {
            continue;
        }
        let key = (
            record[voucher_subjournal].to_owned(),
            record[voucher].to_owned(),
        );
        let reference = references.get(&key).ok_or_else(|| {
            format!(
                "CTCPL510 row {row_number} has no voucher mapping for {}/{}",
                key.0, key.1
            )
        })?;
        let row_sequence_type = &record[sequence_type];
        let row_sequence = &record[sequence];
        let row_document_type = record
            .get(document_type)
            .ok_or("short CTCPL510 row: document_type")?;
        let row_series = record.get(series).ok_or("short CTCPL510 row: series")?;
        let row_document_number = record
            .get(document_number)
            .ok_or("short CTCPL510 row: document_number")?;
        let explicit_identity = identity_number_column
            .and_then(|index| record.get(index))
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let identity_number = if let Some(identity_number) = explicit_identity {
            identity_number.to_owned()
        } else {
            let matches: Vec<_> = archive
                .iter()
                .filter(|source| {
                    let source_sequence_type = source[archive_sequence_type].trim();
                    let source_sequence_type = if source_sequence_type.is_empty() {
                        "M"
                    } else {
                        source_sequence_type
                    };
                    source[archive_subjournal].trim() == key.0
                        && source[archive_voucher].trim() == key.1
                        && source_sequence_type == row_sequence_type
                        && source[archive_sequence].trim() == row_sequence
                        && source[archive_document_type].trim() == row_document_type
                        && source[archive_series].trim() == row_series
                        && source[archive_document_number].trim() == row_document_number
                })
                .collect();
            let [source] = matches.as_slice() else {
                return Err(format!(
                    "CTCPL510 row {row_number} must identify exactly one matching CTREGV11 document and sequence or provide customer_identity_number"
                )
                .into());
            };
            let identity_number = source[archive_identity_number].trim();
            if identity_number.is_empty() {
                return Err(format!(
                    "CTCPL510 row {row_number} matching CTREGV11 document has no customer identity number"
                )
                .into());
            }
            identity_number.to_owned()
        };
        ctcpl510::validate_customer_identity(
            record
                .get(identity_type_column)
                .ok_or("short CTCPL510 row: identity_type")?,
            &identity_number,
        )
        .map_err(|error| format!("CTCPL510 row {row_number}: {error}"))?;
        let row = make_addition_record(
            &record,
            &headers,
            &identity_number,
            reference,
            month,
            row_number,
            regimen,
        )?;
        output.push((row, row_number));
    }
    Ok(output)
}

fn make_addition_record(
    source: &csv::StringRecord,
    headers: &csv::StringRecord,
    identity_number: &str,
    reference: &VoucherReference,
    month: &str,
    row_number: usize,
    regimen: Regimen,
) -> Result<Vec<String>, Box<dyn Error>> {
    let index = |name: &str| -> Result<usize, Box<dyn Error>> { Ok(column(headers, name)?) };
    let get = |name: &str| -> Result<&str, Box<dyn Error>> {
        let index = index(name)?;
        Ok(source.get(index).ok_or("short CTCPL510 row")?)
    };
    let rectified_period = get("rectified_period")?;
    if rectified_period >= month {
        return Err(format!(
            "CTCPL510 row {row_number} rectified period must precede declaration month {month}"
        )
        .into());
    }

    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = format!("{}00", rectified_period.replace('-', ""));
    record[34] = get("state")?.to_owned();
    record[3] = ddmmyyyy(get("document_date")?)?;
    record[4] = optional_ddmmyyyy(get("due_date")?)?;
    record[5] = get("document_type")?.to_owned();
    record[6] = get("series")?.to_owned();
    record[7] = get("document_number")?.to_owned();
    record[8] = get("document_number_end")?.to_owned();
    record[9] = get("identity_type")?.to_owned();
    record[10] = identity_number.to_owned();
    record[11] = get("customer_name")?.to_owned();
    for (output, input) in [
        (12, "export_value"),
        (13, "taxable_base"),
        (15, "igv"),
        (17, "exempt"),
        (18, "unaffected"),
        (19, "isc"),
        (23, "other_taxes"),
    ] {
        record[output] = money(parse_amount(get(input)?, input)?);
    }
    record[14] = "0.00".to_owned();
    record[16] = "0.00".to_owned();
    record[20] = "0.00".to_owned();
    record[21] = "0.00".to_owned();
    record[22] = "0.00".to_owned();
    record[24] = money(parse_amount(get("total_amount")?, "total amount")?);
    let currency = get("currency")?;
    record[25] = currency_code(currency)?.to_owned();
    record[26] = if currency == "MN" {
        "1.000".to_owned()
    } else {
        ple_exchange_rate(get("exchange_rate")?)?
    };
    record[27] = optional_ddmmyyyy(get("reference_date")?)?;
    record[28] = get("reference_type")?.to_owned();
    record[29] = get("reference_series")?.to_owned();
    record[30] = get("reference_number")?.to_owned();
    assign_voucher_reference(&mut record, reference, regimen)
        .map_err(|error| format!("CTCPL510 row {row_number}: {error}"))?;
    validate_record(&record).map_err(|error| format!("CTCPL510 row {row_number}: {error}"))?;
    Ok(record)
}

fn currency_code(currency: &str) -> Result<&'static str, Box<dyn Error>> {
    match currency {
        "MN" => Ok("PEN"),
        "US" => Ok("USD"),
        _ => Err(format!("unsupported CTCPL510 currency {currency}").into()),
    }
}

fn ple_exchange_rate(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    let (integer, fraction) = value.split_once('.').unwrap_or((value, ""));
    if integer.is_empty()
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(
            "exchange rate must be a positive number with one integer and three decimals".into(),
        );
    }
    let integer: u8 = integer.parse()?;
    if integer > 9 {
        return Err("exchange rate exceeds the PLE field width".into());
    }
    if fraction.len() > 3 && !fraction.as_bytes()[3..].iter().all(|byte| *byte == b'0') {
        return Err("exchange rate has precision beyond the PLE field's three decimals".into());
    }
    let mut fraction = fraction[..fraction.len().min(3)].to_owned();
    while fraction.len() < 3 {
        fraction.push('0');
    }
    if integer == 0 && fraction == "000" {
        return Err("exchange rate must be positive".into());
    }
    Ok(format!("{integer}.{fraction}"))
}

fn make_record(
    source: &[String],
    reference: Option<&VoucherReference>,
    archive_sequence: &str,
    month: &str,
    row_number: usize,
    regimen: Regimen,
) -> Result<Vec<String>, Box<dyn Error>> {
    let get = |name: &str| -> Result<&str, Box<dyn Error>> {
        let index =
            ctregv12::indice(name).ok_or_else(|| format!("missing archive field {name}"))?;
        Ok(source[index].as_str())
    };
    let fail = |message: String| -> Box<dyn Error> {
        format!("sales archive row {row_number}: {message}").into()
    };

    let document_type = get("VT_TIPDOC")?;
    let credit_note = document_type == "07";
    let debit_note = document_type == "08";
    if !matches!(document_type, "01" | "03" | "07" | "08") {
        return Err(fail(
            "only invoice, sales-receipt, credit-note, and debit-note document types 01, 03, 07, and 08 are supported".into(),
        ));
    }
    let document_date = get("VT_FECDOC")?;
    if !comprobantes::valid_date(document_date) || !document_date.starts_with(&format!("{month}-"))
    {
        return Err(fail(
            "document date must be valid and belong to the selected period".into(),
        ));
    }
    let currency = get("VT_CODMON")?;
    let (
        base_field,
        export_field,
        unaffected_field,
        discount_field,
        igv_field,
        isc_field,
        other_field,
        icbper_field,
        total_field,
        exchange_rate,
    ) = match currency {
        "MN" => (
            "VT_MNAFEC",
            "VT_MNEXPO",
            "VT_MNINAF",
            "VT_MDESCT",
            "VT_MNIGV",
            "VT_MNISC",
            "VT_MNOTR",
            "VT_MNICBPER",
            "VT_MNTOTAL",
            "1.000".to_owned(),
        ),
        "US" => (
            "VT_USAFEC",
            "VT_USEXPO",
            "VT_USINAF",
            "VT_UDESCT",
            "VT_USIGV",
            "VT_USISC",
            "VT_USOTR",
            "VT_USICBPER",
            "VT_USTOTAL",
            ple_exchange_rate(get("VT_TIPCAM")?).map_err(|error| fail(error.to_string()))?,
        ),
        _ => return Err(fail(format!("unsupported sales currency {currency}"))),
    };
    let customer_identity = get("VT_RUC")?.trim();
    let customer_identity_type = match customer_identity.len() {
        8 if customer_identity.bytes().all(|byte| byte.is_ascii_digit()) => "1",
        11 if customer_identity.bytes().all(|byte| byte.is_ascii_digit()) => "6",
        _ => {
            return Err(fail(
                "customer identity must be an 8-digit DNI or an 11-digit RUC".into(),
            ));
        }
    };
    if get("VT_NOMBRE")?.trim().is_empty() {
        return Err(fail("customer name is required".into()));
    }
    for field in ["VT_MNIGVR", "VT_MNBAIMR"] {
        if parse_amount(get(field)?, field)? != 0 {
            return Err(fail(format!("{field} has no verified PLE field mapping")));
        }
    }
    let base = parse_amount(get(base_field)?, "taxable base")?;
    let export = parse_amount(get(export_field)?, "export value")?;
    let unaffected = parse_amount(get(unaffected_field)?, "unaffected sales")?;
    let discount = parse_amount(get(discount_field)?, "base discount")?;
    if !credit_note && (discount < 0 || discount > base) {
        return Err(fail(
            "base discount must be nonnegative and cannot exceed the taxable base".into(),
        ));
    }
    let igv = parse_amount(get(igv_field)?, "IGV")?;
    let isc = parse_amount(get(isc_field)?, "ISC")?;
    let other = parse_amount(get(other_field)?, "other taxes")?;
    let icbper = parse_amount(get(icbper_field)?, "ICBPER")?;
    let total = parse_amount(get(total_field)?, "total")?;
    let note_reference = if credit_note || debit_note {
        if credit_note {
            if base >= 0 || igv > 0 || total >= 0 {
                return Err(fail(
                    "credit-note taxable base and total must be negative, and IGV cannot be positive"
                        .into(),
                ));
            }
            if export != 0
                || unaffected != 0
                || discount != 0
                || isc != 0
                || other != 0
                || icbper != 0
            {
                return Err(fail(
                    "credit notes are supported only for taxable-base and IGV adjustments".into(),
                ));
            }
            let expected = base.checked_add(igv).ok_or("credit-note total overflow")?;
            if total != expected {
                return Err(fail(
                    "stored credit-note total does not match its taxable base and IGV".into(),
                ));
            }
        } else {
            let gross_base = base
                .checked_add(export)
                .and_then(|value| value.checked_add(unaffected))
                .ok_or("debit-note base overflow")?;
            let expected = gross_base
                .checked_sub(discount)
                .and_then(|value| value.checked_add(igv))
                .and_then(|value| value.checked_add(isc))
                .and_then(|value| value.checked_add(other))
                .and_then(|value| value.checked_add(icbper))
                .ok_or("debit-note total overflow")?;
            if base < 0
                || export < 0
                || unaffected < 0
                || discount < 0
                || discount > base
                || igv < 0
                || isc < 0
                || other < 0
                || icbper < 0
                || gross_base <= 0
                || total != expected
            {
                return Err(fail(
                    "stored debit-note total does not match its supported base and tax amounts"
                        .into(),
                ));
            }
        }

        let reference_date = get("VT_REFFEC")?;
        if !comprobantes::valid_date(reference_date)
            || reference_date.get(..7).is_none_or(|period| period > month)
        {
            return Err(fail(
                "note reference date must be valid and no later than the selected period".into(),
            ));
        }
        let reference_type = get("VT_REFTD")?;
        if !matches!(reference_type, "01" | "03" | "12") {
            return Err(fail("note reference type must be 01, 03, or 12".into()));
        }
        let reference_series = match (regimen, reference_type) {
            (Regimen::Rer, "12") => get("VT_REFMAQ")?.trim(),
            _ => get("VT_REFSER")?.trim(),
        };
        let reference_number = get("VT_REFERE")?.trim();
        if reference_series.is_empty() || reference_number.is_empty() {
            return Err(fail("note reference series and number are required".into()));
        }
        Some((
            reference_date.to_owned(),
            reference_type.to_owned(),
            reference_series.to_owned(),
            reference_number.to_owned(),
            reference_date.starts_with(month),
        ))
    } else {
        let gross_base = base
            .checked_add(export)
            .and_then(|value| value.checked_add(unaffected))
            .ok_or("sales base overflow")?;
        let expected = gross_base
            .checked_sub(discount)
            .and_then(|value| value.checked_add(igv))
            .and_then(|value| value.checked_add(isc))
            .and_then(|value| value.checked_add(other))
            .and_then(|value| value.checked_add(icbper))
            .ok_or("sales total overflow")?;
        if base < 0 || export < 0 || unaffected < 0 || gross_base <= 0 || total != expected {
            return Err(fail(
                "stored invoice total does not match the supported base and tax amounts".into(),
            ));
        }
        None
    };

    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = format!("{}00", month.replace('-', ""));
    record[34] = "1".into();
    match regimen {
        Regimen::General => {
            let reference =
                reference.ok_or_else(|| fail("voucher reference mapping is missing".into()))?;
            assign_voucher_reference(&mut record, reference, regimen).map_err(fail)?;
        }
        Regimen::Rer => {
            record[1] = archive_rer_monthly_number(archive_sequence).map_err(fail)?;
            record[2] = "M-RER".into();
        }
    }
    record[3] = ddmmyyyy(document_date)?;
    record[4] = optional_ddmmyyyy(get("VT_FECVEN")?)?;
    record[5] = document_type.to_owned();
    record[6] = get("VT_SERDOC")?.to_owned();
    record[7] = get("VT_NUMDOC")?.to_owned();
    record[9] = customer_identity_type.into();
    record[10] = customer_identity.to_owned();
    record[11] = get("VT_NOMBRE")?.to_owned();
    record[12..24].fill("0.00".into());
    if credit_note {
        let same_period = note_reference.as_ref().is_some_and(|reference| reference.4);
        if same_period {
            record[13] = money(base);
            record[15] = money(igv);
        } else {
            record[14] = money(base);
            record[16] = money(igv);
        }
    } else {
        record[12] = money(export);
        record[13] = money(base);
        record[14] = money(-discount);
        record[15] = money(igv);
        record[18] = money(unaffected);
        record[19] = money(isc);
        record[22] = money(icbper);
        record[23] = money(other);
    }
    if let Some((reference_date, reference_type, reference_series, reference_number, _)) =
        note_reference
    {
        record[27] = ddmmyyyy(&reference_date)?;
        record[28] = reference_type;
        record[29] = reference_series;
        record[30] = reference_number;
    }
    record[24] = money(total);
    record[25] = currency_code(currency)?.to_owned();
    record[26] = exchange_rate;
    validate_record(&record).map_err(fail)?;
    Ok(record)
}

fn assign_voucher_reference(
    record: &mut [String],
    reference: &VoucherReference,
    regimen: Regimen,
) -> Result<(), String> {
    match regimen {
        Regimen::General => {
            if reference.operation_number.contains('&') {
                return Err("CUO cannot contain '&'".into());
            }
            if !is_ple_correction_entry_number(&reference.entry_number) {
                return Err("mapped entry number must begin with A, M, or C".into());
            }
            record[1] = reference.operation_number.clone();
            record[2] = reference.entry_number.clone();
        }
        Regimen::Rer => match record[34].as_str() {
            "8" | "9" => {
                record[1] = mapped_rer_monthly_number(&reference.operation_number)?;
                record[2] = "M-RER".into();
            }
            _ => return Err("RER output supports only state 1, 8, or 9 rows".into()),
        },
    }
    Ok(())
}

fn archive_rer_monthly_number(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.bytes().all(|byte| byte == b'0') {
        return Ok("1".into());
    }
    validate_rer_monthly_number(value, "VT_CSECUE")
}

fn mapped_rer_monthly_number(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.bytes().all(|byte| byte == b'0') {
        return Err("RER state 8/9 rows require the omitted-period monthly number in cuo".into());
    }
    validate_rer_monthly_number(value, "RER monthly number")
}

fn validate_rer_monthly_number(value: &str, label: &str) -> Result<String, String> {
    if value.len() > 40 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "{label} must be a numeric monthly number of at most 40 digits"
        ));
    }
    Ok(value.to_owned())
}

fn parse_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| format!("{label}: {error}").into())
}

fn ddmmyyyy(date: &str) -> Result<String, Box<dyn Error>> {
    if !comprobantes::valid_date(date) {
        return Err(format!("invalid PLE date {date}").into());
    }
    let mut parts = date.split('-');
    let year = parts.next().ok_or("invalid PLE date")?;
    let month = parts.next().ok_or("invalid PLE date")?;
    let day = parts.next().ok_or("invalid PLE date")?;
    Ok(format!("{day}/{month}/{year}"))
}

fn optional_ddmmyyyy(date: &str) -> Result<String, Box<dyn Error>> {
    if date.trim().is_empty() {
        Ok(String::new())
    } else {
        ddmmyyyy(date)
    }
}

fn validate_record(row: &[String]) -> Result<(), String> {
    if row.len() != HEADERS.len() {
        return Err(format!("PLE record must have {} fields", HEADERS.len()));
    }
    for (index, value) in row.iter().enumerate() {
        if value
            .chars()
            .any(|character| matches!(character, '|' | '\r' | '\n'))
        {
            return Err(format!(
                "PLE field {} contains a forbidden character",
                index + 1
            ));
        }
    }
    if row[1].is_empty() || row[1].chars().count() > 40 || row[2].len() > 10 {
        return Err("PLE CUO or entry number has an invalid length".into());
    }
    if row[25].is_empty() {
        return Err("PLE currency code is required with an exchange rate".into());
    }
    let exchange_rate = ple_exchange_rate(&row[26]).map_err(|error| error.to_string())?;
    if row[26] != exchange_rate {
        return Err("PLE exchange rate must use one integer and exactly three decimals".into());
    }
    if row[6].is_empty()
        || row[6].chars().count() > 20
        || row[7].is_empty()
        || row[7].chars().count() > 20
    {
        return Err("invoice series or number has an invalid length".into());
    }
    if row[10].chars().count() > 15 || row[11].chars().count() > 100 {
        return Err("customer identity or name exceeds the PLE field length".into());
    }
    if matches!(row[5].as_str(), "07" | "08") && row[27..31].iter().any(|field| field.is_empty()) {
        return Err("PLE notes require all referenced document fields".into());
    }
    Ok(())
}

fn ple_text(rows: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    for row in rows {
        output.extend_from_slice(row.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    Ok(output)
}

fn review_csv(rows: &[Vec<String>], headers: &[&str]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    let mut writer = csv::Writer::from_writer(&mut output);
    writer.write_record(headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    drop(writer);
    Ok(output)
}

fn write_output_pair(
    text_path: &Path,
    text: &[u8],
    review_path: &Path,
    review: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut text_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(text_path)?;
    if let Err(error) = text_file.write_all(text) {
        let _ = fs::remove_file(text_path);
        return Err(error.into());
    }
    let mut review_file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(review_path)
    {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_file(text_path);
            return Err(error.into());
        }
    };
    if let Err(error) = review_file.write_all(review) {
        let _ = fs::remove_file(text_path);
        let _ = fs::remove_file(review_path);
        return Err(error.into());
    }
    Ok(())
}
