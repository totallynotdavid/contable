use super::comprobantes;
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

use crate::vouchers::{column, journal_row_is_deleted};

mod adjuntos;
mod sql;
pub(super) mod utfrec;

pub(crate) fn sql_date_parts(value: &str) -> Result<(u16, u8), Box<dyn Error>> {
    comprobantes::date_parts(value)
}

pub(crate) fn sql_like_contains(value: &str, fragment: &str) -> Result<bool, std::io::Error> {
    sql::matches_contains(value, fragment)
}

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
    utfrec_catalog: Option<&Path>,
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
    let attachments_by_voucher = utfrec_catalog
        .map(utfrec::index)
        .transpose()?
        .unwrap_or_default();
    let origins_by_voucher = legacy_origins(journal)?;

    let mut writer = csv::Writer::from_writer(out);
    let mut output_headers = summary_headers
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    output_headers
        .extend(["annex_type", "annex", "document_type", "document_number"].map(str::to_owned));
    if utfrec_catalog.is_some() {
        output_headers.extend(
            [
                "CP_FLGXML",
                "CP_FLGPDF",
                "CP_BXML_HEX",
                "CP_BPDF_HEX",
                "CORIG",
                "CIMATDOXML",
                "CIMANDOXML",
                "CIMATDOPDF",
                "CIMANDOPDF",
            ]
            .map(str::to_owned),
        );
    }
    output_headers.push("parity".to_owned());
    writer.write_record(output_headers)?;
    let mut summary_rows = summary_reader.records().collect::<Result<Vec<_>, _>>()?;
    summary_rows.sort_by(|left, right| {
        (
            left[summary_subjournal].trim(),
            left[summary_voucher].trim(),
        )
            .cmp(&(
                right[summary_subjournal].trim(),
                right[summary_voucher].trim(),
            ))
    });
    for row in summary_rows {
        let key = (
            row[summary_subjournal].trim().to_owned(),
            row[summary_voucher].trim().to_owned(),
        );
        let no_filters = document_type_filter.is_none() && document_number_contains.is_none();
        let empty = Vec::new();
        let references = documents_by_voucher.get(&key).unwrap_or(&empty);
        let matched_references = references
            .iter()
            .filter(|reference| {
                !document_type_filter
                    .is_some_and(|wanted| !reference.tipo_documento.eq_ignore_ascii_case(wanted))
                    && !document_number_contains.is_some_and(|wanted| {
                        !reference
                            .numero_documento
                            .to_ascii_lowercase()
                            .contains(&wanted.to_ascii_lowercase())
                    })
            })
            .collect::<Vec<_>>();
        let include_blank_reference = references.is_empty() && no_filters;
        if matched_references.is_empty() && !include_blank_reference {
            continue;
        }
        let selected_references = if include_blank_reference {
            vec![None]
        } else {
            matched_references.into_iter().map(Some).collect()
        };
        let legacy_origin = origins_by_voucher
            .get(&key)
            .map(String::as_str)
            .unwrap_or("CC");
        for reference in selected_references {
            let attachment_pair = reference.and_then(|_| attachments_by_voucher.get(&key));
            let xml_rows = attachment_pair
                .map(|attachments| attachments.xml.iter().map(Some).collect::<Vec<_>>())
                .filter(|rows| !rows.is_empty())
                .unwrap_or_else(|| vec![None]);
            let pdf_rows = attachment_pair
                .map(|attachments| attachments.pdf.iter().map(Some).collect::<Vec<_>>())
                .filter(|rows| !rows.is_empty())
                .unwrap_or_else(|| vec![None]);
            for xml in &xml_rows {
                for pdf in &pdf_rows {
                    write_document_row(
                        &mut writer,
                        &row,
                        reference,
                        *xml,
                        *pdf,
                        legacy_origin,
                        utfrec_catalog.is_some(),
                    )?;
                }
            }
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn consultar_sql(
    ctccomc: &Path,
    cttabl: &Path,
    cpcarx: &Path,
    utfrec_catalog: &Path,
    year: &str,
    month: &str,
    selection: &str,
    document_type_filter: Option<&str>,
    document_number_contains: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    sql::consultar(
        ctccomc,
        cttabl,
        cpcarx,
        utfrec_catalog,
        year,
        month,
        selection,
        document_type_filter,
        document_number_contains,
        out,
    )
}

fn write_document_row(
    writer: &mut csv::Writer<impl Write>,
    summary: &csv::StringRecord,
    reference: Option<&ReferenciaDocumento>,
    xml: Option<&utfrec::Adjunto>,
    pdf: Option<&utfrec::Adjunto>,
    legacy_origin: &str,
    include_utfrec_fields: bool,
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
    if include_utfrec_fields {
        output.push_field(if xml.is_some_and(|row| row.archivo_hex.is_some()) {
            "XML"
        } else {
            ""
        });
        output.push_field(if pdf.is_some_and(|row| row.archivo_hex.is_some()) {
            "PDF"
        } else {
            ""
        });
        output.push_field(xml.and_then(|row| row.archivo_hex.as_deref()).unwrap_or(""));
        output.push_field(pdf.and_then(|row| row.archivo_hex.as_deref()).unwrap_or(""));
        output.push_field(legacy_origin);
        output.push_field(xml.map(|row| row.tipo.as_str()).unwrap_or(""));
        output.push_field(xml.and_then(|row| row.numero.as_deref()).unwrap_or(""));
        output.push_field(pdf.map(|row| row.tipo.as_str()).unwrap_or(""));
        output.push_field(pdf.and_then(|row| row.numero.as_deref()).unwrap_or(""));
    }
    output.push_field("partial");
    writer.write_record(&output)?;
    Ok(())
}

fn legacy_origins(journal: &Path) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let Some(origin_column) = headers.iter().position(|header| header == "legacy_corig") else {
        return Ok(BTreeMap::new());
    };
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut origins = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if journal_row_is_deleted(&record, deleted_column, row_number)? {
            continue;
        }
        let key = (
            record[subjournal_column].trim().to_owned(),
            record[voucher_column].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        let origin = match record[origin_column].trim() {
            "" => "CC",
            value => value,
        };
        if let Some(previous) = origins.get(&key) {
            if previous != origin && previous != "CC" && origin != "CC" {
                return Err(format!(
                    "voucher {}/{} has conflicting legacy_corig values",
                    key.0, key.1
                )
                .into());
            }
            if previous != "CC" {
                continue;
            }
        }
        origins.insert(key, origin.to_owned());
    }
    Ok(origins)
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

pub fn adjuntos_utfrec_extraer(
    catalog: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    utfrec::extraer(catalog, kind, subjournal, voucher, number, output, out)
}

pub fn adjuntos_utfrec_nombre_archivo(
    cartera: &Path,
    general_tables: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    utfrec::nombre_archivo(cartera, general_tables, subjournal, voucher, out)
}

pub fn adjuntos_utfrec_agregar(
    cartera: &Path,
    utfrec: &Path,
    timav: &Path,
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
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    utfrec::agregar(
        cartera,
        utfrec,
        timav,
        kind,
        subjournal,
        voucher,
        year,
        user,
        name,
        source,
        created_at,
        utfrec_output,
        timav_output,
        out,
    )
}

pub fn adjuntos_importar_archivo(
    ctccomc: &Path,
    ctcomd: &Path,
    general_tables: &Path,
    cartera: &Path,
    utfrec_catalog: &Path,
    timav: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    year: &str,
    user: &str,
    created_at: &str,
    source: &Path,
    cartera_output: &Path,
    utfrec_output: &Path,
    timav_output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(kind, "XML" | "PDF") {
        return Err("attachment type must be XML or PDF".into());
    }
    if !source.is_file() {
        return Err(format!("attachment source is not a file: {}", source.display()).into());
    }
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("attachment filename must be valid UTF-8")?;
    let (sunat_type, source_document_number) = parse_attachment_name(name, kind)?;
    if voucher_origin(ctccomc, subjournal, voucher)? == "XM" {
        return Err("XM-origin vouchers require an existing CPCARX association".into());
    }
    let current_attachments = utfrec::index(utfrec_catalog)?;
    let key = (subjournal.to_owned(), voucher.to_owned());
    if current_attachments.get(&key).is_some_and(|attachments| {
        let rows = if kind == "XML" {
            &attachments.xml
        } else {
            &attachments.pdf
        };
        rows.iter().any(|row| row.archivo_hex.is_some())
    }) {
        return Err(
            format!("voucher {subjournal}/{voucher} already has a {kind} attachment").into(),
        );
    }

    super::ctmovi09::crear_registro_cartera(
        ctccomc,
        ctcomd,
        general_tables,
        cartera,
        subjournal,
        voucher,
        sunat_type,
        source_document_number,
        user,
        created_at,
        cartera_output,
        std::io::sink(),
    )?;
    utfrec::agregar(
        cartera_output,
        utfrec_catalog,
        timav,
        kind,
        subjournal,
        voucher,
        year,
        user,
        name,
        source,
        created_at,
        utfrec_output,
        timav_output,
        std::io::sink(),
    )?;

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record([
        "status",
        "attachment_type",
        "subjournal",
        "voucher",
        "sunat_document_type",
        "source_document_number",
        "source_name",
        "cartera_output",
        "utfrec_output",
        "timav_output",
        "parity",
    ])?;
    writer.write_record([
        "staged",
        kind,
        subjournal,
        voucher,
        sunat_type,
        source_document_number,
        name,
        &cartera_output.display().to_string(),
        &utfrec_output.display().to_string(),
        &timav_output.display().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

fn parse_attachment_name<'a>(
    name: &'a str,
    kind: &str,
) -> Result<(&'a str, &'a str), Box<dyn Error>> {
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .ok_or("attachment filename must end in .XML or .PDF")?;
    if !extension.eq_ignore_ascii_case(kind) {
        return Err(format!("attachment filename extension must match {kind}").into());
    }
    let first_dash = name
        .find('-')
        .ok_or("attachment filename must include a SUNAT type")?;
    let type_start = first_dash + 1;
    let type_end = type_start + 2;
    let sunat_type = name
        .get(type_start..type_end)
        .ok_or("attachment filename must include a two-digit SUNAT type")?;
    if !sunat_type.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("attachment filename must include a two-digit SUNAT type".into());
    }
    let second_dash = name[type_end..]
        .find('-')
        .map(|offset| type_end + offset)
        .ok_or("attachment filename must include a source document number")?;
    let number_start = second_dash + 1;
    let number_end = name[number_start..]
        .find('.')
        .map(|offset| number_start + offset)
        .ok_or("attachment filename must include an extension")?;
    let source_document_number = &name[number_start..number_end];
    if source_document_number.trim().is_empty() {
        return Err("attachment filename must include a source document number".into());
    }
    Ok((sunat_type, source_document_number))
}

fn voucher_origin(
    ctccomc_path: &Path,
    subjournal: &str,
    voucher: &str,
) -> Result<String, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(ctccomc_path)?;
    let headers = reader.headers()?.clone();
    let subjournal_column = column(&headers, "CSUBDIA")?;
    let voucher_column = column(&headers, "CCOMPRO")?;
    let origin_column = column(&headers, "CORIG")?;
    let mut origin: Option<String> = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("CTCOMC row {} has the wrong number of columns", index + 2).into());
        }
        if row[subjournal_column].trim_end() != subjournal.trim_end()
            || row[voucher_column].trim_end() != voucher.trim_end()
        {
            continue;
        }
        let current = row[origin_column].trim_end().to_owned();
        if origin.as_ref().is_some_and(|previous| previous != &current) {
            return Err(
                format!("CTCOMC has conflicting CORIG values for {subjournal}/{voucher}").into(),
            );
        }
        origin = Some(current);
    }
    let origin = origin.ok_or_else(|| format!("CTCOMC has no voucher {subjournal}/{voucher}"))?;
    Ok(if origin.is_empty() {
        "CC".to_owned()
    } else {
        origin
    })
}

pub fn adjuntos_utfrec_eliminar(
    catalog: &Path,
    kind: &str,
    subjournal: &str,
    voucher: &str,
    number: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    utfrec::eliminar(catalog, kind, subjournal, voucher, number, output, out)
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
