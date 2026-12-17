use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::File,
    io::Write,
    path::Path,
};

use csv::{Reader, ReaderBuilder, StringRecord, Writer};

use crate::{contabilidad::sql_compat, vouchers::column};

use super::utfrec::{self, Adjunto};

const OUTPUT_FIELDS: [&str; 22] = [
    "CSUBDIA",
    "CCOMPRO",
    "CFECCOM2",
    "CCODMON",
    "CTOTAL",
    "CGLOSA",
    "CFLAG",
    "CSITUA",
    "CP_FLGXML",
    "CP_FLGPDF",
    "CP_BXML",
    "CP_BPDF",
    "CP_CVANEXO",
    "CP_CCODIGO",
    "CP_CTIPDOC",
    "CP_CNUMDOC",
    "CORIG",
    "CIMATDOXML",
    "CIMANDOXML",
    "CIMATDOPDF",
    "CIMANDOPDF",
    "CLAVE",
];

struct Ctccomc {
    headers: StringRecord,
    subjournal: usize,
    voucher: usize,
    date: usize,
    status: usize,
    origin: usize,
    fields: [usize; 8],
}

impl Ctccomc {
    fn open(path: &Path) -> Result<(Reader<File>, Self), Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().from_path(path)?;
        let headers = reader.headers()?.clone();
        let fields: [usize; 8] = [
            "CSUBDIA", "CCOMPRO", "CFECCOM2", "CCODMON", "CTOTAL", "CGLOSA", "CFLAG", "CSITUA",
        ]
        .map(|name| column(&headers, name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| "CTCOMC field list has an invalid length")?;
        let subjournal = fields[0];
        let voucher = fields[1];
        let date = fields[2];
        let status = fields[7];
        let origin = column(&headers, "CORIG")?;
        Ok((
            reader,
            Self {
                headers,
                subjournal,
                voucher,
                date,
                status,
                origin,
                fields,
            },
        ))
    }
}

struct Cpcarx {
    headers: StringRecord,
    subjournal: usize,
    voucher: usize,
    annex_type: usize,
    annex: usize,
    document_type: usize,
    document_number: usize,
}

impl Cpcarx {
    fn open(path: &Path) -> Result<(Reader<File>, Self), Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().from_path(path)?;
        let headers = reader.headers()?.clone();
        Ok((
            reader,
            Self {
                subjournal: column(&headers, "CP_CSUBDIA")?,
                voucher: column(&headers, "CP_CCOMPRO")?,
                annex_type: column(&headers, "CP_CVANEXO")?,
                annex: column(&headers, "CP_CCODIGO")?,
                document_type: column(&headers, "CP_CTIPDOC")?,
                document_number: column(&headers, "CP_CNUMDOC")?,
                headers,
            },
        ))
    }
}

