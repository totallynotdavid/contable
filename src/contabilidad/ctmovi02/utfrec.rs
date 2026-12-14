use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::File,
    io::Write,
    path::Path,
};

use csv::{Reader, ReaderBuilder, StringRecord, Writer};

use crate::vouchers::column;

#[derive(Clone, Default)]
pub(crate) struct Adjunto {
    pub(crate) tipo: String,
    pub(crate) numero: Option<String>,
    pub(crate) archivo_hex: Option<String>,
}

#[derive(Default)]
pub(crate) struct PorComprobante {
    pub(crate) xml: Vec<Adjunto>,
    pub(crate) pdf: Vec<Adjunto>,
}

pub(crate) type Indice = BTreeMap<(String, String), PorComprobante>;

struct Tabla {
    headers: StringRecord,
    subjournal: usize,
    voucher: usize,
    attachment_type: usize,
    attachment_number: usize,
    blob: usize,
}

impl Tabla {
    fn abrir(path: &Path) -> Result<(Reader<File>, Self), Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
        let headers = reader.headers()?.clone();
        let subjournal = column(&headers, "UV_CSUBDIA")?;
        let voucher = column(&headers, "UV_CCOMPRO")?;
        let attachment_type = column(&headers, "UV_CIMATDO")?;
        let attachment_number = column(&headers, "UV_CIMANDO")?;
        let blob = headers
            .iter()
            .position(|header| header == "UV_BARCHIVO_HEX")
            .or_else(|| headers.iter().position(|header| header == "UV_BARCHIVO"))
            .ok_or("UTFREC is missing required column UV_BARCHIVO_HEX or UV_BARCHIVO")?;
        Ok((
            reader,
            Self {
                headers,
                subjournal,
                voucher,
                attachment_type,
                attachment_number,
                blob,
            },
        ))
    }

    fn validate(&self, row: &StringRecord, row_number: usize) -> Result<(), Box<dyn Error>> {
        if row.len() != self.headers.len() {
            return Err(format!("UTFREC row {row_number} has the wrong number of fields").into());
        }
        if !matches!(row[self.attachment_type].trim(), "XML" | "PDF") {
            return Ok(());
        }
        if decode_sql_text(row[self.subjournal].trim())
            .as_deref()
            .map_or(true, |value| value.trim().is_empty())
            || decode_sql_text(row[self.voucher].trim())
                .as_deref()
                .map_or(true, |value| value.trim().is_empty())
        {
            return Err(format!("UTFREC row {row_number} has an empty attachment key").into());
        }
        if !row[self.blob].trim().is_empty() && row[self.blob].trim() != r"\N" {
            normalize_hex(row[self.blob].trim())
                .map_err(|error| format!("UTFREC row {row_number}: {error}"))?;
        }
        Ok(())
    }

    fn matches(
        &self,
        row: &StringRecord,
        kind: &str,
        subjournal: &str,
        voucher: &str,
        number: &str,
    ) -> bool {
        row[self.attachment_type].trim() == kind
            && row[self.subjournal].trim() == subjournal
            && row[self.voucher].trim() == voucher
            && row[self.attachment_number].trim() == number
    }
}

struct UtfrecAlta {
    blob: usize,
    subjournal: usize,
    voucher: usize,
    annex: usize,
    annex_code: usize,
    document_type: usize,
    document_number: usize,
    name: usize,
    origin: usize,
    extension: usize,
    user: usize,
    created_at: usize,
}

impl UtfrecAlta {
    fn new(table: &Tabla) -> Result<Self, Box<dyn Error>> {
        let headers = &table.headers;
        Ok(Self {
            blob: table.blob,
            subjournal: table.subjournal,
            voucher: table.voucher,
            annex: column(headers, "UV_CVANEXO")?,
            annex_code: column(headers, "UV_CCODANE")?,
            document_type: column(headers, "UV_CTIPDOC")?,
            document_number: column(headers, "UV_CNUMDOC")?,
            name: column(headers, "UV_CIMANOM")?,
            origin: column(headers, "UV_CIMAORI")?,
            extension: column(headers, "UV_CIMAEXT")?,
            user: column(headers, "UV_CIMAUSU")?,
            created_at: column(headers, "UV_DIMAFEC")?,
        })
    }
}

