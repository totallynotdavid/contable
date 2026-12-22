use super::ctmovi09::{self, Row};
use crate::contabilidad::{comprobantes, tablas_generales};
use csv::{Reader, Writer};
use std::{error::Error, fs, io::Write, path::Path};

const IMPORT_FIELDS: [&str; 6] = [
    "customs_declaration",
    "liquidation_type",
    "liquidation_destination",
    "purchase_order",
    "shipment",
    "liquidation_memo",
];
const JOURNAL_FIELDS: [&str; 6] = [
    "source_import_customs_declaration",
    "source_import_liquidation_type",
    "source_import_liquidation_destination",
    "source_import_purchase_order",
    "source_import_shipment",
    "source_import_liquidation_memo",
];
const JOURNAL_DIMPORT_FIELD: &str = "legacy_dimport";

pub fn preparar_journal(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut prepared = Vec::new();
    ctmovi09::preparar_journal(path, &mut prepared)?;
    let mut reader = Reader::from_reader(prepared.as_slice());
    let mut headers = reader.headers()?.clone();
    if JOURNAL_FIELDS
        .iter()
        .chain([&JOURNAL_DIMPORT_FIELD])
        .any(|field| headers.iter().any(|header| header == *field))
    {
        return Err("journal already has CTMOVI36 source columns".into());
    }
    let original_len = headers.len();
    for field in JOURNAL_FIELDS.into_iter().chain([JOURNAL_DIMPORT_FIELD]) {
        headers.push_field(field);
    }

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(&headers)?;
    for record in reader.records() {
        let record = record?;
        if record.len() != original_len {
            return Err("journal row has a different number of columns than its header".into());
        }
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        row.resize(headers.len(), String::new());
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    import_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let header = ctmovi09::read_purchase_header(header_path)?;
    let general_tables_path = general_tables_path
        .ok_or("CTMOVI36 requires GENERAL_TABLES.csv with active Table 86 entries")?;
    let mut import = read_import(import_path)?;
    let general_tables = fs::read(general_tables_path)?;
    let table_codes = tablas_generales::load_code_catalog(&general_tables)?;
    validate_import(&mut import, &table_codes)?;
    let details = read_details(details_path)?;
    let conversion = comprobantes::conversion::seleccionar(
        &header["conversion_type"],
        &header["rate_date"],
        &header["rate_selection"],
        &header["custom_rate"],
        rates_path,
    )?;
    let conversion_rate = conversion
        .as_ref()
        .map(|kind| comprobantes::conversion::resolved_rate_units(&header["date"], kind))
        .transpose()?;
    let mut generated = Vec::new();
    ctmovi09::generar_desde_datos(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header.clone(),
        details,
        "ctmovi36",
        Some(general_tables_path),
        general_settings_path,
        conversion_rate,
        &mut generated,
    )?;
    generated = write_with_import_source_fields(&generated, &import)?;
    if let Some(conversion) = conversion {
        generated = comprobantes::conversion::convertir_journal_bytes(&generated, conversion)?;
    }
    out.write_all(&generated)?;
    Ok(())
}

fn read_import(path: &Path) -> Result<Row, Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(IMPORT_FIELDS) {
        return Err(format!("import record columns must be {}", IMPORT_FIELDS.join(",")).into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("import record must contain exactly one row".into());
    }
    let row = &rows[0];
    if row.len() != headers.len() {
        return Err("import record row has a different number of columns than its header".into());
    }
    Ok(headers
        .iter()
        .zip(row.iter())
        .map(|(field, value)| (field.to_owned(), value.trim().to_owned()))
        .collect())
}

fn validate_import(
    import: &mut Row,
    table_codes: &tablas_generales::CodeCatalog,
) -> Result<(), Box<dyn Error>> {
    for field in ["liquidation_type", "purchase_order", "shipment"] {
        if import[field].is_empty() {
            return Err(format!("import record requires {field}").into());
        }
    }
    let liquidation_type = &import["liquidation_type"];
    let destination = table_codes
        .description("86", liquidation_type)
        .ok_or_else(|| format!("Table 86 has no liquidation type {liquidation_type}"))?;
    let destination = destination.trim();
    if destination.is_empty() {
        return Err(format!(
            "Table 86 liquidation type {liquidation_type} has no destination description"
        )
        .into());
    }
    if !import["liquidation_destination"].is_empty()
        && import["liquidation_destination"] != *destination
    {
        return Err(format!(
            "liquidation_destination must match the Table 86 description for type {liquidation_type}"
        )
        .into());
    }
    import.insert("liquidation_destination".to_owned(), destination.to_owned());
    Ok(())
}

fn read_details(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(ctmovi09::DETAIL_HEADERS.iter().copied());
    let extended = headers.iter().eq(ctmovi09::DETAIL_HEADERS
        .iter()
        .chain(ctmovi09::DETAIL_TAX_FIELDS.iter())
        .copied());
    if !legacy && !extended {
        let mut extended_headers = ctmovi09::DETAIL_HEADERS.to_vec();
        extended_headers.extend(ctmovi09::DETAIL_TAX_FIELDS);
        return Err(format!(
            "purchase detail columns must be {} or {}",
            ctmovi09::DETAIL_HEADERS.join(","),
            extended_headers.join(",")
        )
        .into());
    }
    reader
        .records()
        .enumerate()
        .map(|(index, result)| {
            let row = result?;
            if row.len() != headers.len() {
                return Err(format!(
                    "purchase detail row {} has a different number of columns than its header",
                    index + 2
                )
                .into());
            }
            Ok(headers
                .iter()
                .zip(row.iter())
                .map(|(field, value)| {
                    (
                        field.to_owned(),
                        if value == "-" {
                            String::new()
                        } else {
                            value.trim().to_owned()
                        },
                    )
                })
                .collect())
        })
        .collect()
}

fn write_with_import_source_fields(
    generated: &[u8],
    import: &Row,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = Reader::from_reader(generated);
    let headers = reader.headers()?.clone();
    let positions: Vec<_> = JOURNAL_FIELDS
        .iter()
        .map(|field| {
            headers
                .iter()
                .position(|header| header == *field)
                .ok_or_else(|| format!("journal must be prepared with CTMOVI36 column {field}"))
        })
        .collect::<Result<_, _>>()?;
    let dimport_position = headers
        .iter()
        .position(|header| header == JOURNAL_DIMPORT_FIELD)
        .ok_or_else(|| {
            format!("journal must be prepared with CTMOVI36 column {JOURNAL_DIMPORT_FIELD}")
        })?;
    let amount_position = headers
        .iter()
        .position(|header| header == "amount")
        .ok_or("generated journal must contain source amount before conversion")?;
    let mut output = Vec::new();
    let mut writer = Writer::from_writer(&mut output);
    writer.write_record(&headers)?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "generated journal row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        row[dimport_position] = row[amount_position].clone();
        for (field, position) in IMPORT_FIELDS.iter().zip(&positions) {
            row[*position] = import[*field].clone();
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    drop(writer);
    Ok(output)
}