pub(super) fn consultar(
    ctccomc_path: &Path,
    cttabl_path: &Path,
    cpcarx_path: &Path,
    utfrec_path: &Path,
    year: &str,
    month: &str,
    selection: &str,
    document_type_filter: Option<&str>,
    document_number_contains: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (wanted_year, wanted_month) = parse_period(year, month)?;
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
    let document_number_pattern = document_number_contains
        .map(sql_compat::parse_contains_pattern)
        .transpose()?;

    let subjournals = load_subjournals(cttabl_path)?;
    let attachments = utfrec::index(utfrec_path)?;
    let (mut cpcarx_reader, cpcarx) = Cpcarx::open(cpcarx_path)?;
    let mut documents = BTreeMap::<(String, String), Vec<StringRecord>>::new();
    for (index, record) in cpcarx_reader.records().enumerate() {
        let row = record?;
        validate_width(&row, cpcarx.headers.len(), "CPCARX", index + 2)?;
        let Some(key) = sql_join_key(&row[cpcarx.subjournal], &row[cpcarx.voucher]) else {
            continue;
        };
        documents.entry(key).or_default().push(row);
    }

    let (mut ctccomc_reader, ctccomc) = Ctccomc::open(ctccomc_path)?;
    let mut vouchers = Vec::new();
    for (index, record) in ctccomc_reader.records().enumerate() {
        let row = record?;
        validate_width(&row, ctccomc.headers.len(), "CTCOMC", index + 2)?;
        let Some(subjournal) = sql_compat::decode_sql_text(&row[ctccomc.subjournal]) else {
            continue;
        };
        let subjournal = subjournal.trim_end();
        if !subjournals.contains(subjournal) {
            continue;
        }
        if wanted_status.is_some_and(|status| row[ctccomc.status].trim() != status) {
            continue;
        }
        if let Some(year) = wanted_year {
            // SQL Server raises a conversion error for invalid CFECCOM2 values
            // when a date range is active.
            let Some(date) = sql_compat::decode_sql_text(&row[ctccomc.date]) else {
                continue;
            };
            let (actual_year, actual_month) = sql_compat::sql_date_parts(&date)
                .map_err(|error| format!("CTCOMC row {}: {error}", index + 2))?;
            if actual_year != year || wanted_month.is_some_and(|month| actual_month != month) {
                continue;
            }
        }
        vouchers.push(row);
    }
    vouchers.sort_by(|left, right| {
        left[ctccomc.subjournal]
            .cmp(&right[ctccomc.subjournal])
            .then_with(|| left[ctccomc.voucher].cmp(&right[ctccomc.voucher]))
    });

    let mut writer = Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS.into_iter().chain(["parity"]))?;
    for voucher in vouchers {
        let key = sql_join_key(&voucher[ctccomc.subjournal], &voucher[ctccomc.voucher]);
        let no_document_filters =
            document_type_filter.is_none() && document_number_contains.is_none();
        let empty = Vec::new();
        let references = key
            .as_ref()
            .and_then(|key| documents.get(key))
            .unwrap_or(&empty);
        let matching_references = references
            .iter()
            .filter(|row| {
                let matches_type = document_type_filter.map_or(true, |wanted| {
                    sql_compat::decode_sql_text(&row[cpcarx.document_type])
                        .is_some_and(|value| value.trim().eq_ignore_ascii_case(wanted))
                });
                let matches_number = document_number_pattern.as_ref().map_or(true, |pattern| {
                    sql_compat::decode_sql_text(&row[cpcarx.document_number])
                        .is_some_and(|value| pattern.matches(&value))
                });
                matches_type && matches_number
            })
            .collect::<Vec<_>>();
        let include_blank_reference = references.is_empty() && no_document_filters;
        if matching_references.is_empty() && !include_blank_reference {
            continue;
        }
        let selected_references = if include_blank_reference {
            vec![None]
        } else {
            matching_references.into_iter().map(Some).collect()
        };
        for reference in selected_references {
            let xml_rows = reference
                .and_then(|_| key.as_ref().and_then(|key| attachments.get(key)))
                .map(|rows| rows.xml.iter().map(Some).collect::<Vec<_>>())
                .filter(|rows| !rows.is_empty())
                .unwrap_or_else(|| vec![None]);
            let pdf_rows = reference
                .and_then(|_| key.as_ref().and_then(|key| attachments.get(key)))
                .map(|rows| rows.pdf.iter().map(Some).collect::<Vec<_>>())
                .filter(|rows| !rows.is_empty())
                .unwrap_or_else(|| vec![None]);
            for xml in &xml_rows {
                for pdf in &pdf_rows {
                    write_row(
                        &mut writer,
                        &voucher,
                        &ctccomc,
                        reference,
                        &cpcarx,
                        *xml,
                        *pdf,
                    )?;
                }
            }
        }
    }
    writer.flush()?;
    Ok(())
}

fn load_subjournals(path: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let table_code = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut subjournals = BTreeSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        validate_width(&row, headers.len(), "CTTABL", index + 2)?;
        if !sql_compat::decode_sql_text(&row[table_code]).is_some_and(|value| value.trim() == "53")
            || !sql_compat::decode_sql_text(&row[key])
                .as_deref()
                .unwrap_or_default()
                .trim_end()
                .get(..3)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("SUB"))
        {
            continue;
        }
        let Some(description) = sql_compat::decode_sql_text(&row[description]) else {
            continue;
        };
        let code = description
            .chars()
            .take(4)
            .collect::<String>()
            .trim_end()
            .to_owned();
        if !code.is_empty() {
            subjournals.insert(code);
        }
    }
    Ok(subjournals)
}

fn sql_join_key(subjournal: &str, voucher: &str) -> Option<(String, String)> {
    Some((
        sql_compat::decode_sql_text(subjournal)?
            .trim_end()
            .to_owned(),
        sql_compat::decode_sql_text(voucher)?.trim_end().to_owned(),
    ))
}

