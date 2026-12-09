use std::{collections::BTreeSet, error::Error, fs::OpenOptions, io::Write, path::Path};
use yore::code_pages::CP1252;

const HEADERS: [&str; 13] = [
    "period",
    "employee_code",
    "afp",
    "cuspp",
    "document_type",
    "document_number",
    "paternal_surname",
    "maternal_surname",
    "names",
    "remuneration",
    "voluntary_with_pension",
    "voluntary_without_pension",
    "employer_contribution",
];

const AFP_CODES: [&str; 6] = ["HA", "HO", "NV", "IN", "PR", "RI"];
const LEGACY_TEXT_RECORD_LENGTH: usize = 137;

#[derive(Clone, Debug)]
struct Contribution {
    period: String,
    employee_code: String,
    afp: String,
    cuspp: String,
    document_type: String,
    document_number: String,
    paternal_surname: String,
    maternal_surname: String,
    names: String,
    remuneration: u64,
    voluntary_with_pension: u64,
    voluntary_without_pension: u64,
    employer_contribution: u64,
}

impl Contribution {
    fn key(&self) -> (&str, &str) {
        (&self.period, &self.employee_code)
    }

    fn to_record(&self) -> csv::StringRecord {
        csv::StringRecord::from(vec![
            self.period.clone(),
            self.employee_code.clone(),
            self.afp.clone(),
            self.cuspp.clone(),
            self.document_type.clone(),
            self.document_number.clone(),
            self.paternal_surname.clone(),
            self.maternal_surname.clone(),
            self.names.clone(),
            format_amount(self.remuneration),
            format_amount(self.voluntary_with_pension),
            format_amount(self.voluntary_without_pension),
            format_amount(self.employer_contribution),
        ])
    }
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(
    path: &Path,
    period: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selected_period = period.map(parse_period).transpose()?;
    let records = read_records(path)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for record in records.iter().filter(|record| {
        selected_period
            .as_deref()
            .is_none_or(|month| record.period == month)
    }) {
        writer.write_record(&record.to_record())?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(
    path: &Path,
    period: &str,
    employee_code: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_period(period)?;
    let records = read_records(path)?;
    let record = records
        .iter()
        .find(|record| record.period == period && record.employee_code == employee_code)
        .ok_or("AFP Net contribution not found")?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.write_record(&record.to_record())?;
    writer.flush()?;
    Ok(())
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut records = read_records(path)?;
    let entry = parse_record(&read_single_row(entry_path)?, 2)?;
    if records.iter().any(|record| record.key() == entry.key()) {
        return Err("AFP Net record already exists for this period and employee".into());
    }
    records.push(entry);
    write_records(&records, out)
}

pub fn modificar(
    path: &Path,
    period: &str,
    employee_code: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_period(period)?;
    let replacement = parse_record(&read_single_row(entry_path)?, 2)?;
    if replacement.period != period || replacement.employee_code != employee_code {
        return Err("replacement period and employee code must match the selected record".into());
    }
    let mut records = read_records(path)?;
    let index = records
        .iter()
        .position(|record| record.period == period && record.employee_code == employee_code)
        .ok_or("AFP Net contribution not found")?;
    records[index] = replacement;
    write_records(&records, out)
}

pub fn eliminar(
    path: &Path,
    period: &str,
    employee_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_period(period)?;
    let mut records = read_records(path)?;
    let before = records.len();
    records.retain(|record| record.period != period || record.employee_code != employee_code);
    if records.len() == before {
        return Err("AFP Net contribution not found".into());
    }
    write_records(&records, out)
}

pub fn generar(
    period: &str,
    company_ruc: &str,
    records_path: &Path,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_period(period)?;
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err(format!("output directory does not exist: {}", output_dir.display()).into());
    }

    let mut records: Vec<_> = read_records(records_path)?
        .into_iter()
        .filter(|record| record.period == period)
        .collect();
    if records.is_empty() {
        return Err(format!("no AFP Net contributions found for {period}").into());
    }
    if records.len() > 99_999 {
        return Err("AFP Net text export supports at most 99,999 records".into());
    }
    records.sort_by(|left, right| left.employee_code.cmp(&right.employee_code));

    let path = output_dir.join(format!("AFP_{company_ruc}M_{period}.txt"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    for (index, record) in records.iter().enumerate() {
        let line = render_legacy_text(record, index + 1)?;
        file.write_all(&line)?;
        file.write_all(b"\r\n")?;
    }
    file.flush()?;

    writeln!(
        out,
        "created {} ({} independent workers)",
        path.display(),
        records.len()
    )?;
    Ok(())
}

fn read_records(path: &Path) -> Result<Vec<Contribution>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("AFP Net columns must be {}", HEADERS.join(",")).into());
    }
    let mut records = Vec::new();
    let mut keys = BTreeSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != HEADERS.len() {
            return Err(format!("row {}: expected {} fields", index + 2, HEADERS.len()).into());
        }
        let record = parse_record(&row, index + 2)?;
        if !keys.insert((record.period.clone(), record.employee_code.clone())) {
            return Err(format!("row {}: duplicate period and employee code", index + 2).into());
        }
        records.push(record);
    }
    Ok(records)
}

