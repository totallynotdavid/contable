use std::{
    collections::BTreeMap,
    error::Error,
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
};

use csv::{ReaderBuilder, StringRecord, Writer};

use crate::vouchers::{column, deleted, journal_row_is_deleted};

#[derive(Clone, Default)]
pub(crate) struct Adjunto {
    pub(crate) xml: String,
    pub(crate) pdf: String,
}

struct Tabla {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    subjournal: usize,
    voucher: usize,
    xml: usize,
    pdf: usize,
    deleted: Option<usize>,
}

impl Tabla {
    fn leer(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
        let headers = reader.headers()?.clone();
        let subjournal = column(&headers, "CP_CSUBDIA")?;
        let voucher = column(&headers, "CP_CCOMPRO")?;
        let xml = column(&headers, "CP_CXML")?;
        let pdf = column(&headers, "CP_CPDF")?;
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        for (index, row) in rows.iter().enumerate() {
            if row.len() != headers.len() {
                return Err(
                    format!("CPCARM row {} has the wrong number of fields", index + 2).into(),
                );
            }
            if let Some(column) = deleted_column {
                deleted(&row[column])?;
            }
        }
        Ok(Self {
            headers,
            rows,
            subjournal,
            voucher,
            xml,
            pdf,
            deleted: deleted_column,
        })
    }

    fn matching_rows(&self, subjournal: &str, voucher: &str) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                self.not_deleted(row)
                    && row[self.subjournal].trim() == subjournal
                    && row[self.voucher].trim() == voucher
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn not_deleted(&self, row: &StringRecord) -> bool {
        self.deleted
            .is_none_or(|column| !deleted(&row[column]).expect("_deleted was validated"))
    }

    fn encode(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut writer = Writer::from_writer(Vec::new());
        writer.write_record(self.headers.iter())?;
        for row in &self.rows {
            writer.write_record(row.iter())?;
        }
        writer.flush()?;
        Ok(writer.into_inner()?)
    }
}

pub(crate) fn index(path: &Path) -> Result<BTreeMap<(String, String), Adjunto>, Box<dyn Error>> {
    let table = Tabla::leer(path)?;
    let mut attachments = BTreeMap::new();
    for row in &table.rows {
        if !table.not_deleted(row) {
            continue;
        }
        let key = (
            row[table.subjournal].trim().to_owned(),
            row[table.voucher].trim().to_owned(),
        );
        attachments.entry(key).or_insert_with(|| Adjunto {
            xml: row[table.xml].trim().to_owned(),
            pdf: row[table.pdf].trim().to_owned(),
        });
    }
    Ok(attachments)
}