fn write_row(
    writer: &mut Writer<impl Write>,
    voucher: &StringRecord,
    ctccomc: &Ctccomc,
    reference: Option<&StringRecord>,
    cpcarx: &Cpcarx,
    xml: Option<&Adjunto>,
    pdf: Option<&Adjunto>,
) -> Result<(), Box<dyn Error>> {
    let mut row = StringRecord::new();
    for index in ctccomc.fields {
        let value = sql_compat::decode_sql_text(&voucher[index]);
        let value = sql_compat::encode_sql_text(value.as_deref());
        row.push_field(&value);
    }
    row.push_field(
        if xml.is_some_and(|attachment| attachment.archivo_hex.is_some()) {
            "XML"
        } else {
            ""
        },
    );
    row.push_field(
        if pdf.is_some_and(|attachment| attachment.archivo_hex.is_some()) {
            "PDF"
        } else {
            ""
        },
    );
    let xml_blob =
        sql_compat::encode_sql_text(xml.and_then(|attachment| attachment.archivo_hex.as_deref()));
    let pdf_blob =
        sql_compat::encode_sql_text(pdf.and_then(|attachment| attachment.archivo_hex.as_deref()));
    row.push_field(&xml_blob);
    row.push_field(&pdf_blob);
    for (column, trim_end) in [
        (cpcarx.annex_type, false),
        (cpcarx.annex, false),
        (cpcarx.document_type, false),
        (cpcarx.document_number, true),
    ] {
        let value = reference.and_then(|reference| sql_compat::decode_sql_text(&reference[column]));
        let value = value.map(|value| {
            if trim_end {
                value.trim_end().to_owned()
            } else {
                value
            }
        });
        let value = sql_compat::encode_sql_text(value.as_deref());
        row.push_field(&value);
    }
    let origin = sql_compat::decode_sql_text(&voucher[ctccomc.origin]).map(|origin| {
        let origin = origin.trim_end();
        if origin.is_empty() {
            "CC".to_owned()
        } else {
            origin.to_owned()
        }
    });
    let origin = sql_compat::encode_sql_text(origin.as_deref());
    row.push_field(&origin);
    let xml_type = sql_compat::encode_sql_text(xml.map(|attachment| attachment.tipo.as_str()));
    let xml_number =
        sql_compat::encode_sql_text(xml.and_then(|attachment| attachment.numero.as_deref()));
    let pdf_type = sql_compat::encode_sql_text(pdf.map(|attachment| attachment.tipo.as_str()));
    let pdf_number =
        sql_compat::encode_sql_text(pdf.and_then(|attachment| attachment.numero.as_deref()));
    row.push_field(&xml_type);
    row.push_field(&xml_number);
    row.push_field(&pdf_type);
    row.push_field(&pdf_number);
    let key = match (
        sql_compat::decode_sql_text(&voucher[ctccomc.subjournal]),
        sql_compat::decode_sql_text(&voucher[ctccomc.voucher]),
    ) {
        (Some(subjournal), Some(voucher)) => Some(format!("{subjournal}{voucher}")),
        _ => None,
    };
    let key = sql_compat::encode_sql_text(key.as_deref());
    row.push_field(&key);
    row.push_field("partial");
    writer.write_record(&row)?;
    Ok(())
}

fn parse_period(year: &str, month: &str) -> Result<(Option<u16>, Option<u8>), Box<dyn Error>> {
    if month.len() != 2 || !month.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("month must be 00 or 01 through 12".into());
    }
    let month = month.parse::<u8>()?;
    if month > 12 {
        return Err("month must be 00 or 01 through 12".into());
    }
    if year == "0000" && month == 0 {
        return Ok((None, None));
    }
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be YYYY or 0000 when month is 00".into());
    }
    let year = year.parse::<u16>()?;
    if year == 0 || (month == 0 && year < 1) {
        return Err("year must be between 0001 and 9999".into());
    }
    Ok((Some(year), (month != 0).then_some(month)))
}

fn validate_width(
    row: &StringRecord,
    expected: usize,
    table: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if row.len() != expected {
        return Err(format!("{table} row {row_number} has the wrong number of columns").into());
    }
    Ok(())
}