struct Timav {
    headers: StringRecord,
    item: usize,
    image: usize,
}

impl Timav {
    fn new(headers: &StringRecord) -> Result<Self, Box<dyn Error>> {
        let image = headers
            .iter()
            .position(|header| header == "UV_IIMAGEN_HEX")
            .or_else(|| headers.iter().position(|header| header == "UV_IIMAGEN"))
            .ok_or("UTIMAV is missing required column UV_IIMAGEN_HEX or UV_IIMAGEN")?;
        Ok(Self {
            headers: headers.clone(),
            item: column(headers, "UV_CITEM")?,
            image,
        })
    }
}

pub(crate) fn index(path: &Path) -> Result<Indice, Box<dyn Error>> {
    let (mut reader, table) = Tabla::abrir(path)?;
    let mut attachments = Indice::new();
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = record?;
        table.validate(&row, row_number)?;
        let kind = row[table.attachment_type].trim();
        if !matches!(kind, "XML" | "PDF") {
            continue;
        }
        let key = (
            decode_sql_text(row[table.subjournal].trim())
                .expect("validated non-null attachment subjournal")
                .trim()
                .to_owned(),
            decode_sql_text(row[table.voucher].trim())
                .expect("validated non-null attachment voucher")
                .trim()
                .to_owned(),
        );
        let encoded = row[table.blob].trim();
        let archivo_hex = if encoded.is_empty() || encoded == r"\N" {
            None
        } else {
            Some(normalize_hex(encoded)?)
        };
        let attachment = Adjunto {
            tipo: kind.to_owned(),
            numero: decode_sql_text(row[table.attachment_number].trim()),
            archivo_hex,
        };
        let voucher_attachments = attachments.entry(key).or_default();
        match kind {
            "XML" => voucher_attachments.xml.push(attachment),
            "PDF" => voucher_attachments.pdf.push(attachment),
            _ => unreachable!("attachment type was filtered above"),
        }
    }
    Ok(attachments)
}

pub(crate) fn decode_sql_text(value: &str) -> Option<String> {
    if value == r"\N" {
        None
    } else if value.starts_with(r"\\") {
        Some(value[1..].to_owned())
    } else {
        Some(value.to_owned())
    }
}

pub(crate) fn encode_sql_text(value: Option<&str>) -> String {
    match value {
        None => r"\N".to_owned(),
        Some(value) if value.starts_with('\\') => format!("\\{value}"),
        Some(value) => value.to_owned(),
    }
}

