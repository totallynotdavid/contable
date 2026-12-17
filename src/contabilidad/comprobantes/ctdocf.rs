use crate::vouchers::deleted;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

pub(crate) const HEADERS: [&str; 13] = [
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

struct Table {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    columns: Vec<usize>,
    deleted_column: Option<usize>,
}

pub(crate) fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn listar(
    path: &Path,
    subjournal: Option<&str>,
    voucher: Option<&str>,
    detail_sequence: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = read_table(&fs::read(path)?)?;
    let filters = [
        subjournal
            .filter(|value| *value != "-")
            .map(|value| canonical_key_value(0, value))
            .transpose()?,
        voucher
            .filter(|value| *value != "-")
            .map(|value| canonical_key_value(1, value))
            .transpose()?,
        detail_sequence
            .filter(|value| *value != "-")
            .map(|value| canonical_key_value(2, value))
            .transpose()?,
    ];
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(&table.headers)?;
    for row in &table.rows {
        if !active(row, table.deleted_column)? {
            continue;
        }
        let mut matches = true;
        for (index, filter) in filters.iter().enumerate() {
            if let Some(filter) = filter
                && canonical_key_value(index, &row[table.columns[index]])? != *filter
            {
                matches = false;
                break;
            }
        }
        if !matches {
            continue;
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn consultar(
    path: &Path,
    subjournal: &str,
    voucher: &str,
    detail_sequence: &str,
    reference_sequence: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = read_table(&fs::read(path)?)?;
    let key = [
        canonical_key_value(0, subjournal)?,
        canonical_key_value(1, voucher)?,
        canonical_key_value(2, detail_sequence)?,
        canonical_key_value(3, reference_sequence)?,
    ];
    let mut matching = None;
    for row in &table.rows {
        if !active(row, table.deleted_column)? {
            continue;
        }
        if keys_match(row, &table.columns, &key)? {
            if matching.replace(row).is_some() {
                return Err("CTDOCF reference key is not unique".into());
            }
        }
    }
    let row = matching.ok_or_else(|| {
        format!(
            "CTDOCF reference {}/{}/{}/{} was not found",
            key[0], key[1], key[2], key[3]
        )
    })?;
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(&table.headers)?;
    writer.write_record(row)?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn agregar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    document_types: &Path,
    input: &Path,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = read_table(&fs::read(source)?)?;
    let mut values = read_entry(input, false)?;
    validate_document_fields(&mut values, document_types)?;
    super::validar_referencias_voucher_editables(
        periods, states, journal, &values[0], &values[1], &values[2],
    )?;
    let selected_detail = [values[0].clone(), values[1].clone(), values[2].clone()];
    let mut next_sequence = 1_u16;
    for row in &table.rows {
        if !active(row, table.deleted_column)? {
            continue;
        }
        if keys_match(row, &table.columns, &selected_detail)? {
            let sequence = row[table.columns[3]]
                .trim()
                .parse::<u16>()
                .map_err(|_| "CTDOCF reference sequence must be numeric")?;
            if sequence > 99 {
                return Err("CTDOCF reference sequence exceeds 99".into());
            }
            next_sequence = next_sequence.max(sequence + 1);
        }
    }
    if next_sequence > 99 {
        return Err("CTDOCF detail already has the maximum 99 references".into());
    }
    values[3] = format!("{next_sequence:02}");
    let mut row = vec![String::new(); table.headers.len()];
    for (index, column) in table.columns.iter().enumerate() {
        row[*column] = values[index].clone();
    }
    if let Some(column) = table.deleted_column {
        row[column] = "false".to_owned();
    }
    table.rows.push(StringRecord::from(row));
    let bytes = write_table(&table)?;
    super::write_new_files(
        &[(output, &bytes)],
        &[periods, states, journal, source, document_types, input],
    )?;
    let mut summary = Writer::from_writer(out);
    summary.write_record([
        "operation",
        "subjournal",
        "voucher",
        "detail_sequence",
        "reference_sequence",
    ])?;
    summary.write_record([
        "added",
        &values[0],
        &values[1],
        &values[2],
        &format!("{next_sequence:02}"),
    ])?;
    summary.flush()?;
    Ok(())
}

pub(crate) fn modificar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    document_types: &Path,
    input: &Path,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = read_table(&fs::read(source)?)?;
    let mut values = read_entry(input, true)?;
    validate_document_fields(&mut values, document_types)?;
    let key = values[..4].to_vec();
    super::validar_referencias_voucher_editables(
        periods, states, journal, &key[0], &key[1], &key[2],
    )?;
    let mut matching = None;
    for (index, row) in table.rows.iter().enumerate() {
        if !active(row, table.deleted_column)? {
            continue;
        }
        if keys_match(row, &table.columns, &key)? {
            if matching.replace(index).is_some() {
                return Err("CTDOCF reference key is not unique".into());
            }
        }
    }
    let index = matching.ok_or_else(|| {
        format!(
            "CTDOCF reference {}/{}/{}/{} was not found",
            key[0], key[1], key[2], key[3]
        )
    })?;
    let mut row = table.rows[index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for column in 4..HEADERS.len() {
        row[table.columns[column]] = values[column].clone();
    }
    table.rows[index] = StringRecord::from(row);
    let bytes = write_table(&table)?;
    super::write_new_files(
        &[(output, &bytes)],
        &[periods, states, journal, source, document_types, input],
    )?;
    let mut summary = Writer::from_writer(out);
    summary.write_record([
        "operation",
        "subjournal",
        "voucher",
        "detail_sequence",
        "reference_sequence",
    ])?;
    summary.write_record(["modified", &key[0], &key[1], &key[2], &key[3]])?;
    summary.flush()?;
    Ok(())
}

pub(crate) fn eliminar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    source: &Path,
    subjournal: &str,
    voucher: &str,
    detail_sequence: &str,
    reference_sequence: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = read_table(&fs::read(source)?)?;
    let key = [
        canonical_key_value(0, subjournal)?,
        canonical_key_value(1, voucher)?,
        canonical_key_value(2, detail_sequence)?,
        canonical_key_value(3, reference_sequence)?,
    ];
    super::validar_referencias_voucher_editables(
        periods, states, journal, &key[0], &key[1], &key[2],
    )?;
    let mut matching = None;
    for (index, row) in table.rows.iter().enumerate() {
        if !active(row, table.deleted_column)? {
            continue;
        }
        if keys_match(row, &table.columns, &key)? {
            if matching.replace(index).is_some() {
                return Err("CTDOCF reference key is not unique".into());
            }
        }
    }
    let index = matching.ok_or_else(|| {
        format!(
            "CTDOCF reference {}/{}/{}/{} was not found",
            key[0], key[1], key[2], key[3]
        )
    })?;
    table.rows.remove(index);
    let bytes = write_table(&table)?;
    super::write_new_files(&[(output, &bytes)], &[periods, states, journal, source])?;
    let mut summary = Writer::from_writer(out);
    summary.write_record([
        "operation",
        "subjournal",
        "voucher",
        "detail_sequence",
        "reference_sequence",
    ])?;
    summary.write_record(["deleted", &key[0], &key[1], &key[2], &key[3]])?;
    summary.flush()?;
    Ok(())
}

fn read_table(data: &[u8]) -> Result<Table, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("CTDOCF has an empty or duplicate column".into());
    }
    let columns = HEADERS
        .iter()
        .map(|field| column(&headers, field))
        .collect::<Result<Vec<_>, _>>()?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    let table = Table {
        headers,
        rows,
        columns,
        deleted_column,
    };
    let mut keys = HashSet::new();
    for (index, row) in table.rows.iter().enumerate() {
        if row.len() != table.headers.len() {
            return Err(format!("CTDOCF row {} has the wrong number of fields", index + 2).into());
        }
        if !active(row, table.deleted_column)? {
            continue;
        }
        let key = (0..4)
            .map(|column| canonical_key_value(column, &row[table.columns[column]]))
            .collect::<Result<Vec<_>, _>>()?;
        if key.iter().any(String::is_empty) {
            return Err(format!("CTDOCF row {} has an incomplete reference key", index + 2).into());
        }
        if !keys.insert(key) {
            return Err(format!("CTDOCF row {} duplicates a reference key", index + 2).into());
        }
    }
    Ok(table)
}

fn read_entry(path: &Path, require_sequence: bool) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("CTMOVI60 input columns must be {}", HEADERS.join(",")).into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    let [row]: [StringRecord; 1] = rows
        .try_into()
        .map_err(|_| "CTMOVI60 input must contain exactly one reference row")?;
    if row.len() != HEADERS.len() {
        return Err("CTMOVI60 input row has the wrong number of fields".into());
    }
    let mut values = row
        .iter()
        .map(|value| value.trim().to_owned())
        .collect::<Vec<_>>();
    values[0] = padded_or_preserved(&values[0], 2, "subjournal")?;
    values[1] = padded_or_preserved(&values[1], 6, "voucher")?;
    values[2] = padded(&values[2], 4, "detail sequence")?;
    if require_sequence {
        values[3] = padded(&values[3], 2, "reference sequence")?;
    } else if !values[3].is_empty() {
        return Err("DF_CSECREF must be blank when adding; CTMOVI60 assigns it".into());
    }
    Ok(values)
}

