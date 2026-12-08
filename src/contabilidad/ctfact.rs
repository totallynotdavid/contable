use crate::{
    contabilidad::comprobantes::valid_date,
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 16] = [
    "year",
    "index_00",
    "index_01",
    "index_02",
    "index_03",
    "index_04",
    "index_05",
    "index_06",
    "index_07",
    "index_08",
    "index_09",
    "index_10",
    "index_11",
    "index_12",
    "created_by",
    "created_on",
];

#[derive(Clone)]
struct IndexRow {
    year: String,
    indexes: [String; 13],
    created_by: String,
    created_on: String,
}

type Indexes = BTreeMap<String, IndexRow>;

pub fn importar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let year = column(&headers, "FA_CAA")?;
    let indexes = (0..=12)
        .map(|month| column(&headers, &format!("FA_C{month:02}")))
        .collect::<Result<Vec<_>, _>>()?;
    let created_by = column(&headers, "FA_USER")?;
    let created_on = column(&headers, "FA_FECREG")?;
    let mut entries = Indexes::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if deleted(&record[is_deleted])? {
            continue;
        }
        let row_number = index + 2;
        let entry = IndexRow {
            year: record[year].trim().to_owned(),
            indexes: std::array::from_fn(|month| record[indexes[month]].trim().to_owned()),
            created_by: record[created_by].trim().to_owned(),
            created_on: legacy_date(&record[created_on])
                .map_err(|error| format!("row {row_number}: {error}"))?,
        };
        validate_entry(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        if entries.insert(entry.year.clone(), entry).is_some() {
            return Err(format!("row {row_number}: duplicate inflation-index year").into());
        }
    }
    write_entries(&entries, out)
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&Indexes::new(), out)
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&parse_entries(&fs::read(path)?)?, out)
}

pub fn consultar(path: &Path, year: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let entries = parse_entries(&fs::read(path)?)?;
    let entry = entries
        .get(year)
        .ok_or_else(|| format!("inflation-index year {year} not found"))?;
    write_entries(&Indexes::from([(year.to_owned(), entry.clone())]), out)
}

pub fn agregar(path: &Path, entry_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let entry = read_entry(entry_path)?;
    if entries.contains_key(&entry.year) {
        return Err(format!("inflation-index year {} already exists", entry.year).into());
    }
    entries.insert(entry.year.clone(), entry);
    write_entries(&entries, out)
}

pub fn modificar(
    path: &Path,
    year: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    let entry = read_entry(entry_path)?;
    if entry.year != year {
        return Err("replacement year must match the selected year".into());
    }
    if !entries.contains_key(year) {
        return Err(format!("inflation-index year {year} not found").into());
    }
    entries.insert(year.to_owned(), entry);
    write_entries(&entries, out)
}

pub fn eliminar(path: &Path, year: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut entries = parse_entries(&fs::read(path)?)?;
    if entries.remove(year).is_none() {
        return Err(format!("inflation-index year {year} not found").into());
    }
    write_entries(&entries, out)
}

fn read_entry(path: &Path) -> Result<IndexRow, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("inflation-index columns must be {}", HEADERS.join(",")).into());
    }
    let mut records = reader.records();
    let record = records.next().ok_or("inflation-index entry is empty")??;
    if record.len() != HEADERS.len() || records.next().is_some() {
        return Err("inflation-index entry must contain one row".into());
    }
    let entry = IndexRow {
        year: record[0].trim().to_owned(),
        indexes: std::array::from_fn(|month| record[month + 1].trim().to_owned()),
        created_by: record[14].trim().to_owned(),
        created_on: record[15].trim().to_owned(),
    };
    validate_entry(&entry)?;
    Ok(entry)
}

fn parse_entries(data: &[u8]) -> Result<Indexes, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("inflation-index columns must be {}", HEADERS.join(",")).into());
    }
    let mut entries = Indexes::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != HEADERS.len() {
            return Err(
                format!("row {}: expected sixteen inflation-index fields", index + 2).into(),
            );
        }
        let entry = IndexRow {
            year: record[0].trim().to_owned(),
            indexes: std::array::from_fn(|month| record[month + 1].trim().to_owned()),
            created_by: record[14].trim().to_owned(),
            created_on: record[15].trim().to_owned(),
        };
        validate_entry(&entry).map_err(|error| format!("row {}: {error}", index + 2))?;
        if entries.insert(entry.year.clone(), entry).is_some() {
            return Err(format!("row {}: duplicate inflation-index year", index + 2).into());
        }
    }
    Ok(entries)
}

fn validate_entry(entry: &IndexRow) -> Result<(), Box<dyn Error>> {
    if entry.year.len() != 4 || !entry.year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must contain four digits".into());
    }
    for (month, value) in entry.indexes.iter().enumerate() {
        let parsed = value
            .parse::<f64>()
            .map_err(|_| format!("index_{month:02} must be a nonnegative number"))?;
        if !parsed.is_finite() || parsed < 0.0 {
            return Err(format!("index_{month:02} must be a nonnegative number").into());
        }
    }
    if entry.created_by.len() > 5 || entry.created_by.chars().any(char::is_control) {
        return Err("created_by must contain at most five bytes".into());
    }
    if !entry.created_on.is_empty() && !valid_date(&entry.created_on) {
        return Err("created_on must be YYYY-MM-DD".into());
    }
    Ok(())
}

fn legacy_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() != 8 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("legacy registration date must contain YYYYMMDD".into());
    }
    let date = format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..]);
    if !valid_date(&date) {
        return Err("invalid legacy registration date".into());
    }
    Ok(date)
}

fn write_entries(entries: &Indexes, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for entry in entries.values() {
        let mut record = vec![entry.year.clone()];
        record.extend(entry.indexes.iter().cloned());
        record.push(entry.created_by.clone());
        record.push(entry.created_on.clone());
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}