pub(crate) fn extraer(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = attachment_type(kind)?;
    validate_key(subjournal, voucher)?;
    let (table, row) = matching_record(path, kind, subjournal, voucher, number)?;
    let encoded = row[table.blob].trim();
    if encoded.is_empty() || encoded == r"\N" {
        return Err(format!("UTFREC {kind} attachment has a NULL BLOB").into());
    }
    let bytes = decode_hex(encoded)?;
    crate::contabilidad::comprobantes::write_new_files(&[(output, &bytes)], &[path])?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "attachment_type",
        "subjournal",
        "voucher",
        "attachment_number",
        "output_file",
        "bytes",
        "parity",
    ])?;
    writer.write_record([
        kind,
        subjournal,
        voucher,
        number,
        &output.display().to_string(),
        &bytes.len().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn agregar(
    cartera_path: &Path,
    utfrec_path: &Path,
    timav_path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    year: &str,
    user: &str,
    name: &str,
    source: &Path,
    created_at: &str,
    utfrec_output: &Path,
    timav_output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = attachment_type(kind)?;
    validate_key(subjournal, voucher)?;
    validate_year(year)?;
    validate_timestamp(created_at)?;
    validate_fixed_width(user, 5, "user")?;
    validate_fixed_width(name, 100, "attachment name")?;
    if !source.is_file() {
        return Err(format!("attachment source is not a file: {}", source.display()).into());
    }

    let cartera_row = seleccionar_cartera(cartera_path, subjournal, voucher, year)?;
    let (mut utfrec_reader, utfrec_table) = Tabla::abrir(utfrec_path)?;
    let utfrec_columns = UtfrecAlta::new(&utfrec_table)?;
    let number = siguiente_numero(
        &mut utfrec_reader,
        &utfrec_table,
        &utfrec_columns,
        &cartera_row,
        kind,
        subjournal,
        voucher,
    )?;
    let bytes = std::fs::read(source)?;
    let blob = encode_hex(&bytes);
    let new_row = crear_utfrec(
        &utfrec_table,
        &utfrec_columns,
        &cartera_row,
        kind,
        &number,
        name,
        user,
        created_at,
        &blob,
    )?;
    let mut item_reader = ReaderBuilder::new().flexible(false).from_path(timav_path)?;
    let timav_headers = item_reader.headers()?.clone();
    let timav_table = Timav::new(&timav_headers)?;
    let item = siguiente_item(&mut item_reader, &timav_table)?;

    let inputs = [cartera_path, utfrec_path, timav_path, source];
    let mut write_utfrec = |file: &mut File| {
        let (mut reader, table) = Tabla::abrir(utfrec_path)?;
        let mut writer = Writer::from_writer(file);
        writer.write_record(table.headers.iter())?;
        let mut duplicate = false;
        for (index, record) in reader.records().enumerate() {
            let row = record?;
            table.validate(&row, index + 2)?;
            if table.matches(&row, kind, subjournal, voucher, &number) {
                duplicate = true;
            }
            writer.write_record(row.iter())?;
        }
        if duplicate {
            return Err(format!(
                "UTFREC already has {kind} attachment key {subjournal}/{voucher}/{number}"
            )
            .into());
        }
        writer.write_record(&new_row)?;
        writer.flush()?;
        Ok(())
    };
    let mut write_timav = |file: &mut File| {
        let mut reader = ReaderBuilder::new().flexible(false).from_path(timav_path)?;
        let headers = reader.headers()?.clone();
        let table = Timav::new(&headers)?;
        let mut writer = Writer::from_writer(file);
        writer.write_record(headers.iter())?;
        for record in reader.records() {
            writer.write_record(record?.iter())?;
        }

        let (mut reader, utfrec_table) = Tabla::abrir(utfrec_path)?;
        let utfrec_columns = UtfrecAlta::new(&utfrec_table)?;
        for (index, record) in reader.records().enumerate() {
            let row = record?;
            utfrec_table.validate(&row, index + 2)?;
            if row[utfrec_columns.extension].trim() == kind
                && row[utfrec_table.subjournal].trim() == subjournal
                && row[utfrec_table.voucher].trim() == voucher
            {
                let audit = audit_record(&table, &utfrec_columns, &row, &item)?;
                writer.write_record(&audit)?;
            }
        }
        if new_row[utfrec_columns.extension].trim() == kind {
            let audit = audit_record(&table, &utfrec_columns, &new_row, &item)?;
            writer.write_record(&audit)?;
        }
        writer.flush()?;
        Ok(())
    };
    let mut outputs = [
        (
            utfrec_output,
            &mut write_utfrec as &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
        ),
        (
            timav_output,
            &mut write_timav as &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
        ),
    ];
    crate::contabilidad::comprobantes::write_new_files_with(&mut outputs, &inputs)?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "attachment_type",
        "subjournal",
        "voucher",
        "attachment_number",
        "bytes",
        "utfrec_output",
        "timav_output",
        "parity",
    ])?;
    writer.write_record([
        kind,
        subjournal,
        voucher,
        &number,
        &bytes.len().to_string(),
        &utfrec_output.display().to_string(),
        &timav_output.display().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn eliminar(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let kind = attachment_type(kind)?;
    validate_key(subjournal, voucher)?;
    let mut removed = false;
    crate::contabilidad::comprobantes::write_new_file_with(output, &[path], |file| {
        let (mut reader, table) = Tabla::abrir(path)?;
        let mut writer = Writer::from_writer(file);
        writer.write_record(table.headers.iter())?;
        for (index, record) in reader.records().enumerate() {
            let row_number = index + 2;
            let row = record?;
            table.validate(&row, row_number)?;
            if table.matches(&row, kind, subjournal, voucher, number) {
                if removed {
                    return Err(format!(
                        "UTFREC has duplicate {kind} attachment key {subjournal}/{voucher}/{number}"
                    )
                    .into());
                }
                removed = true;
                continue;
            }
            writer.write_record(row.iter())?;
        }
        if !removed {
            return Err(
                format!("UTFREC has no {kind} attachment {subjournal}/{voucher}/{number}").into(),
            );
        }
        writer.flush()?;
        Ok(())
    })?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "attachment_type",
        "subjournal",
        "voucher",
        "attachment_number",
        "output_catalog",
        "parity",
    ])?;
    writer.write_record([
        kind,
        subjournal,
        voucher,
        number,
        &output.display().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn nombre_archivo(
    cartera_path: &Path,
    general_tables_path: &Path,
    subjournal: &str,
    voucher: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if subjournal.trim().is_empty() || voucher.trim().is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    let mut tables = ReaderBuilder::new()
        .flexible(false)
        .from_path(general_tables_path)?;
    let table_headers = tables.headers()?.clone();
    let table_code = column(&table_headers, "TCOD")?;
    let table_key = column(&table_headers, "TCLAVE")?;
    let table_description = column(&table_headers, "TDESCRI")?;
    let mut sunat_types = BTreeMap::<String, BTreeSet<String>>::new();
    for (index, record) in tables.records().enumerate() {
        let row = record?;
        if row.len() != table_headers.len() {
            return Err(format!("CTTABL row {} has the wrong number of fields", index + 2).into());
        }
        if row[table_code].trim() != "06" {
            continue;
        }
        let key = row[table_key].trim_end();
        if !key.is_empty() {
            sunat_types.entry(key.to_owned()).or_default().insert(
                char_slice(&row[table_description], 58, 2)
                    .trim_end()
                    .to_owned(),
            );
        }
    }

    let mut cartera = ReaderBuilder::new()
        .flexible(false)
        .from_path(cartera_path)?;
    let cartera_headers = cartera.headers()?.clone();
    let sub = column(&cartera_headers, "CP_CSUBDIA")?;
    let number = column(&cartera_headers, "CP_CCOMPRO")?;
    let account_code = column(&cartera_headers, "CP_CCODIGO")?;
    let document_type = column(&cartera_headers, "CP_CTIPDOC")?;
    let document_number = column(&cartera_headers, "CP_CNUMDOC")?;
    let mut names = BTreeSet::new();
    for (index, record) in cartera.records().enumerate() {
        let row = record?;
        if row.len() != cartera_headers.len() {
            return Err(format!("CPCARX row {} has the wrong number of fields", index + 2).into());
        }
        if row[sub].trim_end() != subjournal.trim_end()
            || row[number].trim_end() != voucher.trim_end()
        {
            continue;
        }
        let Some(mapped_types) = sunat_types.get(row[document_type].trim_end()) else {
            names.insert(String::new());
            continue;
        };
        for sunat_type in mapped_types {
            names.insert(
                format!(
                    "{}-{}-{}",
                    row[account_code].trim_end(),
                    sunat_type,
                    row[document_number].trim_end()
                )
                .trim()
                .to_owned(),
            );
        }
    }

    // The SQL ExecuteScalar query has no row order; accept only a stable result.
    if names.len() > 1 {
        return Err(format!(
            "CPCARX generates ambiguous attachment names for {subjournal}/{voucher}"
        )
        .into());
    }
    let name = names.into_iter().next().unwrap_or_default();
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(["subjournal", "voucher", "filename_base", "status", "parity"])?;
    writer.write_record([
        subjournal,
        voucher,
        &name,
        if name.is_empty() {
            "empty"
        } else {
            "generated"
        },
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

fn matching_record(
    path: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
) -> Result<(Tabla, StringRecord), Box<dyn Error>> {
    let (mut reader, table) = Tabla::abrir(path)?;
    let mut selected = None;
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = record?;
        table.validate(&row, row_number)?;
        if table.matches(&row, kind, subjournal, voucher, number) {
            if selected.is_some() {
                return Err(format!(
                    "UTFREC has duplicate {kind} attachment key {subjournal}/{voucher}/{number}"
                )
                .into());
            }
            selected = Some(row);
        }
    }
    let row = selected.ok_or_else(|| {
        format!("UTFREC has no {kind} attachment {subjournal}/{voucher}/{number}")
    })?;
    Ok((table, row))
}

struct Cartera {
    subjournal: String,
    voucher: String,
    annex: String,
    annex_code: String,
    document_type: String,
    document_number: String,
}

fn seleccionar_cartera(
    path: &Path,
    subjournal: &str,
    voucher: &str,
    year: &str,
) -> Result<Cartera, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "CP_CSUBDIA")?;
    let number = column(&headers, "CP_CCOMPRO")?;
    let annex = column(&headers, "CP_CVANEXO")?;
    let code = column(&headers, "CP_CCODIGO")?;
    let document_type = column(&headers, "CP_CTIPDOC")?;
    let document_number = column(&headers, "CP_CNUMDOC")?;
    let date = column(&headers, "CP_DFECCOM")?;
    let mut selected = None;
    let mut selected_annex_code: Option<(String, String)> = None;
    for record in reader.records() {
        let row = record?;
        if row.len() != headers.len() {
            return Err("CPCARX row has the wrong number of fields".into());
        }
        if row[sub].trim() != subjournal || row[number].trim() != voucher {
            continue;
        }
        let association = (row[annex].trim().to_owned(), row[code].trim().to_owned());
        if let Some(previous) = &selected_annex_code {
            if previous != &association {
                return Err(format!(
                    "CPCARX has ambiguous annex keys for voucher {subjournal}/{voucher}"
                )
                .into());
            }
        } else {
            selected_annex_code = Some(association);
        }
        if year_of_sql_date(&row[date]) != Some(year) {
            continue;
        }
        if selected.is_some() {
            return Err(format!(
                "CPCARX has multiple {year} document rows for voucher {subjournal}/{voucher}"
            )
            .into());
        }
        selected = Some(Cartera {
            subjournal: row[sub].trim().to_owned(),
            voucher: row[number].trim().to_owned(),
            annex: row[annex].trim().to_owned(),
            annex_code: row[code].trim().to_owned(),
            document_type: row[document_type].trim().to_owned(),
            document_number: row[document_number].trim().to_owned(),
        });
    }
    selected.ok_or_else(|| {
        format!("CPCARX has no {year} document row for voucher {subjournal}/{voucher}").into()
    })
}

fn siguiente_numero(
    reader: &mut Reader<File>,
    table: &Tabla,
    columns: &UtfrecAlta,
    cartera: &Cartera,
    kind: &str,
    subjournal: &str,
    voucher: &str,
) -> Result<String, Box<dyn Error>> {
    let mut maximum = None;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        table.validate(&row, index + 2)?;
        if row[table.subjournal].trim() != subjournal
            || row[table.voucher].trim() != voucher
            || row[columns.annex].trim() != cartera.annex
            || row[columns.annex_code].trim() != cartera.annex_code
            // ExecInsertUTFREC filters by UV_CTIPDOC even though CIMANDO is its output.
            || row[columns.document_type].trim() != kind
        {
            continue;
        }
        let value = row[columns.document_number].trim();
        if let Ok(value) = value.parse::<i32>() {
            maximum = Some(maximum.map_or(value, |current: i32| current.max(value)));
        } else if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("UTFREC UV_CNUMDOC exceeds SQL INT range: {value}").into());
        }
    }
    let next = maximum
        .unwrap_or(0)
        .checked_add(1)
        .ok_or("UTFREC attachment number exceeds SQL INT range")?;
    Ok(format!("{next:020}"))
}

fn siguiente_item(reader: &mut Reader<File>, table: &Timav) -> Result<String, Box<dyn Error>> {
    let mut maximum = 0_u64;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != table.headers.len() {
            return Err(format!("UTIMAV row {} has the wrong number of fields", index + 2).into());
        }
        let value = row[table.item].trim();
        if !value.is_empty() {
            maximum = maximum.max(
                value
                    .parse::<u64>()
                    .map_err(|_| format!("UTIMAV row {} has a non-numeric UV_CITEM", index + 2))?,
            );
        }
    }
    Ok(maximum
        .checked_add(1)
        .ok_or("UTIMAV UV_CITEM exceeds the supported integer range")?
        .to_string())
}

