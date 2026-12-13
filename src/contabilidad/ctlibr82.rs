use crate::contabilidad::{comprobantes, ctrgnd01};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

pub const PLE_COLUMNS: [&str; 36] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "document_type",
    "document_series",
    "document_number",
    "acquisition_value",
    "other_concepts",
    "total_amount",
    "credit_document_type",
    "credit_document_series",
    "credit_document_year",
    "credit_document_number",
    "igv_withholding",
    "currency",
    "exchange_rate",
    "provider_country",
    "provider_name",
    "provider_address",
    "provider_identity",
    "beneficiary_identity",
    "beneficiary_name",
    "beneficiary_country",
    "relationship_code",
    "gross_income",
    "deduction",
    "net_income",
    "withholding_rate",
    "withholding_tax",
    "tax_treaty_code",
    "exemption_code",
    "income_type",
    "service_modality",
    "income_tax_rule_indicator",
    "state",
];

const PREVIOUS_SOURCE_COLUMNS: [&str; 8] = [
    "source_nd_cperiod",
    "source_nd_cperiop",
    "source_nd_csubdia",
    "source_nd_ccompro",
    "source_nd_tipreg",
    "source_nd_ctiporg",
    "source_nd_tipdoc",
    "source_nd_numdoc",
];

const SOURCE_COLUMNS: [&str; 9] = [
    "source_nd_cperiod",
    "source_nd_cperiop",
    "source_nd_csubdia",
    "source_nd_ccompro",
    "source_nd_tipreg",
    "source_nd_ctiporg",
    "source_nd_tipdoc",
    "source_nd_numdoc",
    "source_nd_cnumuni",
];

const SOURCE_FIELDS: [&str; 9] = [
    "ND_CPERIOD",
    "ND_CPERIOP",
    "ND_CSUBDIA",
    "ND_CCOMPRO",
    "ND_TIPREG",
    "ND_CTIPORG",
    "ND_TIPDOC",
    "ND_NUMDOC",
    "ND_CNUMUNI",
];

const INPUT_COLUMNS: [&str; 46] = [
    "generation_month",
    "source_nd_cperiod",
    "source_nd_cperiop",
    "source_nd_csubdia",
    "source_nd_ccompro",
    "source_nd_tipreg",
    "source_nd_ctiporg",
    "source_nd_tipdoc",
    "source_nd_numdoc",
    "source_nd_cnumuni",
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "document_type",
    "document_series",
    "document_number",
    "acquisition_value",
    "other_concepts",
    "total_amount",
    "credit_document_type",
    "credit_document_series",
    "credit_document_year",
    "credit_document_number",
    "igv_withholding",
    "currency",
    "exchange_rate",
    "provider_country",
    "provider_name",
    "provider_address",
    "provider_identity",
    "beneficiary_identity",
    "beneficiary_name",
    "beneficiary_country",
    "relationship_code",
    "gross_income",
    "deduction",
    "net_income",
    "withholding_rate",
    "withholding_tax",
    "tax_treaty_code",
    "exemption_code",
    "income_type",
    "service_modality",
    "income_tax_rule_indicator",
    "state",
];

const PARITY_NOTE: &str = concat!(
    "partial: CTGND and CTLIBC82 prefill covers selected fields; ",
    "remaining PLE mapping is unverified"
);

pub fn inicializar(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(INPUT_COLUMNS)?;
    writer.flush()?;
    Ok(())
}

pub fn preparar_ctgnd(
    ctgnd_path: &Path,
    generation_month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    preparar_ctgnd_con_correcciones(ctgnd_path, None, generation_month, out)
}

