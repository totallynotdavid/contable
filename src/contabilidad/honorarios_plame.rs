use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use time::{Date, format_description};

const INPUT_HEADERS: [&str; 16] = [
    "provider_document_type",
    "provider_document_number",
    "paternal_surname",
    "maternal_surname",
    "names",
    "domiciled",
    "double_tax_treaty",
    "receipt_type",
    "series",
    "number",
    "total_service_amount",
    "issue_date",
    "payment_date",
    "rent_withholding",
    "pension_regime",
    "pension_amount",
];
const PROVIDER_UPDATE_HEADERS: [&str; 5] = [
    "paternal_surname",
    "maternal_surname",
    "names",
    "domiciled",
    "double_tax_treaty",
];

const PROVIDER_DOCUMENT_TYPES: [&str; 4] = ["1", "4", "06", "7"];
const RECEIPT_TYPES: [&str; 4] = ["R", "N", "D", "O"];
const DOUBLE_TAX_TREATIES: [&str; 9] = ["0", "1", "2", "3", "4", "5", "6", "7", "8"];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ProviderKey {
    document_type: String,
    document_number: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Provider {
    key: ProviderKey,
    paternal_surname: String,
    maternal_surname: String,
    names: String,
    domiciled: String,
    double_tax_treaty: String,
}

#[derive(Clone, Debug)]
struct Receipt {
    provider: ProviderKey,
    receipt_type: String,
    series: String,
    number: String,
    amount: String,
    issue_date: Date,
    payment_date: Date,
    rent_withholding: String,
    pension_regime: String,
    pension_amount: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ReceiptKey {
    provider: ProviderKey,
    receipt_type: String,
    series: String,
    number: String,
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(INPUT_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn generar(
    period: &str,
    company_ruc: &str,
    records_path: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (year, month) = parse_period(period)?;
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err(format!("output directory does not exist: {}", output_dir.display()).into());
    }

    let (providers, mut receipts) = load_records(records_path, year, month)?;
    if receipts.is_empty() {
        return Err(format!("no paid receipts found for period {period}").into());
    }
    receipts.sort_by(|left, right| {
        (
            &left.provider,
            left.issue_date,
            &left.receipt_type,
            &left.series,
            &left.number,
        )
            .cmp(&(
                &right.provider,
                right.issue_date,
                &right.receipt_type,
                &right.series,
                &right.number,
            ))
    });

    let provider_data = render_providers(&providers)?;
    let receipt_data = render_receipts(&receipts)?;
    let provider_name = format!("0601{period}{company_ruc}.ps4");
    let receipt_name = format!("0601{period}{company_ruc}.4ta");
    let provider_path = output_dir.join(provider_name);
    let receipt_path = output_dir.join(receipt_name);
    write_new_outputs(
        &[
            (&provider_path, &provider_data),
            (&receipt_path, &receipt_data),
        ],
        records_path,
    )?;

    writeln!(
        out,
        "created {} and {} ({} providers, {} receipts)",
        provider_path.display(),
        receipt_path.display(),
        providers.len(),
        receipts.len()
    )?;
    Ok(())
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_rows(path)?;
    parse_records(&rows, None)?;
    write_rows(&rows, out)
}

pub fn consultar(
    path: &Path,
    document_type: &str,
    document_number: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = provider_key(document_type, document_number)?;
    let rows = read_rows(path)?;
    parse_records(&rows, None)?;
    let matches: Vec<_> = rows
        .iter()
        .filter(|row| row[0] == key.document_type && row[1] == key.document_number)
        .collect();
    if matches.is_empty() {
        return Err("PLAME provider not found".into());
    }
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(INPUT_HEADERS)?;
    for row in matches {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut rows = read_rows(path)?;
    parse_records(&rows, None)?;
    rows.push(read_single_row(entry_path, INPUT_HEADERS)?);
    parse_records(&rows, None)?;
    write_rows(&rows, out)
}

pub fn modificar(
    path: &Path,
    document_type: &str,
    document_number: &str,
    receipt_type: &str,
    series: &str,
    number: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key =
        receipt_key_from_fields(document_type, document_number, receipt_type, series, number)?;
    let mut rows = read_rows(path)?;
    parse_records(&rows, None)?;
    let replacement = read_single_row(entry_path, INPUT_HEADERS)?;
    let (_, replacement_receipts) = parse_records(std::slice::from_ref(&replacement), None)?;
    let replacement_key = receipt_key(
        replacement_receipts
            .first()
            .ok_or("PLAME receipt entry is empty")?,
    );
    if replacement_key != key {
        return Err("replacement receipt identity must match the selected receipt".into());
    }
    let mut selected = None;
    for (index, row) in rows.iter().enumerate() {
        if row_key(row)? == key {
            selected = Some(index);
            break;
        }
    }
    let index = selected.ok_or("PLAME receipt not found")?;
    rows[index] = replacement;
    parse_records(&rows, None)?;
    write_rows(&rows, out)
}

pub fn eliminar(
    path: &Path,
    document_type: &str,
    document_number: &str,
    receipt_type: &str,
    series: &str,
    number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key =
        receipt_key_from_fields(document_type, document_number, receipt_type, series, number)?;
    let mut rows = read_rows(path)?;
    parse_records(&rows, None)?;
    let mut selected = None;
    for (index, row) in rows.iter().enumerate() {
        if row_key(row)? == key {
            selected = Some(index);
            break;
        }
    }
    let index = selected.ok_or("PLAME receipt not found")?;
    rows.remove(index);
    write_rows(&rows, out)
}

pub fn modificar_proveedor(
    path: &Path,
    document_type: &str,
    document_number: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = provider_key(document_type, document_number)?;
    let mut rows = read_rows(path)?;
    parse_records(&rows, None)?;
    let update = read_single_row(entry_path, PROVIDER_UPDATE_HEADERS)?;
    let provider = parse_provider_fields(
        &key.document_type,
        &key.document_number,
        &update[0],
        &update[1],
        &update[2],
        &update[3],
        &update[4],
        2,
    )?;
    let mut found = false;
    for row in &mut rows {
        if row[0] == key.document_type && row[1] == key.document_number {
            let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
            fields[2] = provider.paternal_surname.clone();
            fields[3] = provider.maternal_surname.clone();
            fields[4] = provider.names.clone();
            fields[5] = provider.domiciled.clone();
            fields[6] = provider.double_tax_treaty.clone();
            *row = csv::StringRecord::from(fields);
            found = true;
        }
    }
    if !found {
        return Err("PLAME provider not found".into());
    }
    parse_records(&rows, None)?;
    write_rows(&rows, out)
}

pub fn eliminar_proveedor(
    path: &Path,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = provider_key(document_type, document_number)?;
    let mut rows = read_rows(path)?;
    parse_records(&rows, None)?;
    let original_len = rows.len();
    rows.retain(|row| row[0] != key.document_type || row[1] != key.document_number);
    if rows.len() == original_len {
        return Err("PLAME provider not found".into());
    }
    write_rows(&rows, out)
}

fn parse_period(value: &str) -> Result<(i32, u8), Box<dyn Error>> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("period must use YYYYMM".into());
    }
    let year = value[..4].parse::<i32>()?;
    let month = value[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be between 01 and 12".into());
    }
    Ok((year, month))
}

fn load_records(
    path: &Path,
    year: i32,
    month: u8,
) -> Result<(BTreeMap<ProviderKey, Provider>, Vec<Receipt>), Box<dyn Error>> {
    let rows = read_rows(path)?;
    parse_records(&rows, Some((year, month)))
}

fn read_rows(path: &Path) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(INPUT_HEADERS) {
        return Err(format!("PLAME input columns must be {}", INPUT_HEADERS.join(",")).into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != INPUT_HEADERS.len() {
            return Err(
                format!("row {}: expected {} fields", index + 2, INPUT_HEADERS.len()).into(),
            );
        }
        rows.push(record);
    }
    Ok(rows)
}

fn parse_records(
    rows: &[csv::StringRecord],
    expected_period: Option<(i32, u8)>,
) -> Result<(BTreeMap<ProviderKey, Provider>, Vec<Receipt>), Box<dyn Error>> {
    let mut providers = BTreeMap::new();
    let mut receipts = Vec::new();
    let mut seen_receipts = BTreeSet::new();
    let mut period = expected_period;
    for (index, record) in rows.iter().enumerate() {
        let row_number = index + 2;
        let provider = parse_provider(record, row_number)?;
        let key = provider.key.clone();
        if let Some(existing) = providers.get(&key) {
            if existing != &provider {
                return Err(format!(
                    "row {row_number}: provider identity differs for {} {}",
                    key.document_type, key.document_number
                )
                .into());
            }
        } else {
            providers.insert(key.clone(), provider);
        }

        let payment_date = parse_date(field(record, 12), "payment date", row_number)?;
        let row_period = (payment_date.year(), payment_date.month() as u8);
        match period {
            Some(expected) if row_period != expected => {
                return Err(if expected_period.is_some() {
                    format!("row {row_number}: payment date is outside the requested period").into()
                } else {
                    "PLAME input must contain one payment month".into()
                });
            }
            None => period = Some(row_period),
            _ => (),
        }
        let (year, month) = period.unwrap_or(row_period);
        let receipt = parse_receipt(record, key, row_number, year, month)?;
        let identity = receipt_key(&receipt);
        if !seen_receipts.insert(identity) {
            return Err(format!("row {row_number}: duplicate receipt reference").into());
        }
        receipts.push(receipt);
    }
    Ok((providers, receipts))
}

fn write_rows(rows: &[csv::StringRecord], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(INPUT_HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn read_single_row<const N: usize>(
    path: &Path,
    expected_headers: [&str; N],
) -> Result<csv::StringRecord, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(expected_headers) {
        return Err(format!("entry columns must be {}", expected_headers.join(",")).into());
    }
    let record = reader.records().next().ok_or("entry file is empty")??;
    if record.len() != N || reader.records().next().is_some() {
        return Err(format!("entry file must contain one row of {N} fields").into());
    }
    Ok(record)
}

fn parse_provider(
    record: &csv::StringRecord,
    row_number: usize,
) -> Result<Provider, Box<dyn Error>> {
    parse_provider_fields(
        field(record, 0),
        field(record, 1),
        field(record, 2),
        field(record, 3),
        field(record, 4),
        field(record, 5),
        field(record, 6),
        row_number,
    )
}

fn parse_provider_fields(
    document_type: &str,
    document_number: &str,
    paternal_surname: &str,
    maternal_surname: &str,
    names: &str,
    domiciled: &str,
    double_tax_treaty: &str,
    row_number: usize,
) -> Result<Provider, Box<dyn Error>> {
    let key = provider_key(document_type, document_number)
        .map_err(|error| format!("row {row_number}: {error}"))?;
    let paternal_surname = paternal_surname.trim().to_owned();
    let maternal_surname = maternal_surname.trim().to_owned();
    let names = names.trim().to_owned();
    validate_text(&paternal_surname, "paternal surname", 40, false)?;
    validate_text(&maternal_surname, "maternal surname", 40, false)?;
    validate_text(&names, "provider names", 40, true)?;

    let domiciled = domiciled.trim().to_owned();
    if !matches!(domiciled.as_str(), "1" | "2") {
        return Err(format!("row {row_number}: domiciled must be 1 or 2").into());
    }
    if domiciled == "1" && key.document_type != "06" {
        return Err(
            format!("row {row_number}: a domiciled provider must use document type 06").into(),
        );
    }

    let double_tax_treaty = double_tax_treaty.trim().to_owned();
    if !DOUBLE_TAX_TREATIES.contains(&double_tax_treaty.as_str()) {
        return Err(format!("row {row_number}: invalid double-tax treaty code").into());
    }

    Ok(Provider {
        key,
        paternal_surname,
        maternal_surname,
        names,
        domiciled,
        double_tax_treaty,
    })
}

fn provider_key(document_type: &str, document_number: &str) -> Result<ProviderKey, Box<dyn Error>> {
    let document_type = document_type.trim();
    if !PROVIDER_DOCUMENT_TYPES.contains(&document_type) {
        return Err(format!("unsupported provider document type {document_type}").into());
    }
    let document_number = document_number.trim();
    validate_text(document_number, "provider document number", 15, true)?;
    if document_type == "06"
        && (document_number.len() > 11
            || !document_number.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("RUC must contain at most 11 digits".into());
    }
    Ok(ProviderKey {
        document_type: document_type.to_owned(),
        document_number: document_number.to_owned(),
    })
}

fn parse_receipt(
    record: &csv::StringRecord,
    provider: ProviderKey,
    row_number: usize,
    year: i32,
    month: u8,
) -> Result<Receipt, Box<dyn Error>> {
    let receipt_type = field(record, 7).to_owned();
    if !RECEIPT_TYPES.contains(&receipt_type.as_str()) {
        return Err(format!("row {row_number}: invalid receipt type {receipt_type}").into());
    }
    let series = field(record, 8).to_owned();
    let number = field(record, 9).to_owned();
    let document_ref_required = matches!(receipt_type.as_str(), "R" | "N");
    validate_text(&series, "receipt series", 4, document_ref_required)?;
    validate_text(&number, "receipt number", 8, document_ref_required)?;
    if series.is_empty() != number.is_empty() {
        return Err(format!(
            "row {row_number}: receipt series and number must both be empty or present"
        )
        .into());
    }

    let amount = validate_amount(field(record, 10), 12, true, "total service amount")?;
    let issue_date = parse_date(field(record, 11), "issue date", row_number)?;
    let payment_date = parse_date(field(record, 12), "payment date", row_number)?;
    if payment_date < issue_date {
        return Err(format!("row {row_number}: payment date precedes issue date").into());
    }
    if payment_date.year() != year || payment_date.month() as u8 != month {
        return Err(
            format!("row {row_number}: payment date is outside the requested period").into(),
        );
    }

    let rent_withholding = field(record, 13).to_owned();
    if !matches!(rent_withholding.as_str(), "0" | "1") {
        return Err(format!("row {row_number}: rent withholding must be 0 or 1").into());
    }
    let pension_regime = field(record, 14).to_owned();
    if !matches!(pension_regime.as_str(), "1" | "2" | "3") {
        return Err(format!("row {row_number}: pension regime must be 1, 2, or 3").into());
    }
    let pension_amount = validate_amount(
        optional(field(record, 15)),
        7,
        pension_regime != "3",
        "pension amount",
    )?;
    if pension_regime == "3" && !pension_amount.is_empty() {
        return Err(format!("row {row_number}: pension amount must be empty for regime 3").into());
    }

    Ok(Receipt {
        provider,
        receipt_type,
        series,
        number,
        amount,
        issue_date,
        payment_date,
        rent_withholding,
        pension_regime,
        pension_amount,
    })
}

fn receipt_key(receipt: &Receipt) -> ReceiptKey {
    ReceiptKey {
        provider: receipt.provider.clone(),
        receipt_type: receipt.receipt_type.clone(),
        series: receipt.series.clone(),
        number: receipt.number.clone(),
    }
}

fn row_key(record: &csv::StringRecord) -> Result<ReceiptKey, Box<dyn Error>> {
    receipt_key_from_fields(
        field(record, 0),
        field(record, 1),
        field(record, 7),
        field(record, 8),
        field(record, 9),
    )
}

fn receipt_key_from_fields(
    document_type: &str,
    document_number: &str,
    receipt_type: &str,
    series: &str,
    number: &str,
) -> Result<ReceiptKey, Box<dyn Error>> {
    let provider = provider_key(document_type, document_number)?;
    let receipt_type = receipt_type.trim();
    if !RECEIPT_TYPES.contains(&receipt_type) {
        return Err(format!("invalid receipt type {receipt_type}").into());
    }
    let series = optional(series.trim()).to_owned();
    let number = optional(number.trim()).to_owned();
    let required = matches!(receipt_type, "R" | "N");
    validate_text(&series, "receipt series", 4, required)?;
    validate_text(&number, "receipt number", 8, required)?;
    if series.is_empty() != number.is_empty() {
        return Err("receipt series and number must both be empty or present".into());
    }
    Ok(ReceiptKey {
        provider,
        receipt_type: receipt_type.to_owned(),
        series,
        number,
    })
}

fn field(record: &csv::StringRecord, index: usize) -> &str {
    record.get(index).unwrap_or("").trim()
}

fn optional(value: &str) -> &str {
    if value == "-" { "" } else { value }
}

fn validate_text(
    value: &str,
    label: &str,
    maximum: usize,
    required: bool,
) -> Result<(), Box<dyn Error>> {
    if (required && value.is_empty())
        || value.chars().count() > maximum
        || value
            .chars()
            .any(|character| character.is_control() || character == '|')
    {
        return Err(format!(
            "{label} must be {} to {maximum} characters without controls or |",
            if required { 1 } else { 0 }
        )
        .into());
    }
    Ok(())
}

fn validate_amount(
    value: &str,
    maximum_integer_digits: usize,
    required: bool,
    label: &str,
) -> Result<String, Box<dyn Error>> {
    let value = optional(value);
    if value.is_empty() {
        return if required {
            Err(format!("{label} is required").into())
        } else {
            Ok(String::new())
        };
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || whole.is_empty()
        || whole.len() > maximum_integer_digits
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || (value.contains('.') && fraction.is_empty())
        || fraction.len() > 2
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("{label} must be a non-negative number with at most {maximum_integer_digits} integer digits and 2 decimals").into());
    }
    Ok(value.to_owned())
}

fn parse_date(value: &str, label: &str, row_number: usize) -> Result<Date, Box<dyn Error>> {
    let format = format_description::parse_borrowed::<1>("[year]-[month]-[day]")?;
    Date::parse(value, &format)
        .map_err(|_| format!("row {row_number}: invalid {label}, expected YYYY-MM-DD").into())
}

fn render_providers(
    providers: &BTreeMap<ProviderKey, Provider>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    for provider in providers.values() {
        writeln!(
            output,
            "{}|{}|{}|{}|{}|{}|{}",
            provider.key.document_type,
            provider.key.document_number,
            provider.paternal_surname,
            provider.maternal_surname,
            provider.names,
            provider.domiciled,
            provider.double_tax_treaty
        )?;
    }
    Ok(output)
}

fn render_receipts(receipts: &[Receipt]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    let date_format = format_description::parse_borrowed::<1>("[day]/[month]/[year]")?;
    for receipt in receipts {
        writeln!(
            output,
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            receipt.provider.document_type,
            receipt.provider.document_number,
            receipt.receipt_type,
            receipt.series,
            receipt.number,
            receipt.amount,
            receipt.issue_date.format(&date_format)?,
            receipt.payment_date.format(&date_format)?,
            receipt.rent_withholding,
            receipt.pension_regime,
            receipt.pension_amount
        )?;
    }
    Ok(output)
}

fn normalized_path(path: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if path.exists() {
        return Ok(fs::canonicalize(path)?);
    }
    let file_name = path.file_name().ok_or("output path must name a file")?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(fs::canonicalize(parent)?.join(file_name))
}

fn write_new_file(path: &Path, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(error) = file.write_all(data).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error.into());
    }
    Ok(())
}

fn write_new_outputs(outputs: &[(&Path, &[u8])], input: &Path) -> Result<(), Box<dyn Error>> {
    let mut normalized_outputs = Vec::new();
    for (output, _) in outputs {
        if output.exists() {
            return Err(format!("output file already exists: {}", output.display()).into());
        }
        let normalized = normalized_path(output)?;
        if normalized_outputs.contains(&normalized) {
            return Err("output files must be different".into());
        }
        normalized_outputs.push(normalized);
    }
    let normalized_input = normalized_path(input)?;
    if normalized_outputs.contains(&normalized_input) {
        return Err("output files must be different from the input file".into());
    }

    let mut written = Vec::new();
    for (output, data) in outputs {
        if let Err(error) = write_new_file(output, data) {
            for path in written {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        written.push(*output);
    }
    Ok(())
}
