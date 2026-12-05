use crate::contabilidad::comprobantes;
use crate::contabilidad::subdiarios;
use crate::vouchers::column;
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 3] = ["month", "subjournal", "last_number"];

type Key = (String, String);
type Counters = BTreeMap<Key, u16>;

fn parse(data: &[u8]) -> Result<Counters, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("numbering CSV columns must be month,subjournal,last_number".into());
    }
    let month = column(&headers, "month")?;
    let subjournal = column(&headers, "subjournal")?;
    let last_number = column(&headers, "last_number")?;
    let mut counters = Counters::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        validate_month(&record[month])?;
        validate_subjournal(&record[subjournal])?;
        let number = parse_number(&record[last_number], index + 2)?;
        let key = (record[month].to_owned(), record[subjournal].to_owned());
        if counters.insert(key.clone(), number).is_some() {
            return Err(format!(
                "duplicate numbering row for month {} subjournal {}",
                key.0, key.1
            )
            .into());
        }
    }
    Ok(counters)
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes()[4] != b'-'
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err(format!("invalid numbering month {month}").into());
    }
    Ok(())
}

fn validate_subjournal(subjournal: &str) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty()
        || subjournal.len() > 2
        || !subjournal.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("subjournal must contain one or two letters or digits".into());
    }
    Ok(())
}

fn parse_number(value: &str, row: usize) -> Result<u16, Box<dyn Error>> {
    let number = value
        .parse::<u16>()
        .map_err(|_| format!("row {row}: last number must be an integer from 0000 to 9999"))?;
    if number > 9999 {
        return Err(format!("row {row}: last number must be an integer from 0000 to 9999").into());
    }
    Ok(number)
}

fn write(counters: Counters, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for ((month, subjournal), number) in counters {
        writer.write_record([month, subjournal, format!("{number:04}")])?;
    }
    writer.flush()?;
    Ok(())
}

fn serialize(counters: Counters) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    write(counters, &mut output)?;
    Ok(output)
}

fn read(path: &Path) -> Result<Counters, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

fn validate_subjournals(
    counters: &Counters,
    valid_codes: &HashSet<String>,
) -> Result<(), Box<dyn Error>> {
    for ((month, subjournal), _) in counters {
        if !valid_codes.contains(subjournal) {
            return Err(format!(
                "numbering for {month} references unknown subjournal {subjournal}"
            )
            .into());
        }
    }
    Ok(())
}

fn set_number(
    path: &Path,
    subjournals: &Path,
    month: &str,
    subjournal: &str,
    last_number: &str,
    insert: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    validate_subjournal(subjournal)?;
    let number = parse_number(last_number, 0)?;
    let mut counters = read(path)?;
    let valid_codes = subdiarios::codigos_validos(&fs::read(subjournals)?)?;
    validate_subjournals(&counters, &valid_codes)?;
    if !valid_codes.contains(subjournal) {
        return Err(format!("unknown subjournal {subjournal}").into());
    }
    let key = (month.to_owned(), subjournal.to_owned());
    if insert && counters.contains_key(&key) {
        return Err("numbering row already exists".into());
    }
    if !insert && !counters.contains_key(&key) {
        return Err("numbering row not found".into());
    }
    counters.insert(key, number);
    write(counters, out)
}

pub fn consultar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let counters = read(path)?;
    let query = query.to_lowercase();
    let filtered: Counters = counters
        .into_iter()
        .filter(|((month, subjournal), number)| {
            query.is_empty()
                || month.contains(&query)
                || subjournal.contains(&query)
                || format!("{number:04}").contains(&query)
        })
        .collect();
    write(filtered, out)
}

pub fn agregar(
    path: &Path,
    subjournals: &Path,
    month: &str,
    subjournal: &str,
    last_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    set_number(path, subjournals, month, subjournal, last_number, true, out)
}

pub fn modificar(
    path: &Path,
    subjournals: &Path,
    month: &str,
    subjournal: &str,
    last_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    set_number(
        path,
        subjournals,
        month,
        subjournal,
        last_number,
        false,
        out,
    )
}

pub fn eliminar(
    path: &Path,
    subjournals: &Path,
    month: &str,
    subjournal: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    validate_subjournal(subjournal)?;
    let mut counters = read(path)?;
    let valid_codes = subdiarios::codigos_validos(&fs::read(subjournals)?)?;
    validate_subjournals(&counters, &valid_codes)?;
    if !valid_codes.contains(subjournal) {
        return Err(format!("unknown subjournal {subjournal}").into());
    }
    if counters
        .remove(&(month.to_owned(), subjournal.to_owned()))
        .is_none()
    {
        return Err("numbering row not found".into());
    }
    write(counters, out)
}

pub(crate) fn next_number(
    data: &[u8],
    subjournals: &[u8],
    month: &str,
    subjournal: &str,
) -> Result<(String, Vec<u8>), Box<dyn Error>> {
    validate_month(month)?;
    validate_subjournal(subjournal)?;
    let mut counters = parse(data)?;
    let valid_codes = subdiarios::codigos_validos(subjournals)?;
    validate_subjournals(&counters, &valid_codes)?;
    if !valid_codes.contains(subjournal) {
        return Err(format!("unknown subjournal {subjournal}").into());
    }
    let key = (month.to_owned(), subjournal.to_owned());
    let next = counters.get(&key).copied().unwrap_or(0) + 1;
    if next > 9999 {
        return Err(format!("numbering exhausted for {month} subjournal {subjournal}").into());
    }
    counters.insert(key, next);
    let voucher = format!("{}{next:04}", &month[5..7]);
    Ok((voucher, serialize(counters)?))
}

pub(crate) fn read_or_empty(path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    if path.exists() {
        Ok(fs::read(path)?)
    } else {
        Ok(b"month,subjournal,last_number\n".to_vec())
    }
}