pub fn preparar_ctgnd_con_correcciones(
    ctgnd_path: &Path,
    corrections_path: Option<&Path>,
    generation_month: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(generation_month)?;
    let mut rows = ctrgnd01::read_rows(ctgnd_path)?;
    if let Some(corrections_path) = corrections_path {
        rows.extend(crate::contabilidad::ctlibc82::rows_for_month(
            corrections_path,
            generation_month,
        )?);
    }
    let source_period = format!("{}00", generation_month.replace('-', ""));
    let period_index = ctrgnd01::field("ND_CPERIOD");

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(INPUT_COLUMNS)?;
    for source in rows
        .into_iter()
        .filter(|row| row[period_index] == source_period)
    {
        let mut fields = vec![String::new(); PLE_COLUMNS.len()];
        let is_correction = source[ctrgnd01::field("ND_CESTADO")] == "9";
        let period_field = if is_correction {
            "ND_CPERIOP"
        } else {
            "ND_CPERIOD"
        };
        fields[field_index(&PLE_COLUMNS, "period")] = source[ctrgnd01::field(period_field)].clone();
        fields[field_index(&PLE_COLUMNS, "state")] = if is_correction { "9" } else { "0" }.into();
        for (target, source_field) in [
            ("document_type", "ND_TIPDOC"),
            ("provider_country", "ND_CNACIOP"),
            ("provider_name", "ND_CRAZSOP"),
            ("provider_address", "ND_CDIRECP"),
            ("provider_identity", "ND_CNUMIDP"),
            ("beneficiary_identity", "ND_CNUMIDB"),
            ("beneficiary_name", "ND_CRAZSOB"),
            ("beneficiary_country", "ND_CNACIOB"),
            ("relationship_code", "ND_CVINCUP"),
            ("tax_treaty_code", "ND_CCONVEP"),
            ("exemption_code", "ND_EXONERA"),
            ("income_type", "ND_TIPRENT"),
            ("service_modality", "ND_MODSERV"),
            ("income_tax_rule_indicator", "ND_APLIMP"),
        ] {
            copy_ctgnd_field(&mut fields, target, &source, source_field);
        }
        fields[field_index(&PLE_COLUMNS, "document_date")] =
            ple_date(&source[ctrgnd01::field("ND_FECDOC")])?;

        let mut output = Vec::with_capacity(INPUT_COLUMNS.len());
        output.push(generation_month.to_owned());
        output.extend(
            SOURCE_FIELDS
                .iter()
                .map(|name| source[ctrgnd01::field(name)].clone()),
        );
        output.extend(fields);
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn emitir(
    input_path: &Path,
    generation_month: &str,
    company_ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(generation_month)?;
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }

    let mut reader = csv::Reader::from_path(input_path)?;
    let headers = reader.headers()?.clone();
    let source_column_count = if headers.iter().eq(INPUT_COLUMNS) {
        SOURCE_COLUMNS.len()
    } else if previous_source_input_headers(&headers) {
        PREVIOUS_SOURCE_COLUMNS.len()
    } else {
        0
    };
    if source_column_count == 0 && !legacy_input_headers(&headers) {
        return Err(format!(
            "input columns must be {} or generation_month followed by the 36 PLE fields",
            INPUT_COLUMNS.join(",")
        )
        .into());
    }

    let mut selected = Vec::new();
    let mut keys = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = row?;
        let generation = row.get(0).ok_or("generation_month is required")?;
        validar_mes(generation).map_err(|error| format!("row {row_number}: {error}"))?;
        if generation != generation_month {
            continue;
        }
        let source = if source_column_count > 0 {
            let mut source = row
                .iter()
                .skip(1)
                .take(source_column_count)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            source.resize(SOURCE_COLUMNS.len(), String::new());
            source
        } else {
            vec![String::new(); SOURCE_COLUMNS.len()]
        };
        let record = row
            .iter()
            .skip(1 + source_column_count)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        validate_record(&record, generation_month)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let key = (
            record[0].clone(),
            record[1].clone(),
            record[2].clone(),
            record[4].clone(),
            record[6].clone(),
        );
        if !keys.insert(key) {
            return Err(format!("row {row_number}: duplicate PLE key").into());
        }
        selected.push(SelectedRecord {
            source,
            fields: record,
        });
    }

    let period = generation_month.replace('-', "");
    let information = if selected.is_empty() { "0" } else { "1" };
    let stem = format!("LE{company_ruc}{period}00080200001{information}11");
    let text_path = output_dir.join(format!("{stem}.txt"));
    let review_path = output_dir.join(format!("{stem}-review-partial.csv"));
    let text = ple_text(&selected);
    let review = review_csv(generation_month, &selected)?;
    write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

fn legacy_input_headers(headers: &csv::StringRecord) -> bool {
    headers.len() == 1 + PLE_COLUMNS.len()
        && headers.get(0) == Some("generation_month")
        && headers.iter().skip(1).eq(PLE_COLUMNS)
}

fn previous_source_input_headers(headers: &csv::StringRecord) -> bool {
    headers.iter().eq(std::iter::once("generation_month")
        .chain(PREVIOUS_SOURCE_COLUMNS)
        .chain(PLE_COLUMNS))
}

struct SelectedRecord {
    source: Vec<String>,
    fields: Vec<String>,
}

fn copy_ctgnd_field(fields: &mut [String], target: &str, source: &[String], source_field: &str) {
    fields[field_index(&PLE_COLUMNS, target)] = source[ctrgnd01::field(source_field)].clone();
}

fn field_index(fields: &[&str], name: &str) -> usize {
    fields
        .iter()
        .position(|field| *field == name)
        .expect("field name is part of the declared CSV schema")
}

fn ple_date(value: &str) -> Result<String, Box<dyn Error>> {
    let parts = value.split('-').collect::<Vec<_>>();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return Err("CTGND document date must use YYYY-MM-DD".into());
    }
    Ok(format!("{}/{}/{}", parts[2], parts[1], parts[0]))
}

