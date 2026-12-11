use crate::{
    contabilidad::ctcpl533,
    vouchers::{cents, money},
};
use std::{
    error::Error,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

const PLE_83_COLUMNS: [&str; 32] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "identity_type",
    "identity_number",
    "supplier_name",
    "taxable_base",
    "igv",
    "icbper",
    "other_taxes",
    "total_amount",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "detraction_date",
    "detraction_number",
    "retention_indicator",
    "goods_service_type",
    "exchange_rate_error",
    "unlocated_supplier_error",
    "igv_exemption_renunciation_error",
    "payment_method_indicator",
    "state",
];

#[derive(Clone, Copy)]
enum Format {
    Complete,
    Simplified,
}

impl Format {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "8.1" => Ok(Self::Complete),
            "8.3" => Ok(Self::Simplified),
            _ => Err("format must be 8.1 or 8.3".into()),
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Complete => "00080100001",
            Self::Simplified => "00080300001",
        }
    }
}

#[derive(Clone, Copy)]
enum Regime {
    General,
    Rer,
}

impl Regime {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "GENERAL" => Ok(Self::General),
            "RER" => Ok(Self::Rer),
            _ => Err("regime must be GENERAL or RER".into()),
        }
    }
}

pub fn emitir(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    format: &str,
    regime: &str,
    company_ruc: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }
    let format = Format::parse(format)?;
    let regime = Regime::parse(regime)?;
    let mut records = ctcpl533::build_records(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        matches!(format, Format::Simplified),
    )?;

    if matches!(format, Format::Complete) {
        for record in &mut records {
            apply_regime_81(record, regime)?;
        }
    } else {
        records = records
            .iter()
            .map(|record| simplified_record(record, regime))
            .collect::<Result<Vec<_>, _>>()?;
    }
    validate_unique_keys(&records)?;

    let text = ple_text(&records)?;
    let review = review_csv(&records, format)?;
    let period = month.replace('-', "");
    let information = if records.is_empty() { "0" } else { "1" };
    let stem = format!("LE{company_ruc}{period}{}{information}11", format.code());
    let text_path = output_dir.join(format!("{stem}.TXT"));
    let review_path = output_dir.join(format!("{stem}-review.csv"));
    write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

fn apply_regime_81(record: &mut ctcpl533::PLERecord, regime: Regime) -> Result<(), Box<dyn Error>> {
    if matches!(regime, Regime::General) {
        return Ok(());
    }
    if record[41] == "9" {
        return Err(
            "RER mode cannot identify the original monthly sequence for state-9 rows".into(),
        );
    }
    let sequence = rer_sequence(&record[2])?;
    record[1] = sequence;
    record[2] = "M-RER".into();
    Ok(())
}

fn simplified_record(
    source: &ctcpl533::PLERecord,
    regime: Regime,
) -> Result<Vec<String>, Box<dyn Error>> {
    if source.len() != ctcpl533::PLE_COLUMNS.len() {
        return Err("CTCPL533 source record has an invalid field count".into());
    }
    if source[5].len() != 2 || !source[5].bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("PLE 8.3 document type must be a two-digit SUNAT code".into());
    }
    if matches!(
        source[5].as_str(),
        "02" | "04" | "07" | "08" | "91" | "97" | "98"
    ) {
        return Err(format!(
            "document type {} is not supported by PLE Format 8.3",
            source[5]
        )
        .into());
    }
    if matches!(source[5].as_str(), "50" | "52") {
        return Err("PLE 8.3 DUA/DSI issue-year mapping is not verified".into());
    }
    if !source[29].is_empty() {
        return Err("PLE 8.3 has no separate reference customs-office field".into());
    }
    if !source[35].is_empty() || !source[39].is_empty() {
        return Err("PLE 8.3 cannot represent contract/project or DNI/RUC error fields".into());
    }
    for index in [15, 16, 17, 18, 19] {
        if parse_amount(&source[index], "purchase amount")? != 0 {
            return Err("PLE 8.3 supports taxable acquisitions only; other taxable bases and unaffected purchases need Format 8.1".into());
        }
    }

    let other_taxes = parse_amount(&source[20], "ISC")?
        .checked_add(parse_amount(&source[22], "other taxes")?)
        .ok_or("simplified other-tax total overflow")?;
    let mut record = vec![String::new(); PLE_83_COLUMNS.len()];
    for (target, source_index) in [
        (0, 0),
        (1, 1),
        (2, 2),
        (3, 3),
        (4, 4),
        (5, 5),
        (6, 6),
        (7, 8),
        (8, 9),
        (9, 10),
        (10, 11),
        (11, 12),
        (12, 13),
        (13, 14),
        (14, 21),
        (16, 23),
        (17, 24),
        (18, 25),
        (19, 26),
        (20, 27),
        (21, 28),
        (22, 30),
        (23, 31),
        (24, 32),
        (25, 33),
        (26, 34),
        (27, 36),
        (28, 37),
        (29, 38),
        (30, 40),
        (31, 41),
    ] {
        record[target] = source[source_index].clone();
    }
    record[15] = money(other_taxes);
    apply_regime_83(&mut record, regime)?;
    validate_record(&record)?;
    Ok(record)
}

