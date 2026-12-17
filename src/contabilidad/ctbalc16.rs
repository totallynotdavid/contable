use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctmovi02::utfrec, sql_compat},
    vouchers::{column, deleted},
};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 32] = [
    "record_type",
    "parity",
    "subjournal",
    "voucher",
    "voucher_date",
    "status",
    "currency",
    "conversion_flag",
    "description",
    "origin",
    "user",
    "conversion_type",
    "exchange_rate",
    "rate_selection",
    "changed_time",
    "changed_date",
    "sequence",
    "account",
    "annex",
    "cost_center",
    "side",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "document_type",
    "document_number",
    "document_date",
    "line_description",
    "attachment_controls",
    "xml_attachments",
    "pdf_attachments",
];

struct Header {
    date: String,
    currency: String,
    conversion_flag: String,
    description: String,
    origin: String,
    user: String,
    status: String,
    conversion_type: String,
    exchange_rate: String,
    rate_selection: String,
    changed_time: String,
    changed_date: String,
}

struct Detail {
    sequence: String,
    account: String,
    annex: String,
    cost_center: String,
    side: String,
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
    document_type: String,
    document_number: String,
    document_date: String,
    description: String,
    source_order: usize,
}

pub fn emitir_detalle(
    ctccomc: &Path,
    ctcomd: &Path,
    utfrec_catalog: Option<&Path>,
    subjournal: &str,
    voucher: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let subjournal = subjournal.trim();
    let voucher = voucher.trim();
    if subjournal.is_empty() || voucher.is_empty() {
        return Err("subjournal and voucher must be nonempty".into());
    }

    let header = load_header(ctccomc, subjournal, voucher)?;
    let (details, totals) = load_details(ctcomd, subjournal, voucher)?;
    let attachments_index = utfrec_catalog.map(utfrec::index).transpose()?;
    let attachments = attachments_index
        .as_ref()
        .and_then(|index| index.get(&(subjournal.to_owned(), voucher.to_owned())));
    write_workpaper(
        &mut out,
        subjournal,
        voucher,
        &header,
        &details,
        totals,
        utfrec_catalog.is_some(),
        attachments,
    )
}

fn load_header(
    path: &Path,
    selected_subjournal: &str,
    selected_voucher: &str,
) -> Result<Header, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = [
        "CSUBDIA", "CCOMPRO", "CFECCOM2", "CFLAG", "CGLOSA", "CORIG", "CUSER", "CSITUA", "CCODMON",
        "CTIPO", "CTIPCAM", "CTIPCOM", "CHORA", "CDATE",
    ]
    .map(|name| column(&headers, name))
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let [
        subjournal,
        voucher,
        date,
        conversion_flag,
        description,
        origin,
        user,
        status,
        currency,
        conversion_type,
        exchange_rate,
        rate_selection,
        changed_time,
        changed_date,
    ]: [usize; 14] = fields
        .try_into()
        .map_err(|_| "CTCOMC field list has an invalid length")?;

    let deleted_column = optional_deleted_column(&headers);
    let mut selected = None;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, headers.len(), "CTCOMC", row_number)?;
        if source_row_is_deleted(&row, deleted_column, "CTCOMC", row_number)? {
            continue;
        }
        if sql_text(&row, subjournal) != selected_subjournal
            || sql_text(&row, voucher) != selected_voucher
        {
            continue;
        }
        if selected.is_some() {
            return Err(
                format!("CTCOMC repeats voucher {selected_subjournal}/{selected_voucher}").into(),
            );
        }
        let raw_status = sql_text(&row, status);
        selected = Some(Header {
            date: sql_text(&row, date),
            currency: sql_text(&row, currency),
            conversion_flag: sql_text(&row, conversion_flag),
            description: sql_text(&row, description),
            origin: sql_text(&row, origin),
            user: sql_text(&row, user),
            status: if raw_status == "F" {
                "Finalizado".to_owned()
            } else {
                "Pendiente".to_owned()
            },
            conversion_type: sql_text(&row, conversion_type),
            exchange_rate: sql_text(&row, exchange_rate),
            rate_selection: sql_text(&row, rate_selection),
            changed_time: sql_text(&row, changed_time),
            changed_date: sql_text(&row, changed_date),
        });
    }
    selected.ok_or_else(|| {
        format!("CTCOMC has no voucher {selected_subjournal}/{selected_voucher}").into()
    })
}