fn validate_record(record: &[String], generation_month: &str) -> Result<(), Box<dyn Error>> {
    if record.len() != PLE_COLUMNS.len() {
        return Err(format!("expected {} PLE fields", PLE_COLUMNS.len()).into());
    }
    for (index, value) in record.iter().enumerate() {
        if value.contains(['|', '\r', '\n']) {
            return Err(format!(
                "{} contains a PLE delimiter or line break",
                PLE_COLUMNS[index]
            )
            .into());
        }
        if value.trim() != value {
            return Err(
                format!("{} has leading or trailing whitespace", PLE_COLUMNS[index]).into(),
            );
        }
    }

    let period = &record[0];
    if period.len() != 8
        || !period.bytes().all(|byte| byte.is_ascii_digit())
        || period.ends_with("00") == false
        || !comprobantes::valid_date(&format!("{}-{}-01", &period[..4], &period[4..6]))
    {
        return Err("period must use YYYYMM00 with a valid month".into());
    }
    let record_month = &period[..6];
    let generation_key = generation_month.replace('-', "");
    if record_month > generation_key.as_str() {
        return Err("period cannot be later than generation_month".into());
    }
    if record[1].len() > 40 || record[1].contains('&') {
        return Err("cuo must be at most 40 characters and cannot contain '&'".into());
    }
    if !record[2].is_empty()
        && (record[2].len() < 2
            || record[2].len() > 10
            || record[2].contains('&')
            || !matches!(record[2].as_bytes()[0], b'A' | b'M' | b'C'))
    {
        return Err("entry_number must be blank or 2–10 characters beginning A, M, or C".into());
    }
    if record[4].len() != 2 || !matches!(record[4].as_str(), "00" | "91" | "97" | "98") {
        return Err("document_type must be 00, 91, 97, or 98".into());
    }
    if record[5].len() > 20 || record[6].is_empty() || record[6].len() > 20 {
        return Err("document_series is limited to 20 characters and document_number is required (up to 20)".into());
    }
    validate_document_date(&record[3], generation_month)?;

    for index in [7, 8, 9, 14, 25, 26, 27, 29] {
        validate_amount(&record[index], PLE_COLUMNS[index], 12, true)?;
    }
    if record[9].is_empty() {
        return Err("total_amount is required".into());
    }
    if record[10].is_empty() != record[13].is_empty() {
        return Err(
            "credit_document_type and credit_document_number must be supplied together".into(),
        );
    }
    if !record[10].is_empty()
        && !matches!(record[10].as_str(), "00" | "46" | "50" | "51" | "52" | "53")
    {
        return Err("credit_document_type must be 00, 46, 50, 51, 52, or 53".into());
    }
    if record[11].len() > 20 || record[12].len() > 4 || record[13].len() > 20 {
        return Err("credit document fields exceed their PLE lengths".into());
    }
    if !record[12].is_empty()
        && (record[12].len() != 4 || !record[12].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("credit_document_year must contain four digits".into());
    }
    if matches!(record[10].as_str(), "50" | "52") {
        let year = record[12]
            .parse::<u32>()
            .map_err(|_| "credit_document_year is required for document type 50 or 52")?;
        let period_year = period[..4].parse::<u32>()?;
        if year <= 1981 || year > period_year {
            return Err(
                "credit_document_year must be after 1981 and no later than the record period"
                    .into(),
            );
        }
    } else if !record[12].is_empty() {
        return Err("credit_document_year applies only to credit document type 50 or 52".into());
    }
    if record[15].len() != 3 || !record[15].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("currency must be a three-character PLE code".into());
    }
    validate_rate(&record[16])?;
    if record[15] != "PEN" && record[16].is_empty() {
        return Err("exchange_rate is required when currency is not PEN".into());
    }
    if !record[16].is_empty() && !record[16].bytes().any(|byte| matches!(byte, b'1'..=b'9')) {
        return Err("exchange_rate must be positive".into());
    }
    if record[17].len() != 4 || !record[17].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("provider_country must be a four-character country code".into());
    }
    if record[18].is_empty() || record[18].len() > 100 || record[19].len() > 100 {
        return Err(
            "provider_name is required (up to 100 characters); provider_address is limited to 100"
                .into(),
        );
    }
    if record[20].is_empty() || record[20].len() > 15 {
        return Err("provider_identity is required (up to 15 characters)".into());
    }
    if record[21].len() > 15
        || record[22].len() > 100
        || record[23].len() > 4
        || (!record[23].is_empty() && !record[23].bytes().all(|byte| byte.is_ascii_alphanumeric()))
        || record[24].len() > 2
        || (!record[24].is_empty() && !record[24].bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err("beneficiary fields exceed their PLE lengths".into());
    }
    validate_amount(&record[28], "withholding_rate", 3, false)?;

    if record[25].is_empty() {
        if record[26..30].iter().any(|value| !value.is_empty()) {
            return Err(
                "deduction, net income, and withholding fields require gross_income".into(),
            );
        }
    } else {
        let gross = decimal_cents(&record[25])?;
        let deduction = if record[26].is_empty() {
            0
        } else {
            decimal_cents(&record[26])?
        };
        let net = if record[27].is_empty() {
            0
        } else {
            decimal_cents(&record[27])?
        };
        if deduction > 0 {
            return Err("deduction must be zero or negative".into());
        }
        if !record[27].is_empty() && gross.checked_add(deduction) != Some(net) {
            return Err("net_income must equal gross_income plus the negative deduction".into());
        }
    }
    if record[30].len() != 2 || !record[30].bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("tax_treaty_code must contain two digits".into());
    }
    if !record[31].is_empty()
        && (record[31].len() != 1 || !record[31].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("exemption_code must be blank or one digit".into());
    }
    if record[32].len() != 2 || !record[32].bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("income_type must contain two digits".into());
    }
    if !record[33].is_empty()
        && (record[33].len() != 1 || !record[33].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("service_modality must be blank or one digit".into());
    }
    if !matches!(record[34].as_str(), "" | "1") {
        return Err("income_tax_rule_indicator must be blank or 1".into());
    }
    if !matches!(record[35].as_str(), "0" | "9") {
        return Err(
            "state must be 0 for current-period entries or 9 for prior-period corrections".into(),
        );
    }
    if record[35] == "9" && (record[1].is_empty() || record[2].is_empty()) {
        return Err("prior-period corrections require the original CUO and entry number".into());
    }
    if record_month == generation_key && record[35] != "0" {
        return Err("state must be 0 when period equals generation_month".into());
    }
    if record_month < generation_key.as_str() && record[35] != "9" {
        return Err("state must be 9 when period precedes generation_month".into());
    }
    Ok(())
}

