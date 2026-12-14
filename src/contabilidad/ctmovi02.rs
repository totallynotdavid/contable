use super::comprobantes;
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

use crate::vouchers::{column, journal_row_is_deleted};

mod adjuntos;

struct ReferenciaDocumento {
    tipo_anexo: String,
    anexo: String,
    tipo_documento: String,
    numero_documento: String,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    search: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    comprobantes::situacion(states, journal, year, month, search, out)
}

pub fn filtrar_estado(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    selection: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let wanted_status = match selection {
        "todos" => None,
        "pendiente" => Some("P"),
        "finalizado" => Some("F"),
        _ => return Err("status selection must be todos, pendiente, or finalizado".into()),
    };
    comprobantes::situacion_con_estado(states, journal, year, month, None, wanted_status, out)
}

pub fn consultar_documentos(
    states: &Path,
    journal: &Path,
    documents: &Path,
    year: &str,
    month: &str,
    selection: &str,
    document_type_filter: Option<&str>,
    document_number_contains: Option<&str>,
    attachment_catalog: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let wanted_status = match selection {
        "todos" => None,
        "pendiente" => Some("P"),
        "finalizado" => Some("F"),
        _ => return Err("status selection must be todos, pendiente, or finalizado".into()),
    };
    if document_type_filter.is_some_and(str::is_empty)
        || document_number_contains.is_some_and(str::is_empty)
    {
        return Err("document filters must be nonempty or omitted".into());
    }

    let mut summary = Vec::new();
    comprobantes::situacion_con_estado(
        states,
        journal,
        year,
        month,
        None,
        wanted_status,
        &mut summary,
    )?;
    let mut summary_reader = csv::Reader::from_reader(summary.as_slice());
    let summary_headers = summary_reader.headers()?.clone();
    let summary_subjournal = column(&summary_headers, "subjournal")?;
    let summary_voucher = column(&summary_headers, "voucher")?;

    let mut document_reader = csv::Reader::from_path(documents)?;
    let document_headers = document_reader.headers()?.clone();
    let document_subjournal = column(&document_headers, "subjournal")?;
    let document_voucher = column(&document_headers, "voucher")?;
    let annex_type = column(&document_headers, "annex_type")?;
    let annex = column(&document_headers, "annex")?;
    let document_type = column(&document_headers, "document_type")?;
    let document_number = column(&document_headers, "document_number")?;
    let mut documents_by_voucher = BTreeMap::<(String, String), Vec<ReferenciaDocumento>>::new();
    for (index, row) in document_reader.records().enumerate() {
        let row = row?;
        if row.len() != document_headers.len() {
            return Err(
                format!("document row {} has the wrong number of columns", index + 2).into(),
            );
        }
        let key = (
            row[document_subjournal].trim().to_owned(),
            row[document_voucher].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("document row {} has an empty voucher key", index + 2).into());
        }
        documents_by_voucher
            .entry(key)
            .or_default()
            .push(ReferenciaDocumento {
                tipo_anexo: row[annex_type].trim().to_owned(),
                anexo: row[annex].trim().to_owned(),
                tipo_documento: row[document_type].trim().to_owned(),
                numero_documento: row[document_number].trim().to_owned(),
            });
    }
    let attachments_by_voucher = attachment_catalog
        .map(adjuntos::index)
        .transpose()?
        .unwrap_or_default();

    let mut writer = csv::Writer::from_writer(out);
    let mut output_headers = summary_headers
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    output_headers
        .extend(["annex_type", "annex", "document_type", "document_number"].map(str::to_owned));
    if attachment_catalog.is_some() {
        output_headers.extend(["CP_FLGXML", "CP_FLGPDF", "CP_CXML", "CP_CPDF"].map(str::to_owned));
    }
    output_headers.push("parity".to_owned());
    writer.write_record(output_headers)?;
    for row in summary_reader.records() {
        let row = row?;
        let key = (
            row[summary_subjournal].to_owned(),
            row[summary_voucher].to_owned(),
        );
        let no_filters = document_type_filter.is_none() && document_number_contains.is_none();
        let empty = Vec::new();
        let references = documents_by_voucher.get(&key).unwrap_or(&empty);
        let attachment = attachments_by_voucher.get(&key);
        if references.is_empty() && no_filters {
            write_document_row(
                &mut writer,
                &row,
                None,
                attachment,
                attachment_catalog.is_some(),
            )?;
        }
        for reference in references {
            if document_type_filter
                .is_some_and(|wanted| !reference.tipo_documento.eq_ignore_ascii_case(wanted))
                || document_number_contains.is_some_and(|wanted| {
                    !reference
                        .numero_documento
                        .to_ascii_lowercase()
                        .contains(&wanted.to_ascii_lowercase())
                })
            {
                continue;
            }
            write_document_row(
                &mut writer,
                &row,
                Some(reference),
                attachment,
                attachment_catalog.is_some(),
            )?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn write_document_row(
    writer: &mut csv::Writer<impl Write>,
    summary: &csv::StringRecord,
    reference: Option<&ReferenciaDocumento>,
    attachment: Option<&adjuntos::Adjunto>,
    include_attachment_fields: bool,
) -> Result<(), Box<dyn Error>> {
    let (annex_type, annex, document_type, document_number) =
        reference.map_or(("", "", "", ""), |reference| {
            (
                reference.tipo_anexo.as_str(),
                reference.anexo.as_str(),
                reference.tipo_documento.as_str(),
                reference.numero_documento.as_str(),
            )
        });
    let mut output = summary.clone();
    for field in [annex_type, annex, document_type, document_number] {
        output.push_field(field);
    }
    if include_attachment_fields {
        let attachment = attachment.cloned().unwrap_or_default();
        output.push_field(if attachment.xml.is_empty() { "" } else { "XML" });
        output.push_field(if attachment.pdf.is_empty() { "" } else { "PDF" });
        output.push_field(&attachment.xml);
        output.push_field(&attachment.pdf);
    }
    output.push_field("partial");
    writer.write_record(&output)?;
    Ok(())
}

pub fn adjuntos_listar(
    catalog: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    adjuntos::listar(catalog, directory, subjournal, voucher, out)
}

pub fn adjuntos_agregar_pdf(
    journal: &Path,
    catalog: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    source_pdf: &Path,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    adjuntos::agregar_pdf(
        journal, catalog, directory, subjournal, voucher, source_pdf, output, out,
    )
}

pub fn adjuntos_eliminar_pdf(
    journal: &Path,
    catalog: &Path,
    directory: &Path,
    subjournal: &str,
    voucher: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    adjuntos::eliminar_pdf(
        journal, catalog, directory, subjournal, voucher, output, out,
    )
}

pub fn detalle(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    comprobantes::situacion(
        states,
        journal,
        year,
        month,
        Some((subjournal, voucher)),
        std::io::sink(),
    )?;

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_description = state_headers
        .iter()
        .position(|header| header == "description");
    let state_conversion = state_headers
        .iter()
        .position(|header| header == "conversion");
    let mut selected_metadata = None;
    for (index, row) in state_reader.records().enumerate() {
        let row = row?;
        if row.len() != state_headers.len() {
            return Err(format!("state row {} has the wrong number of columns", index + 2).into());
        }
        if row.get(state_subjournal) == Some(subjournal) && row.get(state_voucher) == Some(voucher)
        {
            selected_metadata = Some(row);
            break;
        }
    }
    let metadata = selected_metadata.ok_or("voucher status not found")?;
    let status = metadata[state_status].to_owned();
    let description = state_description
        .map(|index| metadata[index].to_owned())
        .unwrap_or_default();
    let conversion = state_conversion
        .map(|index| metadata[index].to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "N".to_owned());

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    for reserved in [
        "voucher_status",
        "voucher_description",
        "voucher_conversion",
        "parity",
    ] {
        if journal_headers.iter().any(|header| header == reserved) {
            return Err(format!("journal column {reserved} is reserved by CTMOVI02").into());
        }
    }
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(
        [
            "voucher_status",
            "voucher_description",
            "voucher_conversion",
            "parity",
        ]
        .into_iter()
        .chain(journal_headers.iter()),
    )?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if row.len() != journal_headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if row.get(journal_subjournal) != Some(subjournal)
            || row.get(journal_voucher) != Some(voucher)
        {
            continue;
        }
        let mut output = csv::StringRecord::new();
        output.push_field(&status);
        output.push_field(&description);
        output.push_field(&conversion);
        output.push_field("partial");
        for value in row.iter() {
            output.push_field(value);
        }
        writer.write_record(&output)?;
    }
    writer.flush()?;
    Ok(())
}
