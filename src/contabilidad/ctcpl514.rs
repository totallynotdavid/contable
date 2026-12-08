use crate::{
    contabilidad::{comprobantes, ctcpl510, ctple, ctregv12},
    vouchers::{cents, money},
};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 35] = [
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

pub fn emitir(
    sales_register: &Path,
    voucher_map: &Path,
    additions: &Path,
    month: &str,
    company_ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, company_ruc)?;
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }
    reject_period_additions(additions, month)?;

    let references = ctple::load_voucher_references(&fs::read(voucher_map)?)?;
    let archive = ctregv12::leer(sales_register)?;
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name).ok_or_else(|| format!("sales archive is missing {name}").into())
    };
    let archive_date = index("VT_FECCOM")?;
    let archive_subjournal = index("VT_SUBDIA")?;
    let archive_voucher = index("VT_COMPRO")?;
    let archive_currency = index("VT_CODMON")?;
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
        if row[archive_currency] != "MN" {
            return Err(format!(
                "sales archive row {} uses currency {}; CTCPL514 currently supports MN only",
                row_number + 2,
                row[archive_currency]
            )
            .into());
        }
        let key = (
            row[archive_subjournal].clone(),
            row[archive_voucher].clone(),
        );
        let reference = references.get(&key).ok_or_else(|| {
            format!(
                "sales archive row {} has no CUO and entry number mapping for {}/{}",
                row_number + 2,
                key.0,
                key.1
            )
        })?;
        let output = make_record(row, reference, month, row_number + 2)?;
        let record_key = (output[1].clone(), output[2].clone());
        if !unique_entries.insert(record_key) {
            return Err(format!(
                "sales archive row {} duplicates a PLE CUO and entry number",
                row_number + 2
            )
            .into());
        }
        rows.push(output);
    }

    let review = review_csv(&rows)?;
    let text = ple_text(&rows)?;
    let period = month.replace('-', "");
    let has_information = if rows.is_empty() { "0" } else { "1" };
    let filename = format!("LE{company_ruc}{period}00140100001{has_information}11.TXT");
    let text_path = output_dir.join(&filename);
    let review_path = output_dir.join(filename.replace(".TXT", "-review.csv"));
    write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

fn validate_selection(month: &str, company_ruc: &str) -> Result<(), Box<dyn Error>> {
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

fn reject_period_additions(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    if path == Path::new("-") {
        return Err("provide SALES_ADDITIONS.csv so the selected period can be checked".into());
    }
    let mut listing = Vec::new();
    ctcpl510::listar(path, Some(month), &mut listing)?;
    let mut reader = csv::Reader::from_reader(listing.as_slice());
    if reader.records().next().transpose()?.is_some() {
        return Err(
            format!("CTCPL514 does not yet generate PLE state 8/9 additions for {month}").into(),
        );
    }
    Ok(())
}

fn make_record(
    source: &[String],
    reference: &ctple::VoucherReference,
    month: &str,
    row_number: usize,
) -> Result<Vec<String>, Box<dyn Error>> {
    let get = |name: &str| -> Result<&str, Box<dyn Error>> {
        let index =
            ctregv12::indice(name).ok_or_else(|| format!("missing archive field {name}"))?;
        Ok(source[index].as_str())
    };
    let fail = |message: String| -> Box<dyn Error> {
        format!("sales archive row {row_number}: {message}").into()
    };

    if get("VT_TIPDOC")? != "01" {
        return Err(fail(
            "only taxable invoice document type 01 is supported".into(),
        ));
    }
    let document_date = get("VT_FECDOC")?;
    if !comprobantes::valid_date(document_date) || !document_date.starts_with(&format!("{month}-"))
    {
        return Err(fail(
            "document date must be valid and belong to the selected period".into(),
        ));
    }
    let customer_ruc = get("VT_RUC")?;
    if customer_ruc.len() != 11 || !customer_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(fail(
            "only customers with an 11-digit RUC are supported".into(),
        ));
    }
    if get("VT_NOMBRE")?.trim().is_empty() {
        return Err(fail("customer name is required".into()));
    }
    if !reference.cuo.is_empty() && reference.cuo.contains('&') {
        return Err(fail("CUO cannot contain '&'".into()));
    }
    if !matches!(
        reference.entry_number.as_bytes().first(),
        Some(b'A' | b'M' | b'C')
    ) {
        return Err(fail(
            "mapped entry number must begin with A, M, or C".into(),
        ));
    }
    if !get("VT_MNEXPO")?.trim().is_empty() && parse_amount(get("VT_MNEXPO")?, "export value")? != 0
    {
        return Err(fail(
            "export sales are outside the supported taxable-invoice subset".into(),
        ));
    }
    if parse_amount(get("VT_MNINAF")?, "unaffected sales")? != 0 {
        return Err(fail(
            "unaffected sales are outside the supported taxable-invoice subset".into(),
        ));
    }
    for field in ["VT_MNIGVR", "VT_MNBAIMR"] {
        if parse_amount(get(field)?, field)? != 0 {
            return Err(fail(format!("{field} has no verified PLE field mapping")));
        }
    }
    let base = parse_amount(get("VT_MNAFEC")?, "taxable base")?;
    let discount = parse_amount(get("VT_MDESCT")?, "base discount")?;
    if discount != 0 {
        return Err(fail(
            "discounts are outside the supported invoice subset until their PLE mapping is verified".into(),
        ));
    }
    let igv = parse_amount(get("VT_MNIGV")?, "IGV")?;
    let isc = parse_amount(get("VT_MNISC")?, "ISC")?;
    let other = parse_amount(get("VT_MNOTR")?, "other taxes")?;
    let icbper = parse_amount(get("VT_MNICBPER")?, "ICBPER")?;
    let total = parse_amount(get("VT_MNTOTAL")?, "total")?;
    let expected = base
        .checked_sub(discount)
        .and_then(|value| value.checked_add(igv))
        .and_then(|value| value.checked_add(isc))
        .and_then(|value| value.checked_add(other))
        .and_then(|value| value.checked_add(icbper))
        .ok_or("sales total overflow")?;
    if base <= 0 || total != expected {
        return Err(fail(
            "stored invoice total does not match the supported amount fields".into(),
        ));
    }

    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = format!("{}00", month.replace('-', ""));
    record[1] = reference.cuo.clone();
    record[2] = reference.entry_number.clone();
    record[3] = ddmmyyyy(document_date)?;
    record[4] = optional_ddmmyyyy(get("VT_FECVEN")?)?;
    record[5] = "01".into();
    record[6] = get("VT_SERDOC")?.to_owned();
    record[7] = get("VT_NUMDOC")?.to_owned();
    record[9] = "6".into();
    record[10] = customer_ruc.to_owned();
    record[11] = get("VT_NOMBRE")?.to_owned();
    record[12] = "0.00".into();
    record[13] = money(base);
    record[14] = money(-discount);
    record[15] = money(igv);
    record[16] = "0.00".into();
    record[17] = "0.00".into();
    record[18] = "0.00".into();
    record[19] = money(isc);
    record[20] = "0.00".into();
    record[21] = "0.00".into();
    record[22] = money(icbper);
    record[23] = money(other);
    record[24] = money(total);
    record[34] = "1".into();
    validate_record(&record).map_err(fail)?;
    Ok(record)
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

fn review_csv(rows: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    let mut writer = csv::Writer::from_writer(&mut output);
    writer.write_record(HEADERS)?;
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