pub(crate) fn listar(
    path: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let table = Tabla::leer(path)?;
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "subjournal",
        "voucher",
        "CP_FLGXML",
        "CP_FLGPDF",
        "xml_path",
        "pdf_path",
    ])?;
    for index in table.matching_rows(subjournal, voucher) {
        let row = &table.rows[index];
        let xml = row[table.xml].trim();
        let pdf = row[table.pdf].trim();
        if !xml.is_empty() {
            validate_filename(xml)?;
        }
        if !pdf.is_empty() {
            validate_filename(pdf)?;
        }
        writer.write_record([
            subjournal,
            voucher,
            if xml.is_empty() { "" } else { "XML" },
            if pdf.is_empty() { "" } else { "PDF" },
            &display_path(directory, xml),
            &display_path(directory, pdf),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn agregar_pdf(
    journal: &Path,
    path: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    source_pdf: &Path,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_electronic_voucher(journal, subjournal, voucher)?;
    if !directory.is_dir() {
        return Err(format!(
            "attachment directory is not a directory: {}",
            directory.display()
        )
        .into());
    }
    if !source_pdf.is_file()
        || !source_pdf
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
    {
        return Err("source attachment must be an existing PDF file".into());
    }

    let mut table = Tabla::leer(path)?;
    let index = first_matching_row(&table, subjournal, voucher)?;
    let row = &table.rows[index];
    let xml = row[table.xml].trim();
    if xml.is_empty() {
        return Err("CPCARM row has no XML filename for the PDF name".into());
    }
    if !row[table.pdf].trim().is_empty() {
        return Err("CPCARM row already has a PDF attachment".into());
    }
    let filename = pdf_name_from_xml(xml)?;
    let pdf_column = table.pdf;
    let mut values = table.rows[index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    values[pdf_column] = filename.clone();
    table.rows[index] = StringRecord::from(values);
    let output_bytes = table.encode()?;

    let destination = directory.join(&filename);
    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err(format!("attachment already exists: {}", destination.display()).into());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    copy_new_file(source_pdf, &destination)?;
    let write_result = crate::contabilidad::comprobantes::write_new_files(
        &[(output, &output_bytes)],
        &[path, source_pdf],
    );
    if let Err(error) = write_result {
        let _ = fs::remove_file(&destination);
        return Err(error);
    }
    write_action_result(
        &mut out,
        "agregar-pdf",
        subjournal,
        voucher,
        &filename,
        output,
    )?;
    Ok(())
}

pub(crate) fn eliminar_pdf(
    journal: &Path,
    path: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_electronic_voucher(journal, subjournal, voucher)?;
    let mut table = Tabla::leer(path)?;
    let index = first_matching_row(&table, subjournal, voucher)?;
    let filename = table.rows[index][table.pdf].trim().to_owned();
    if filename.is_empty() {
        return Err("CPCARM row has no PDF attachment".into());
    }
    validate_filename(&filename)?;
    let attachment_path = directory.join(&filename);
    let mut values = table.rows[index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    values[table.pdf] = String::new();
    table.rows[index] = StringRecord::from(values);
    let output_bytes = table.encode()?;
    crate::contabilidad::comprobantes::write_new_files(
        &[(output, &output_bytes)],
        &[path, &attachment_path],
    )?;

    match fs::remove_file(&attachment_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            let _ = fs::remove_file(output);
            return Err(error.into());
        }
    }
    write_action_result(
        &mut out,
        "eliminar-pdf",
        subjournal,
        voucher,
        &filename,
        output,
    )?;
    Ok(())
}

fn first_matching_row(
    table: &Tabla,
    subjournal: &str,
    voucher: &str,
) -> Result<usize, Box<dyn Error>> {
    table
        .matching_rows(subjournal, voucher)
        .into_iter()
        .next()
        .ok_or_else(|| {
            format!("CPCARM has no attachment row for voucher {subjournal}/{voucher}").into()
        })
}

fn validate_electronic_voucher(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
) -> Result<(), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(journal)?;
    let headers = reader.headers()?.clone();
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let origin_column = column(&headers, "legacy_corig")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut selected = false;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)?
            || row[subjournal_column].trim() != subjournal
            || row[voucher_column].trim() != voucher
        {
            continue;
        }
        selected = true;
        if row[origin_column].trim() != "XM" {
            return Err(
                format!("voucher {subjournal}/{voucher} is not an electronic voucher").into(),
            );
        }
    }
    if !selected {
        return Err(format!("journal has no voucher {subjournal}/{voucher}").into());
    }
    Ok(())
}

fn pdf_name_from_xml(xml: &str) -> Result<String, Box<dyn Error>> {
    let name = xml.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = name
        .rsplit_once('.')
        .ok_or("XML attachment filename has no extension")?;
    if stem.is_empty() || !extension.eq_ignore_ascii_case("xml") {
        return Err("CPCARM CP_CXML must name an XML file".into());
    }
    let filename = format!("{stem}.pdf");
    validate_filename(&filename)?;
    if filename.len() > 40 {
        return Err("derived PDF filename exceeds the 40-byte CPCARM field".into());
    }
    Ok(filename)
}

fn validate_filename(filename: &str) -> Result<(), Box<dyn Error>> {
    if filename.is_empty()
        || filename == "."
        || filename == ".."
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains(':')
        || filename.chars().any(char::is_control)
    {
        return Err("CPCARM attachment name must be a plain filename".into());
    }
    Ok(())
}

fn display_path(directory: &Path, filename: &str) -> String {
    if filename.is_empty() {
        String::new()
    } else {
        directory.join(filename).display().to_string()
    }
}

fn copy_new_file(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    if let Err(error) = std::io::copy(&mut input, &mut output).and_then(|_| output.flush()) {
        let _ = fs::remove_file(destination);
        return Err(error.into());
    }
    Ok(())
}

fn write_action_result(
    out: &mut impl Write,
    action: &str,
    subjournal: &str,
    voucher: &str,
    filename: &str,
    output: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record([
        "action",
        "subjournal",
        "voucher",
        "attachment",
        "cpcarm_output",
        "parity",
    ])?;
    writer.write_record([
        action,
        subjournal,
        voucher,
        filename,
        output.to_string_lossy().as_ref(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}
