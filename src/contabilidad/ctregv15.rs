use crate::contabilidad::ctregv13;
use std::{error::Error, io::Write, path::Path};
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 23] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "order",
    "print_voucher_number",
    "print_datetime",
    "subjournal_summary",
    "company",
    "summary_label",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "document_type",
    "series",
    "document_number",
    "customer_ruc",
    "customer_name",
    "transaction_currency",
    "taxable_base",
    "igv",
    "total",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub order: &'a str,
    pub print_voucher_number: &'a str,
    pub print_datetime: &'a str,
    pub subjournal_summary: &'a str,
    pub company: &'a str,
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let printed_at = if selection.print_datetime == "S" {
        let format = format_description::parse_borrowed::<3>(
            "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
        )?;
        OffsetDateTime::now_utc().format(&format)?
    } else {
        String::new()
    };

    let mut source = Vec::new();
    ctregv13::emitir(
        register_path,
        ctregv13::Selection {
            month: selection.month,
            currency: selection.currency,
            order: selection.order,
            total_by_date: "N",
            subjournal_summary: selection.subjournal_summary,
            company: selection.company,
            company_extended: "",
            use_extended_company: "N",
        },
        &mut source,
    )?;

    let mut reader = csv::Reader::from_reader(source.as_slice());
    let input_headers = reader.headers()?.clone();
    let columns = InputColumns::from_headers(&input_headers)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for row in reader.records() {
        let row = row?;
        let record_type = &row[columns.record_type];
        let mut output = vec![String::new(); HEADERS.len()];
        output[0] = record_type.to_owned();
        output[1] = "partial".to_owned();
        output[2] = selection.month.to_owned();
        output[3] = selection.currency.to_owned();
        output[4] = selection.order.to_owned();
        output[5] = selection.print_voucher_number.to_owned();
        output[6] = printed_at.clone();
        output[7] = selection.subjournal_summary.to_owned();
        output[8] = selection.company.to_owned();

        match record_type {
            "criteria" => {}
            "detail" => {
                output[10] = row[columns.document_date].to_owned();
                output[11] = row[columns.voucher_date].to_owned();
                output[12] = row[columns.subjournal].to_owned();
                if selection.print_voucher_number == "S" {
                    output[13] = row[columns.voucher].to_owned();
                }
                output[14] = row[columns.document_type].to_owned();
                output[15] = row[columns.series].to_owned();
                output[16] = row[columns.document_number].to_owned();
                output[17] = row[columns.customer_ruc].to_owned();
                output[18] = row[columns.customer_name].to_owned();
                output[19] = row[columns.transaction_currency].to_owned();
                output[20] = row[columns.taxable_base].to_owned();
                output[21] = row[columns.igv].to_owned();
                output[22] = row[columns.total].to_owned();
            }
            "subjournal_total" | "grand_total" => {
                output[9] = row[columns.summary_label].to_owned();
                output[12] = row[columns.subjournal].to_owned();
                output[20] = row[columns.taxable_base].to_owned();
                output[21] = row[columns.igv].to_owned();
                output[22] = row[columns.total].to_owned();
            }
            other => return Err(format!("unexpected CTREGV13 row type {other}").into()),
        }
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    for (label, value) in [
        ("print-voucher-number", selection.print_voucher_number),
        ("print-datetime", selection.print_datetime),
        ("subjournal-summary", selection.subjournal_summary),
    ] {
        if !matches!(value, "S" | "N") {
            return Err(format!("{label} must be S or N").into());
        }
    }
    if selection.company.trim().is_empty() {
        return Err("company name must not be empty".into());
    }
    Ok(())
}

struct InputColumns {
    record_type: usize,
    summary_label: usize,
    document_date: usize,
    voucher_date: usize,
    subjournal: usize,
    voucher: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    customer_ruc: usize,
    customer_name: usize,
    transaction_currency: usize,
    taxable_base: usize,
    igv: usize,
    total: usize,
}

impl InputColumns {
    fn from_headers(headers: &csv::StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            record_type: index(headers, "record_type")?,
            summary_label: index(headers, "summary_label")?,
            document_date: index(headers, "document_date")?,
            voucher_date: index(headers, "voucher_date")?,
            subjournal: index(headers, "subjournal")?,
            voucher: index(headers, "voucher")?,
            document_type: index(headers, "document_type")?,
            series: index(headers, "series")?,
            document_number: index(headers, "document_number")?,
            customer_ruc: index(headers, "customer_ruc")?,
            customer_name: index(headers, "customer_name")?,
            transaction_currency: index(headers, "transaction_currency")?,
            taxable_base: index(headers, "taxable_base")?,
            igv: index(headers, "igv")?,
            total: index(headers, "total")?,
        })
    }
}

fn index(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("CTREGV13 output is missing {name}").into())
}