fn validate_document_fields(
    values: &mut [String],
    document_types: &Path,
) -> Result<(), Box<dyn Error>> {
    let document_type = values[4].trim();
    if document_type.is_empty() || document_type.chars().count() > 2 {
        return Err("DF_CTIPDOC must contain one or two characters".into());
    }
    if !crate::contabilidad::tipos_documento::load_names(document_types, "06")?
        .contains_key(document_type)
    {
        return Err(format!("Table 06 has no document type {document_type}").into());
    }
    values[4] = document_type.to_owned();
    values[5] = values[5].trim().to_owned();
    if values[5].chars().any(char::is_control) {
        return Err("DF_CSERDOC cannot contain control characters".into());
    }
    values[6] = values[6].trim().to_owned();
    if values[6].is_empty()
        || values[6].chars().count() > 30
        || values[6].chars().any(char::is_control)
    {
        return Err("DF_CNUMDOC must contain 1 to 30 characters".into());
    }
    values[7] = values[7].trim().to_owned();
    if !crate::contabilidad::fechas::valid_date(&values[7]) {
        return Err("DF_DFECDOC must be a valid YYYY-MM-DD date".into());
    }
    for (index, label, limit) in [
        (8, "DF_NBASIMN", 99_999_999_999_i128),
        (10, "DF_NIGVMN", 9_999_999_999_i128),
    ] {
        let amount = if values[index].is_empty() {
            0
        } else {
            crate::contabilidad::importes::cents(&values[index])?
        };
        if amount < 0 || amount > limit {
            return Err(format!("{label} is outside the CTMOVI60 range").into());
        }
        values[index] = crate::contabilidad::importes::money(amount);
    }
    let base = crate::contabilidad::importes::cents(&values[8])?;
    let tax = crate::contabilidad::importes::cents(&values[10])?;
    if tax > base {
        return Err("DF_NIGVMN cannot exceed DF_NBASIMN".into());
    }
    for (index, label) in [(9, "DF_NBASIUS"), (11, "DF_NIGVUS")] {
        let amount = if values[index].is_empty() {
            0
        } else {
            crate::contabilidad::importes::cents(&values[index])?
        };
        if amount != 0 {
            return Err(format!("CTMOVI60 stores {label} as zero").into());
        }
        values[index] = "0.00".to_owned();
    }
    values[12] = values[12].trim().to_owned();
    if values[4] == "TK" {
        if values[12].chars().count() > 20 || values[12].chars().any(char::is_control) {
            return Err("DF_CMAQREG exceeds the 20-character CTMOVI60 field".into());
        }
    } else {
        values[12].clear();
    }
    Ok(())
}

