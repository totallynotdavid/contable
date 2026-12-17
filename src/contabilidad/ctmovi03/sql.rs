use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::File,
    io::Write,
    path::Path,
};

use csv::{Reader, ReaderBuilder, StringRecord, Writer};

use crate::{
    contabilidad::{ctmovi02::utfrec, sql_compat},
    vouchers::column,
};

use super::ConsultaSql;

const OUTPUT_FIELDS: [&str; 24] = [
    "Seleccion",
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
    "CP_BXML_HEX",
    "CP_BPDF_HEX",
    "parity",
];

type VoucherKey = (String, String);

struct Ctccomc {
    headers: StringRecord,
    fields: [usize; 8],
    origin: usize,
}

impl Ctccomc {
    fn open(path: &Path) -> Result<(Reader<File>, Self), Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().from_path(path)?;
        let headers = reader.headers()?.clone();
        let fields = [
            "CSUBDIA", "CCOMPRO", "CFECCOM2", "CCODMON", "CTOTAL", "CGLOSA", "CFLAG", "CSITUA",
        ]
        .map(|name| column(&headers, name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .map_err(|_| "CTCOMC field list has an invalid length")?;
        let origin = column(&headers, "CORIG")?;
        Ok((
            reader,
            Self {
                headers,
                fields,
                origin,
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

struct Referencia {
    row: StringRecord,
    annex_type: usize,
    annex: usize,
    document_type: usize,
    document_number: usize,
}

pub(super) fn consultar(
    ctccomc_path: &Path,
    cttabl_path: &Path,
    cpcarx_path: &Path,
    utfrec_path: &Path,
    selection: ConsultaSql<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_period(selection.year, selection.month)?;
    let wanted_status = match selection.status {
        "todos" => None,
        "pendiente" => Some("P"),
        "finalizado" => Some("F"),
        _ => return Err("status selection must be todos, pendiente, or finalizado".into()),
    };
    let document_type = selection
        .document_type
        .filter(|value| !value.eq_ignore_ascii_case("XX"));
    validate_filter(document_type, "document type")?;
    let document_number_contains = selection
        .document_number_contains
        .filter(|value| !value.trim().is_empty());
    if let Some(fragment) = document_number_contains {
        // Validate SQL LIKE syntax even when CPCARX has no rows.
        sql_compat::sql_like_contains("", fragment)?;
    }

    let subjournals = load_subjournals(cttabl_path)?;
    let attachments = utfrec::index(utfrec_path)?;
    let documents = load_documents(cpcarx_path, document_type, document_number_contains)?;
    let (mut ctccomc_reader, ctccomc) = Ctccomc::open(ctccomc_path)?;
    let mut vouchers = Vec::new();

    for (index, result) in ctccomc_reader.records().enumerate() {
        let row_number = index + 2;
        let row = result?;
        validate_width(&row, ctccomc.headers.len(), "CTCOMC", row_number)?;
        let Some(key) = voucher_key(&row[ctccomc.fields[0]], &row[ctccomc.fields[1]]) else {
            continue;
        };
        if !subjournals.contains(&key.0) {
            continue;
        }
        if wanted_status.is_some_and(|status| {
            sql_compat::decode_sql_text(&row[ctccomc.fields[7]])
                .as_deref()
                .unwrap_or_default()
                .trim_end_matches(' ')
                != status
        }) {
            continue;
        }
        if let Some((year, month)) = period {
            let Some(date) = sql_compat::decode_sql_text(&row[ctccomc.fields[2]]) else {
                continue;
            };
            let (actual_year, actual_month) = sql_compat::sql_date_parts(&date)
                .map_err(|error| format!("CTCOMC row {row_number}: {error}"))?;
            if (actual_year, actual_month) != (year, month) {
                continue;
            }
        }
        vouchers.push((key, row));
    }
    vouchers.sort_by(|left, right| left.0.cmp(&right.0));

    let mut writer = Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    for (key, voucher) in vouchers {
        let Some(references) = documents.get(&key) else {
            continue;
        };
        let Some(voucher_attachments) = attachments.get(&key) else {
            continue;
        };
        let pdf_rows = if voucher_attachments.pdf.is_empty() {
            vec![None]
        } else {
            voucher_attachments.pdf.iter().map(Some).collect()
        };
        for reference in references {
            for xml in &voucher_attachments.xml {
                if !xml
                    .archivo_hex
                    .as_deref()
                    .is_some_and(|encoded| !encoded.is_empty())
                {
                    continue;
                }
                for pdf in &pdf_rows {
                    write_row(&mut writer, &voucher, &ctccomc, reference, xml, *pdf)?;
                }
            }
        }
    }
    writer.flush()?;
    Ok(())
}

fn write_row(
    writer: &mut Writer<impl Write>,
    voucher: &StringRecord,
    ctccomc: &Ctccomc,
    reference: &Referencia,
    xml: &utfrec::Adjunto,
    pdf: Option<&utfrec::Adjunto>,
) -> Result<(), Box<dyn Error>> {
    let mut row = StringRecord::new();
    row.push_field("False");
    for field in ctccomc.fields {
        row.push_field(&encode_cell(&voucher[field]));
    }
    row.push_field("XML");
    row.push_field(if pdf.is_some_and(|item| item.archivo_hex.is_some()) {
        "PDF"
    } else {
        ""
    });
    for field in [
        reference.annex_type,
        reference.annex,
        reference.document_type,
    ] {
        row.push_field(&encode_cell(&reference.row[field]));
    }
    let document_number = sql_compat::decode_sql_text(&reference.row[reference.document_number])
        .map(|value| value.trim_end_matches(' ').to_owned());
    row.push_field(&sql_compat::encode_sql_text(document_number.as_deref()));
    row.push_field(&origin(&voucher[ctccomc.origin]));
    row.push_field(&sql_compat::encode_sql_text(Some(&xml.tipo)));
    row.push_field(&sql_compat::encode_sql_text(xml.numero.as_deref()));
    row.push_field(&sql_compat::encode_sql_text(
        pdf.map(|item| item.tipo.as_str()),
    ));
    row.push_field(&sql_compat::encode_sql_text(
        pdf.and_then(|item| item.numero.as_deref()),
    ));
    let joined_key = match (
        sql_compat::decode_sql_text(&voucher[ctccomc.fields[0]]),
        sql_compat::decode_sql_text(&voucher[ctccomc.fields[1]]),
    ) {
        (Some(subjournal), Some(voucher)) => Some(format!("{subjournal}{voucher}")),
        _ => None,
    };
    row.push_field(&sql_compat::encode_sql_text(joined_key.as_deref()));
    row.push_field(&sql_compat::encode_sql_text(xml.archivo_hex.as_deref()));
    row.push_field(&sql_compat::encode_sql_text(
        pdf.and_then(|item| item.archivo_hex.as_deref()),
    ));
    row.push_field("partial");
    writer.write_record(&row)?;
    Ok(())
}

fn load_subjournals(path: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let table_code = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut subjournals = BTreeSet::new();
    for (index, result) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = result?;
        validate_width(&row, headers.len(), "CTTABL", row_number)?;
        let is_subjournal = sql_compat::decode_sql_text(&row[table_code])
            .is_some_and(|value| value.trim_end_matches(' ') == "53")
            && sql_compat::decode_sql_text(&row[key])
                .as_deref()
                .unwrap_or_default()
                .get(..3)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("SUB"));
        if !is_subjournal {
            continue;
        }
        let Some(description) = sql_compat::decode_sql_text(&row[description]) else {
            continue;
        };
        let subjournal = description.chars().take(4).collect::<String>();
        let subjournal = subjournal.trim_end_matches(' ').to_owned();
        if !subjournal.is_empty() {
            subjournals.insert(subjournal);
        }
    }
    Ok(subjournals)
}

fn load_documents(
    path: &Path,
    document_type: Option<&str>,
    document_number_contains: Option<&str>,
) -> Result<BTreeMap<VoucherKey, Vec<Referencia>>, Box<dyn Error>> {
    let (mut reader, columns) = Cpcarx::open(path)?;
    let mut documents = BTreeMap::<VoucherKey, Vec<Referencia>>::new();
    for (index, result) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = result?;
        validate_width(&row, columns.headers.len(), "CPCARX", row_number)?;
        if document_type.is_some_and(|wanted| {
            !sql_compat::decode_sql_text(&row[columns.document_type])
                .is_some_and(|value| value.trim_end_matches(' ').eq_ignore_ascii_case(wanted))
        }) {
            continue;
        }
        if let Some(fragment) = document_number_contains {
            let Some(number) = sql_compat::decode_sql_text(&row[columns.document_number]) else {
                continue;
            };
            if !sql_compat::sql_like_contains(&number, fragment)? {
                continue;
            }
        }
        let Some(key) = voucher_key(&row[columns.subjournal], &row[columns.voucher]) else {
            continue;
        };
        documents.entry(key).or_default().push(Referencia {
            row,
            annex_type: columns.annex_type,
            annex: columns.annex,
            document_type: columns.document_type,
            document_number: columns.document_number,
        });
    }
    Ok(documents)
}

fn voucher_key(subjournal: &str, voucher: &str) -> Option<VoucherKey> {
    Some((
        sql_compat::decode_sql_text(subjournal)?
            .trim_end_matches(' ')
            .to_owned(),
        sql_compat::decode_sql_text(voucher)?
            .trim_end_matches(' ')
            .to_owned(),
    ))
}

fn parse_period(year: &str, month: &str) -> Result<Option<(u16, u8)>, Box<dyn Error>> {
    if year == "0000" && month == "00" {
        return Ok(None);
    }
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must be 0000 when month is 00, or a four-digit year".into());
    }
    let year = year.parse::<u16>()?;
    if !(1900..=2070).contains(&year) {
        return Err("year must be 0000 for all years, or between 1900 and 2070".into());
    }
    if month.len() != 2 || !month.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("month must be 00 for all years, or 01 through 12".into());
    }
    let month = month.parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("month must be 00 for all years, or 01 through 12".into());
    }
    Ok(Some((year, month)))
}

fn validate_filter(filter: Option<&str>, name: &str) -> Result<(), Box<dyn Error>> {
    if filter.is_some_and(|value| value.trim().is_empty()) {
        return Err(format!("{name} filter must be nonempty or omitted").into());
    }
    Ok(())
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

fn encode_cell(value: &str) -> String {
    sql_compat::encode_sql_text(sql_compat::decode_sql_text(value).as_deref())
}

fn origin(value: &str) -> String {
    let origin = sql_compat::decode_sql_text(value).map(|value| {
        let value = value.trim_end_matches(' ');
        if value.is_empty() {
            "CC".to_owned()
        } else {
            value.to_owned()
        }
    });
    sql_compat::encode_sql_text(origin.as_deref())
}