fn validate_document_date(value: &str, generation_month: &str) -> Result<(), Box<dyn Error>> {
    let parts = value.split('/').collect::<Vec<_>>();
    if parts.len() != 3
        || parts[0].len() != 2
        || parts[1].len() != 2
        || parts[2].len() != 4
        || !parts
            .iter()
            .all(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("document_date must use DD/MM/YYYY".into());
    }
    let iso = format!("{}-{}-{}", parts[2], parts[1], parts[0]);
    if !comprobantes::valid_date(&iso) {
        return Err("document_date is invalid".into());
    }
    if &iso[..7] > generation_month {
        return Err("document_date cannot be later than generation_month".into());
    }
    Ok(())
}

fn validate_rate(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        return Ok(());
    }
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || whole.len() > 1
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 3
        || (value.contains('.') && fraction.is_empty())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        || value.matches('.').count() > 1
    {
        return Err(
            "exchange_rate must be positive with one integer and up to three decimal digits".into(),
        );
    }
    Ok(())
}

fn validate_amount(
    value: &str,
    label: &str,
    integer_digits: usize,
    allow_negative: bool,
) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        return Ok(());
    }
    if value.starts_with('-') && !allow_negative {
        return Err(format!("{label} cannot be negative").into());
    }
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let mut parts = unsigned.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || whole.is_empty()
        || whole.len() > integer_digits
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 2
        || (value.contains('.') && fraction.is_empty())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("{label} must be a numeric value with up to {integer_digits} integer and 2 decimal digits").into());
    }
    Ok(())
}