fn write_table(table: &Table) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(&table.headers)?;
    for row in &table.rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn active(row: &StringRecord, deleted_column: Option<usize>) -> Result<bool, Box<dyn Error>> {
    match deleted_column {
        Some(column) => Ok(!deleted(&row[column])?),
        None => Ok(true),
    }
}

fn padded(value: &str, width: usize, label: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{label} must contain digits").into());
    }
    if value.len() > width {
        return Err(format!("{label} exceeds {width} digits").into());
    }
    Ok(format!("{:0>width$}", value, width = width))
}

fn padded_or_preserved(value: &str, width: usize, label: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > width {
        return Err(format!("{label} must contain 1 to {width} characters").into());
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} cannot contain control characters").into());
    }
    if value.bytes().all(|byte| byte.is_ascii_digit()) {
        Ok(format!("{:0>width$}", value, width = width))
    } else {
        Ok(value.to_owned())
    }
}

fn canonical_key_value(index: usize, value: &str) -> Result<String, Box<dyn Error>> {
    match index {
        0 => padded_or_preserved(value, 2, "subjournal"),
        1 => padded_or_preserved(value, 6, "voucher"),
        2 => padded(value, 4, "detail sequence"),
        3 => padded(value, 2, "reference sequence"),
        _ => Err("invalid CTDOCF key field".into()),
    }
}

fn keys_match(
    row: &StringRecord,
    columns: &[usize],
    key: &[String],
) -> Result<bool, Box<dyn Error>> {
    for index in 0..key.len() {
        if canonical_key_value(index, &row[columns[index]])? != key[index] {
            return Ok(false);
        }
    }
    Ok(true)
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
