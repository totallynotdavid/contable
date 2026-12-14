use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, path::Path};

const HEADERS: [&str; 13] = [
    "DF_CSUBDIA",
    "DF_CCOMPRO",
    "DF_CSECCOM",
    "DF_CSECREF",
    "DF_CTIPDOC",
    "DF_CSERDOC",
    "DF_CNUMDOC",
    "DF_DFECDOC",
    "DF_NBASIMN",
    "DF_NBASIUS",
    "DF_NIGVMN",
    "DF_NIGVUS",
    "DF_CMAQREG",
];

pub(crate) struct Reference {
    pub subjournal: String,
    pub voucher: String,
    pub detail_sequence: u16,
    pub document_type: String,
    pub series: String,
    pub number: String,
    pub date: String,
}

pub(crate) fn write(source: &Path, references: &[Reference]) -> Result<Vec<u8>, Box<dyn Error>> {
    let source_data = (source != Path::new("-"))
        .then(|| fs::read(source))
        .transpose()?;
    let mut existing = Vec::new();
    let headers = if let Some(source_data) = &source_data {
        let mut reader = ReaderBuilder::new()
            .flexible(false)
            .from_reader(source_data.as_slice());
        let headers = reader.headers()?.clone();
        existing = reader.records().collect::<Result<Vec<_>, _>>()?;
        headers
    } else {
        let mut headers = StringRecord::new();
        for field in HEADERS {
            headers.push_field(field);
        }
        headers
    };
    let columns = HEADERS
        .iter()
        .map(|field| column(&headers, field))
        .collect::<Result<Vec<_>, _>>()?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let mut keys = HashSet::new();
    for (index, row) in existing.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("CTDOCF row {} has the wrong number of fields", index + 2).into());
        }
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        let key = key(row, &columns);
        if key.iter().any(String::is_empty) {
            return Err(format!("CTDOCF row {} has an incomplete reference key", index + 2).into());
        }
        if !keys.insert(key) {
            return Err(format!("CTDOCF row {} duplicates a reference key", index + 2).into());
        }
    }

    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(headers.iter())?;
    for row in &existing {
        writer.write_record(row.iter())?;
    }
    for reference in references {
        let mut row = vec![String::new(); headers.len()];
        let key = [
            reference.subjournal.clone(),
            reference.voucher.clone(),
            format!("{:04}", reference.detail_sequence),
            "01".to_owned(),
        ];
        if !keys.insert(key.to_vec()) {
            return Err(format!(
                "CTDOCF already has reference 01 for voucher {}/{} detail {:04}",
                reference.subjournal, reference.voucher, reference.detail_sequence
            )
            .into());
        }
        row[columns[0]] = key[0].clone();
        row[columns[1]] = key[1].clone();
        row[columns[2]] = key[2].clone();
        row[columns[3]] = key[3].clone();
        row[columns[4]] = document_type(&reference.document_type).to_owned();
        row[columns[5]] = reference.series.clone();
        row[columns[6]] = format!("{}-{}", reference.series, padded_number(&reference.number));
        row[columns[7]] = reference.date.clone();
        for column in &columns[8..12] {
            row[*column] = "0.00".to_owned();
        }
        if let Some(column) = deleted_column {
            row[column] = "false".to_owned();
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn column(headers: &StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, field)| *field == name)
        .map(|(index, _)| index);
    let column = matches
        .next()
        .ok_or_else(|| format!("CTDOCF CSV needs a {name} column"))?;
    if matches.next().is_some() {
        return Err(format!("CTDOCF CSV has more than one {name} column").into());
    }
    Ok(column)
}

fn key(row: &StringRecord, columns: &[usize]) -> Vec<String> {
    columns[..4]
        .iter()
        .map(|column| row[*column].trim().to_owned())
        .collect()
}

fn document_type(document_type: &str) -> &str {
    match document_type {
        "01" => "FT",
        "03" => "BV",
        _ => document_type,
    }
}

fn padded_number(number: &str) -> String {
    let characters = number.trim().chars().collect::<Vec<_>>();
    let suffix = &characters[characters.len().saturating_sub(7)..];
    format!(
        "{}{}",
        "0".repeat(7 - suffix.len()),
        suffix.iter().copied().collect::<String>()
    )
}
