use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, deleted};
use std::{error::Error, io::Write, path::Path};

const GRID_HEADERS: [&str; 9] = [
    "HO_SUBDIA",
    "HO_COMPRO",
    "HO_FECCOM",
    "HO_TIPDOC",
    "HO_SERDOC",
    "HO_NUMDOC",
    "HO_FECDOC",
    "currency",
    "total",
];

const EDITABLE_FIELDS: [&str; 10] = [
    "HO_FECDOC",
    "HO_TIPDOC",
    "HO_SERDOC",
    "HO_NUMDOC",
    "HO_RUCTRA",
    "HO_PATERNO",
    "HO_MATERNO",
    "HO_NOMBRE",
    "HO_FORMSUS",
    "HO_PORCTA",
];

#[derive(Clone, Copy)]
enum Currency {
    Mn,
    Us,
}

impl Currency {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "MN" => Ok(Self::Mn),
            "US" => Ok(Self::Us),
            _ => Err("currency must be MN or US".into()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Mn => "MN",
            Self::Us => "US",
        }
    }

    fn amount_fields(self) -> [&'static str; 4] {
        match self {
            Self::Mn => ["HO_MNIMPO", "HO_MNCUAR", "HO_MNSOLI", "HO_MNNETO"],
            Self::Us => ["HO_USIMPO", "HO_USCUAR", "HO_USSOLI", "HO_USNETO"],
        }
    }
}

struct Archive {
    headers: csv::StringRecord,
    rows: Vec<csv::StringRecord>,
    deleted_column: Option<usize>,
}

impl Archive {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = csv::Reader::from_path(path)?;
        let headers = reader.headers()?.clone();
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        let mut rows = Vec::new();
        for (index, row) in reader.records().enumerate() {
            let row = row?;
            if row.len() != headers.len() {
                return Err(
                    format!("archive row {} has the wrong number of columns", index + 2).into(),
                );
            }
            rows.push(row);
        }
        Ok(Self {
            headers,
            rows,
            deleted_column,
        })
    }

    fn is_deleted(&self, row: &csv::StringRecord) -> Result<bool, Box<dyn Error>> {
        match self.deleted_column {
            Some(index) => deleted(row.get(index).unwrap_or_default()),
            None => Ok(false),
        }
    }

    fn write(&self, out: impl Write) -> Result<(), Box<dyn Error>> {
        let mut writer = csv::Writer::from_writer(out);
        writer.write_record(&self.headers)?;
        for row in &self.rows {
            writer.write_record(row)?;
        }
        writer.flush()?;
        Ok(())
    }
}

fn validate_period(period: &str) -> Result<(), Box<dyn Error>> {
    if period.len() != 6
        || !period.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&period[4..6].parse::<u8>()?)
    {
        return Err("period must be YYYYMM with a month from 01 through 12".into());
    }
    Ok(())
}

fn normalized_date(value: &str) -> String {
    value.trim().replace('-', "")
}

fn document_key(
    row: &csv::StringRecord,
    date: usize,
    document_type: usize,
    series: usize,
    number: usize,
) -> (String, String, String, String) {
    (
        normalized_date(row.get(date).unwrap_or_default()),
        row.get(document_type).unwrap_or_default().trim().to_owned(),
        row.get(series).unwrap_or_default().trim_end().to_owned(),
        row.get(number).unwrap_or_default().trim_end().to_owned(),
    )
}

fn requested_key(
    date: &str,
    document_type: &str,
    series: &str,
    number: &str,
) -> (String, String, String, String) {
    (
        normalized_date(date),
        document_type.trim().to_owned(),
        series.trim_end().to_owned(),
        number.trim_end().to_owned(),
    )
}

fn require_archive_fields(headers: &csv::StringRecord) -> Result<(), Box<dyn Error>> {
    for name in [
        "HO_PERIODO",
        "HO_SUBDIA",
        "HO_COMPRO",
        "HO_FECCOM",
        "HO_FECDOC",
        "HO_TIPDOC",
        "HO_SERDOC",
        "HO_NUMDOC",
        "HO_PORCTA",
    ] {
        column(headers, name)?;
    }
    for name in EDITABLE_FIELDS {
        column(headers, name)?;
    }
    for name in [
        "HO_MNIMPO",
        "HO_MNCUAR",
        "HO_MNSOLI",
        "HO_MNNETO",
        "HO_USIMPO",
        "HO_USCUAR",
        "HO_USSOLI",
        "HO_USNETO",
    ] {
        column(headers, name)?;
    }
    Ok(())
}