fn decimal_cents(value: &str) -> Result<i128, Box<dyn Error>> {
    let negative = value.starts_with('-');
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let whole: i128 = whole.parse()?;
    let fractional: i128 = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i128>()? * 10,
        2 => fraction.parse()?,
        _ => return Err("amount has too many decimal places".into()),
    };
    let amount = whole
        .checked_mul(100)
        .and_then(|value| value.checked_add(fractional))
        .ok_or("amount overflow")?;
    Ok(if negative { -amount } else { amount })
}

fn ple_text(records: &[SelectedRecord]) -> Vec<u8> {
    let mut output = Vec::new();
    for record in records {
        output.extend_from_slice(record.fields.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    output
}

fn review_csv(
    generation_month: &str,
    records: &[SelectedRecord],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    let mut headers = INPUT_COLUMNS
        .iter()
        .map(|header| header.to_string())
        .collect::<Vec<_>>();
    headers.push("legacy_parity".into());
    writer.write_record(headers)?;
    for record in records {
        let mut row = Vec::with_capacity(INPUT_COLUMNS.len() + 1);
        row.push(generation_month.to_owned());
        row.extend(record.source.iter().cloned());
        row.extend(record.fields.iter().cloned());
        row.push(PARITY_NOTE.to_owned());
        writer.write_record(row)?;
    }
    Ok(writer.into_inner()?)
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
        let _ = fs::remove_file(review_path);
        let _ = fs::remove_file(text_path);
        return Err(error.into());
    }
    Ok(())
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM month".into());
    }
    Ok(())
}