fn crear_utfrec(
    table: &Tabla,
    columns: &UtfrecAlta,
    cartera: &Cartera,
    kind: &str,
    number: &str,
    name: &str,
    user: &str,
    created_at: &str,
    blob: &str,
) -> Result<StringRecord, Box<dyn Error>> {
    let mut values = vec![String::new(); table.headers.len()];
    put(
        &table.headers,
        &mut values,
        "UV_CSUBDIA",
        &cartera.subjournal,
    )?;
    put(&table.headers, &mut values, "UV_CCOMPRO", &cartera.voucher)?;
    put(&table.headers, &mut values, "UV_CVANEXO", &cartera.annex)?;
    put(
        &table.headers,
        &mut values,
        "UV_CCODANE",
        &cartera.annex_code,
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CTIPDOC",
        &cartera.document_type,
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CNUMDOC",
        &cartera.document_number,
    )?;
    put(&table.headers, &mut values, "UV_CIMATDO", kind)?;
    put(&table.headers, &mut values, "UV_CIMANDO", number)?;
    put(&table.headers, &mut values, "UV_CIMANOM", name)?;
    put(&table.headers, &mut values, "UV_CIMAORI", "CC")?;
    values[table.blob] = blob.to_owned();
    values[columns.user] = user.to_owned();
    values[columns.created_at] = created_at.to_owned();
    values[columns.extension] = kind.to_owned();
    Ok(StringRecord::from(values))
}