pub fn listar(
    path: &Path,
    period: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_period(period)?;
    let currency = Currency::parse(currency)?;
    let archive = Archive::read(path)?;
    require_archive_fields(&archive.headers)?;
    let period_index = column(&archive.headers, "HO_PERIODO")?;
    let subjournal = column(&archive.headers, "HO_SUBDIA")?;
    let voucher = column(&archive.headers, "HO_COMPRO")?;
    let voucher_date = column(&archive.headers, "HO_FECCOM")?;
    let document_type = column(&archive.headers, "HO_TIPDOC")?;
    let series = column(&archive.headers, "HO_SERDOC")?;
    let number = column(&archive.headers, "HO_NUMDOC")?;
    let document_date = column(&archive.headers, "HO_FECDOC")?;
    let amount = column(&archive.headers, currency.amount_fields()[0])?;

    let mut rows = archive
        .rows
        .iter()
        .filter_map(|row| match archive.is_deleted(row) {
            Ok(false) if row[period_index].trim() == period => Some(Ok(row)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<Result<Vec<_>, _>>()?;
    rows.sort_by_key(|row| document_key(row, document_date, document_type, series, number));

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(GRID_HEADERS)?;
    for row in rows {
        let value = row[amount].trim();
        let total = if value.is_empty() {
            money(0)
        } else {
            money(cents(value)?)
        };
        writer.write_record([
            row[subjournal].as_ref(),
            row[voucher].as_ref(),
            row[voucher_date].as_ref(),
            row[document_type].as_ref(),
            row[series].as_ref(),
            row[number].as_ref(),
            row[document_date].as_ref(),
            currency.label(),
            &total,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar(
    path: &Path,
    date: &str,
    document_type: &str,
    series: &str,
    number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let archive = Archive::read(path)?;
    require_archive_fields(&archive.headers)?;
    let indexes = (
        column(&archive.headers, "HO_FECDOC")?,
        column(&archive.headers, "HO_TIPDOC")?,
        column(&archive.headers, "HO_SERDOC")?,
        column(&archive.headers, "HO_NUMDOC")?,
    );
    let key = requested_key(date, document_type, series, number);
    let matches = archive
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| match archive.is_deleted(row) {
            Ok(false) if document_key(row, indexes.0, indexes.1, indexes.2, indexes.3) == key => {
                Some(Ok(index))
            }
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<Result<Vec<_>, _>>()?;
    match matches.as_slice() {
        [index] => {
            let mut writer = csv::Writer::from_writer(out);
            writer.write_record(&archive.headers)?;
            writer.write_record(&archive.rows[*index])?;
            writer.flush()?;
            Ok(())
        }
        [] => Err("honorarios record not found".into()),
        _ => Err("honorarios document key is not unique".into()),
    }
}

fn read_entry(path: &Path) -> Result<(csv::StringRecord, csv::StringRecord), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut rows = reader.records();
    let row = rows.next().ok_or("edit file must contain one row")??;
    if row.len() != headers.len() || rows.next().is_some() {
        return Err("edit file must contain exactly one row with the header's columns".into());
    }
    Ok((headers, row))
}

fn copy_field(
    target: &mut [String],
    target_headers: &csv::StringRecord,
    source: &csv::StringRecord,
    source_headers: &csv::StringRecord,
    name: &str,
) -> Result<(), Box<dyn Error>> {
    let target_index = column(target_headers, name)?;
    let source_index = column(source_headers, name)?;
    target[target_index] = source.get(source_index).unwrap_or_default().to_owned();
    Ok(())
}

fn canonical_amount(value: &str) -> Result<String, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(money(0));
    }
    Ok(money(cents(value)?))
}

pub fn modificar(
    path: &Path,
    period: &str,
    currency: &str,
    date: &str,
    document_type: &str,
    series: &str,
    number: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_period(period)?;
    let currency = Currency::parse(currency)?;
    let mut archive = Archive::read(path)?;
    require_archive_fields(&archive.headers)?;
    let (entry_headers, entry) = read_entry(entry_path)?;
    require_archive_fields(&entry_headers)?;
    let period_index = column(&archive.headers, "HO_PERIODO")?;
    let date_index = column(&archive.headers, "HO_FECDOC")?;
    let type_index = column(&archive.headers, "HO_TIPDOC")?;
    let series_index = column(&archive.headers, "HO_SERDOC")?;
    let number_index = column(&archive.headers, "HO_NUMDOC")?;
    let key = requested_key(date, document_type, series, number);
    let matching = archive
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| match archive.is_deleted(row) {
            Ok(false)
                if row[period_index].trim() == period
                    && document_key(row, date_index, type_index, series_index, number_index)
                        == key =>
            {
                Some(Ok(index))
            }
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let target_index = match matching.as_slice() {
        [index] => *index,
        [] => return Err("honorarios record not found in selected period".into()),
        _ => return Err("honorarios document key is not unique".into()),
    };
    let entry_period = column(&entry_headers, "HO_PERIODO")?;
    if entry[entry_period].trim() != period {
        return Err("edit row must keep the selected honorarios period".into());
    }

    let mut updated = archive.rows[target_index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for name in EDITABLE_FIELDS {
        copy_field(&mut updated, &archive.headers, &entry, &entry_headers, name)?;
    }
    for name in currency.amount_fields() {
        let source_index = column(&entry_headers, name)?;
        let target_index = column(&archive.headers, name)?;
        let value = canonical_amount(entry.get(source_index).unwrap_or_default())?;
        updated[target_index] = value;
    }
    let updated: csv::StringRecord = updated.into();
    let updated_key = document_key(&updated, date_index, type_index, series_index, number_index);
    if updated_key.0.is_empty() || updated_key.1.is_empty() || updated_key.3.is_empty() {
        return Err("edited document date, type, and number must be non-empty".into());
    }
    for (index, row) in archive.rows.iter().enumerate() {
        if index != target_index
            && !archive.is_deleted(row)?
            && document_key(row, date_index, type_index, series_index, number_index) == updated_key
        {
            return Err("edited honorarios document key already exists".into());
        }
    }
    archive.rows[target_index] = updated;
    archive.write(out)
}