fn load_details(
    path: &Path,
    selected_subjournal: &str,
    selected_voucher: &str,
) -> Result<(Vec<Detail>, [i128; 4]), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = [
        "DSUBDIA", "DCOMPRO", "DSECUE", "DCUENTA", "DCODANE", "DCENCOS", "DDH", "DUSIMPOR",
        "DMNIMPOR", "DTIPDOC", "DNUMDOC", "DFECDOC2", "DXGLOSA",
    ]
    .map(|name| column(&headers, name))
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let [
        subjournal,
        voucher,
        sequence,
        account,
        annex,
        cost_center,
        side,
        us_amount,
        mn_amount,
        document_type,
        document_number,
        document_date,
        description,
    ]: [usize; 13] = fields
        .try_into()
        .map_err(|_| "CTCOMD field list has an invalid length")?;

    let deleted_column = optional_deleted_column(&headers);
    let mut details = Vec::new();
    let mut totals = [0_i128; 4];
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, headers.len(), "CTCOMD", row_number)?;
        if source_row_is_deleted(&row, deleted_column, "CTCOMD", row_number)? {
            continue;
        }
        if sql_text(&row, subjournal) != selected_subjournal
            || sql_text(&row, voucher) != selected_voucher
        {
            continue;
        }
        let side_value = sql_text(&row, side);
        let mn = sql_amount(&row, mn_amount)?;
        let us = sql_amount(&row, us_amount)?;
        let (mn_debit, mn_credit, us_debit, us_credit) = if side_value == "D" {
            totals[0] = totals[0]
                .checked_add(mn)
                .ok_or("CTBALC16 MN debit overflow")?;
            totals[2] = totals[2]
                .checked_add(us)
                .ok_or("CTBALC16 US debit overflow")?;
            (mn, 0, us, 0)
        } else {
            totals[1] = totals[1]
                .checked_add(mn)
                .ok_or("CTBALC16 MN credit overflow")?;
            totals[3] = totals[3]
                .checked_add(us)
                .ok_or("CTBALC16 US credit overflow")?;
            (0, mn, 0, us)
        };
        details.push(Detail {
            sequence: sql_text(&row, sequence),
            account: sql_text(&row, account),
            annex: sql_text(&row, annex),
            cost_center: sql_text(&row, cost_center),
            side: side_value,
            mn_debit,
            mn_credit,
            us_debit,
            us_credit,
            document_type: sql_text(&row, document_type),
            document_number: sql_text(&row, document_number),
            document_date: sql_text(&row, document_date),
            description: sql_text(&row, description),
            source_order: index,
        });
    }
    details.sort_by(|left, right| {
        left.sequence
            .cmp(&right.sequence)
            .then(left.source_order.cmp(&right.source_order))
    });
    Ok((details, totals))
}

fn write_workpaper(
    out: &mut impl Write,
    subjournal: &str,
    voucher: &str,
    header: &Header,
    details: &[Detail],
    totals: [i128; 4],
    attachments_checked: bool,
    attachments: Option<&utfrec::PorComprobante>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(HEADERS)?;

    let (attachment_controls, xml_attachments, pdf_attachments) =
        attachment_summary(header, attachments_checked, attachments);
    let mut row = blank_row();
    row[0] = "header".to_owned();
    row[1] = "partial".to_owned();
    row[2] = subjournal.to_owned();
    row[3] = voucher.to_owned();
    row[4] = header.date.clone();
    row[5] = header.status.clone();
    row[6] = header.currency.clone();
    row[7] = header.conversion_flag.clone();
    row[8] = header.description.clone();
    row[9] = header.origin.clone();
    row[10] = header.user.clone();
    row[11] = header.conversion_type.clone();
    row[12] = header.exchange_rate.clone();
    row[13] = header.rate_selection.clone();
    row[14] = header.changed_time.clone();
    row[15] = header.changed_date.clone();
    row[29] = attachment_controls;
    row[30] = xml_attachments;
    row[31] = pdf_attachments;
    writer.write_record(row)?;

    for detail in details {
        let mut row = blank_row();
        row[0] = "detail".to_owned();
        row[1] = "partial".to_owned();
        row[2] = subjournal.to_owned();
        row[3] = voucher.to_owned();
        row[16] = detail.sequence.clone();
        row[17] = detail.account.clone();
        row[18] = detail.annex.clone();
        row[19] = detail.cost_center.clone();
        row[20] = detail.side.clone();
        row[21] = money(detail.mn_debit);
        row[22] = money(detail.mn_credit);
        row[23] = money(detail.us_debit);
        row[24] = money(detail.us_credit);
        row[25] = detail.document_type.clone();
        row[26] = detail.document_number.clone();
        row[27] = detail.document_date.clone();
        row[28] = detail.description.clone();
        writer.write_record(row)?;
    }

    let mut row = blank_row();
    row[0] = "total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = subjournal.to_owned();
    row[3] = voucher.to_owned();
    row[16] = "TOTAL".to_owned();
    row[21] = money(totals[0]);
    row[22] = money(totals[1]);
    row[23] = money(totals[2]);
    row[24] = money(totals[3]);
    writer.write_record(row)?;
    writer.flush()?;
    Ok(())
}

fn attachment_summary(
    header: &Header,
    checked: bool,
    attachments: Option<&utfrec::PorComprobante>,
) -> (String, String, String) {
    if !checked {
        return ("not-inspected".to_owned(), String::new(), String::new());
    }
    let empty = utfrec::PorComprobante::default();
    let attachments = attachments.unwrap_or(&empty);
    let controls = if header.origin != "XM" {
        "hidden-by-origin"
    } else if attachments.xml.is_empty() && attachments.pdf.is_empty() {
        "disabled"
    } else {
        "enabled"
    };
    (
        controls.to_owned(),
        format_attachments(&attachments.xml),
        format_attachments(&attachments.pdf),
    )
}

fn format_attachments(attachments: &[utfrec::Adjunto]) -> String {
    attachments
        .iter()
        .map(|attachment| {
            let number = attachment.numero.as_deref().unwrap_or("(sin número)");
            let blob = if attachment.archivo_hex.is_some() {
                "BLOB"
            } else {
                "NULL"
            };
            format!("{number} ({blob})")
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn sql_text(row: &StringRecord, index: usize) -> String {
    sql_compat::decode_sql_text(&row[index])
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn sql_amount(row: &StringRecord, index: usize) -> Result<i128, Box<dyn Error>> {
    let value = sql_text(row, index);
    if value.is_empty() {
        return Ok(0);
    }
    cents(&value).map_err(|error| error.into())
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

fn optional_deleted_column(headers: &StringRecord) -> Option<usize> {
    headers
        .iter()
        .position(|header| header.trim() == "_deleted")
}

fn source_row_is_deleted(
    row: &StringRecord,
    deleted_column: Option<usize>,
    table: &str,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(index) = deleted_column else {
        return Ok(false);
    };
    deleted(&row[index]).map_err(|error| format!("{table} row {row_number}: {error}").into())
}

fn blank_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}