fn audit_record(
    table: &Timav,
    columns: &UtfrecAlta,
    source: &StringRecord,
    item: &str,
) -> Result<StringRecord, Box<dyn Error>> {
    let mut values = vec![String::new(); table.headers.len()];
    let created_at = source[columns.created_at].trim();
    let year = year_of_sql_date(created_at).unwrap_or("");
    let encoded = source[columns.blob].trim();
    let image = if encoded.is_empty() {
        String::new()
    } else {
        normalize_hex(encoded)?
    };
    put(&table.headers, &mut values, "UV_CITEM", item)?;
    put(
        &table.headers,
        &mut values,
        "UV_CSUBDIA",
        source[columns.subjournal].trim(),
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CCOMPRO",
        source[columns.voucher].trim(),
    )?;
    put(&table.headers, &mut values, "UV_CANOCOM", year)?;
    put(&table.headers, &mut values, "UV_CVANEXO", "")?;
    put(&table.headers, &mut values, "UV_CCODIGO", "")?;
    put(&table.headers, &mut values, "UV_CTIPDOC", "")?;
    put(&table.headers, &mut values, "UV_CNUMDOC", "")?;
    put(&table.headers, &mut values, "UV_DFECDOC", created_at)?;
    put(&table.headers, &mut values, "UV_DFECCOM", created_at)?;
    // The recovered UTIMAV INSERT maps CIMATDO from CIMAEXT and CIMANDO from CNUMDOC.
    put(
        &table.headers,
        &mut values,
        "UV_CIMATDO",
        source[columns.extension].trim(),
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CIMANDO",
        source[columns.document_number].trim(),
    )?;
    put(&table.headers, &mut values, "UV_CIMADES", "")?;
    put(&table.headers, &mut values, "UV_DIMAFVE", "")?;
    put(
        &table.headers,
        &mut values,
        "UV_CIMANOM",
        source[columns.name].trim(),
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CIMAORI",
        source[columns.origin].trim(),
    )?;
    put(
        &table.headers,
        &mut values,
        "UV_CIMAEXT",
        source[columns.extension].trim(),
    )?;
    values[table.image] = image;
    put(
        &table.headers,
        &mut values,
        "UV_CIMAUSU",
        source[columns.user].trim(),
    )?;
    put(&table.headers, &mut values, "UV_DIMAFEC", created_at)?;
    Ok(StringRecord::from(values))
}