fn apply_regime_83(record: &mut [String], regime: Regime) -> Result<(), Box<dyn Error>> {
    if matches!(regime, Regime::General) {
        return Ok(());
    }
    if record[31] == "9" {
        return Err(
            "RER mode cannot identify the original monthly sequence for state-9 rows".into(),
        );
    }
    let sequence = record[2].clone();
    record[1] = rer_sequence(&sequence)?;
    record[2] = "M-RER".into();
    Ok(())
}

fn rer_sequence(entry_number: &str) -> Result<String, Box<dyn Error>> {
    let sequence = entry_number
        .strip_prefix('M')
        .ok_or("RER entry_number must start with M")?;
    if sequence.is_empty() || !sequence.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("RER entry_number must contain M followed by digits".into());
    }
    Ok(sequence.to_owned())
}

fn validate_record(record: &[String]) -> Result<(), Box<dyn Error>> {
    if record.len() != PLE_83_COLUMNS.len() {
        return Err("PLE 8.3 record must contain 32 fields".into());
    }
    for (index, field) in record.iter().enumerate() {
        if field.contains(['|', '\r', '\n']) {
            return Err(format!("PLE field {} contains a record delimiter", index + 1).into());
        }
        if matches!(index, 1 | 2) && field.contains('&') {
            return Err(format!("PLE field {} cannot contain '&'", index + 1).into());
        }
    }
    for (index, label) in [
        (0, "period"),
        (1, "CUO or RER sequence"),
        (2, "entry number"),
        (3, "document date"),
        (5, "document type"),
        (7, "document number"),
        (9, "identity type"),
        (10, "identity number"),
        (11, "supplier name"),
        (16, "total amount"),
        (17, "currency"),
        (31, "state"),
    ] {
        if record[index].is_empty() {
            return Err(format!("PLE 8.3 {label} is required").into());
        }
    }
    if record[0].len() != 8 || !record[0].bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("PLE 8.3 period must use AAAAMM00 format".into());
    }
    if record[1].len() > 40 {
        return Err("PLE 8.3 CUO or RER sequence exceeds 40 characters".into());
    }
    if record[2].len() < 2 || record[2].len() > 10 {
        return Err("PLE 8.3 entry number must contain 2 to 10 characters".into());
    }
    if record[2] != "M-RER" && !matches!(record[2].as_bytes().first(), Some(b'A' | b'M' | b'C')) {
        return Err("PLE 8.3 entry number must begin with A, M, or C".into());
    }
    if !matches!(record[17].as_str(), "PEN" | "USD") {
        return Err("PLE 8.3 currency must be PEN or USD".into());
    }
    if !matches!(record[31].as_str(), "0" | "1" | "6" | "7" | "9") {
        return Err("PLE 8.3 state must be 0, 1, 6, 7, or 9".into());
    }
    if !matches!(record[26].as_str(), "" | "1" | "2" | "3" | "4" | "5") {
        return Err("PLE 8.3 goods_service_type must be blank or 1 through 5".into());
    }
    Ok(())
}

fn validate_unique_keys(records: &[Vec<String>]) -> Result<(), Box<dyn Error>> {
    let mut keys = std::collections::HashSet::new();
    for (index, record) in records.iter().enumerate() {
        let key = (record[0].clone(), record[1].clone(), record[2].clone());
        if !keys.insert(key) {
            return Err(format!(
                "PLE row {} duplicates the period, CUO/sequence, and entry-number key",
                index + 1
            )
            .into());
        }
    }
    Ok(())
}

fn parse_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| format!("{label}: {error}").into())
    }
}

fn ple_text(records: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    for record in records {
        validate_record(record)?;
        output.extend_from_slice(record.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    Ok(output)
}

fn review_csv(records: &[Vec<String>], format: Format) -> Result<Vec<u8>, Box<dyn Error>> {
    let columns: &[&str] = match format {
        Format::Complete => &ctcpl533::PLE_COLUMNS,
        Format::Simplified => &PLE_83_COLUMNS,
    };
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(columns)?;
    for record in records {
        writer.write_record(record)?;
    }
    Ok(writer.into_inner()?)
}

fn write_output_pair(
    text_path: &Path,
    text: &[u8],
    review_path: &Path,
    review: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut text_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(text_path)?;
    if let Err(error) = text_file.write_all(text) {
        let _ = fs::remove_file(text_path);
        return Err(error.into());
    }
    let mut review_file = match OpenOptions::new()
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