fn parse_record(
    row: &csv::StringRecord,
    row_number: usize,
) -> Result<Contribution, Box<dyn Error>> {
    if row.len() != HEADERS.len() {
        return Err(format!("row {row_number}: expected {} fields", HEADERS.len()).into());
    }
    let period = parse_period(field(row, 0))?;
    let employee_code = validate_text(field(row, 1), "employee code", 18, false, row_number)?;
    let afp = field(row, 2).trim().to_ascii_uppercase();
    if !AFP_CODES.contains(&afp.as_str()) {
        return Err(format!(
            "row {row_number}: AFP must be one of {}",
            AFP_CODES.join(", ")
        )
        .into());
    }
    let cuspp = validate_text(field(row, 3), "CUSPP", 12, false, row_number)?;
    if !cuspp.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("row {row_number}: CUSPP must contain only letters and digits").into());
    }
    let document_type = field(row, 4).trim().to_owned();
    if document_type.len() != 1 || !document_type.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row_number}: document type must be one legacy digit").into());
    }
    let document_number = validate_text(field(row, 5), "document number", 20, false, row_number)?;
    let paternal_surname = validate_text(field(row, 6), "paternal surname", 20, false, row_number)?;
    let maternal_surname = validate_text(field(row, 7), "maternal surname", 20, false, row_number)?;
    let names = validate_text(field(row, 8), "names", 20, false, row_number)?;

    Ok(Contribution {
        period,
        employee_code,
        afp,
        cuspp,
        document_type,
        document_number,
        paternal_surname,
        maternal_surname,
        names,
        remuneration: parse_amount(field(row, 9), "remuneration", row_number)?,
        voluntary_with_pension: parse_amount(
            field(row, 10),
            "voluntary contribution with pension purpose",
            row_number,
        )?,
        voluntary_without_pension: parse_amount(
            field(row, 11),
            "voluntary contribution without pension purpose",
            row_number,
        )?,
        employer_contribution: parse_amount(field(row, 12), "employer contribution", row_number)?,
    })
}

fn validate_text(
    value: &str,
    label: &str,
    max_bytes: usize,
    allow_empty: bool,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if (!allow_empty && value.is_empty()) || value.chars().any(char::is_control) {
        return Err(
            format!("row {row_number}: {label} is empty or contains a control character").into(),
        );
    }
    let encoded = CP1252
        .encode(value)
        .map_err(|_| format!("row {row_number}: {label} is not representable in Windows-1252"))?;
    if encoded.len() > max_bytes {
        return Err(format!("row {row_number}: {label} exceeds {max_bytes} encoded bytes").into());
    }
    Ok(value.to_owned())
}

fn parse_amount(value: &str, label: &str, row_number: usize) -> Result<u64, Box<dyn Error>> {
    let value = value.trim();
    let (integer, fraction) = match value.split_once('.') {
        Some((integer, fraction)) if !fraction.contains('.') => (integer, fraction),
        Some(_) => {
            return Err(format!("row {row_number}: {label} must use decimal notation").into());
        }
        None => (value, ""),
    };
    if integer.is_empty()
        || integer.len() > 7
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("row {row_number}: {label} must be 0 through 9,999,999.99 with at most two decimal places").into());
    }
    let whole = integer.parse::<u64>()?;
    let decimal = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>()? * 10,
        _ => fraction.parse::<u64>()?,
    };
    Ok(whole * 100 + decimal)
}

fn render_legacy_text(record: &Contribution, sequence: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::with_capacity(LEGACY_TEXT_RECORD_LENGTH);
    output.extend(format!("{sequence:05}").bytes());
    append_text_field(&mut output, &record.cuspp, 12, "CUSPP")?;
    output.extend(record.document_type.bytes());
    append_text_field(&mut output, &record.document_number, 20, "document number")?;
    append_text_field(
        &mut output,
        &record.paternal_surname,
        20,
        "paternal surname",
    )?;
    append_text_field(
        &mut output,
        &record.maternal_surname,
        20,
        "maternal surname",
    )?;
    append_text_field(&mut output, &record.names, 20, "names")?;
    for amount in [
        record.remuneration,
        record.voluntary_with_pension,
        record.voluntary_without_pension,
        record.employer_contribution,
    ] {
        output.extend(format!("{amount:09}").bytes());
    }
    output.push(b'I');
    output.extend(record.afp.bytes());
    if output.len() != LEGACY_TEXT_RECORD_LENGTH {
        return Err("internal AFP Net text record length mismatch".into());
    }
    Ok(output)
}

fn append_text_field(
    output: &mut Vec<u8>,
    value: &str,
    width: usize,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    let encoded = CP1252
        .encode(value)
        .map_err(|_| format!("{label} is not representable in Windows-1252"))?;
    if encoded.len() > width {
        return Err(format!("{label} exceeds {width} encoded bytes").into());
    }
    output.extend(encoded.iter().copied());
    output.resize(output.len() + width - encoded.len(), b' ');
    Ok(())
}

fn write_records(records: &[Contribution], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for record in records {
        writer.write_record(&record.to_record())?;
    }
    writer.flush()?;
    Ok(())
}

fn read_single_row(path: &Path) -> Result<csv::StringRecord, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("entry columns must be {}", HEADERS.join(",")).into());
    }
    let row = reader.records().next().ok_or("entry file is empty")??;
    if row.len() != HEADERS.len() || reader.records().next().is_some() {
        return Err(format!(
            "entry file must contain one row of {} fields",
            HEADERS.len()
        )
        .into());
    }
    Ok(row)
}

fn parse_period(value: &str) -> Result<String, Box<dyn Error>> {
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("period must use YYYYMM".into());
    }
    let month = value[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be between 01 and 12".into());
    }
    Ok(value.to_owned())
}

fn format_amount(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn field(row: &csv::StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default()
}