fn put(
    headers: &StringRecord,
    values: &mut [String],
    field: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    values[column(headers, field)?] = value.to_owned();
    Ok(())
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(bytes.len().saturating_mul(2).saturating_add(2));
    encoded.push_str("0x");
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

fn validate_year(year: &str) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("accounting year must be four digits".into());
    }
    Ok(())
}

fn validate_timestamp(value: &str) -> Result<(), Box<dyn Error>> {
    let format = time::format_description::parse_borrowed::<3>(
        "[year]-[month]-[day] [hour]:[minute]:[second]",
    )?;
    time::PrimitiveDateTime::parse(value, &format)?;
    Ok(())
}

fn validate_fixed_width(value: &str, width: usize, name: &str) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() || value.len() > width {
        return Err(format!("{name} must contain 1 to {width} bytes").into());
    }
    Ok(())
}

fn year_of_sql_date(value: &str) -> Option<&str> {
    let date = value.trim();
    let year = date.get(..4)?;
    if year.bytes().all(|byte| byte.is_ascii_digit()) && date.as_bytes().get(4) == Some(&b'-') {
        Some(year)
    } else {
        None
    }
}

fn attachment_type(value: &str) -> Result<&str, Box<dyn Error>> {
    match value {
        "XML" | "PDF" => Ok(value),
        _ => Err("attachment type must be XML or PDF".into()),
    }
}

fn validate_key(subjournal: &str, voucher: &str) -> Result<(), Box<dyn Error>> {
    if subjournal.trim().is_empty() || voucher.trim().is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    Ok(())
}

fn char_slice(value: &str, start: usize, count: usize) -> String {
    value.chars().skip(start).take(count).collect()
}

fn normalize_hex(value: &str) -> Result<String, Box<dyn Error>> {
    let digits = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    if digits.len() % 2 != 0 {
        return Err("UV_BARCHIVO must contain an even number of hexadecimal digits".into());
    }
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("UV_BARCHIVO must be hexadecimal or blank for SQL NULL".into());
    }
    Ok(format!("0x{}", digits.to_ascii_uppercase()))
}

fn decode_hex(value: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let normalized = normalize_hex(value)?;
    let digits = normalized
        .strip_prefix("0x")
        .expect("prefix was normalized");
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for pair in digits.as_bytes().chunks_exact(2) {
        let high = hex_digit(pair[0]).expect("normalized hex digit");
        let low = hex_digit(pair[1]).expect("normalized hex digit");
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}
