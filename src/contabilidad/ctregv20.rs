use crate::contabilidad::ctregv13;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 17] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "order",
    "total_by_date",
    "company",
    "summary_label",
    "document_date",
    "voucher_date",
    "subjournal",
    "document_type",
    "series",
    "document_number",
    "customer_name",
    "exports",
    "total",
];

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub order: &'a str,
    pub total_by_date: &'a str,
    pub company: &'a str,
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut source = Vec::new();
    ctregv13::emitir(
        register_path,
        ctregv13::Selection {
            month: selection.month,
            currency: selection.currency,
            order: selection.order,
            total_by_date: selection.total_by_date,
            subjournal_summary: "N",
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
    for record in reader.records() {
        let record = record?;
        let record_type = &record[columns.record_type];
        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = record_type.to_owned();
        row[1] = "partial".to_owned();
        row[2] = selection.month.to_owned();
        row[3] = selection.currency.to_owned();
        row[4] = selection.order.to_owned();
        row[5] = selection.total_by_date.to_owned();
        row[6] = selection.company.to_owned();

        match record_type {
            "criteria" => {}
            "detail" => {
                row[8] = record[columns.document_date].to_owned();
                row[9] = record[columns.voucher_date].to_owned();
                row[10] = record[columns.subjournal].to_owned();
                row[11] = record[columns.document_type].to_owned();
                row[12] = record[columns.series].to_owned();
                row[13] = record[columns.document_number].to_owned();
                row[14] = record[columns.customer_name].to_owned();
                row[15] = record[columns.exports].to_owned();
                row[16] = record[columns.total].to_owned();
            }
            "date_total" | "grand_total" => {
                row[7] = record[columns.summary_label].to_owned();
                row[8] = record[columns.document_date].to_owned();
                row[15] = record[columns.exports].to_owned();
                row[16] = record[columns.total].to_owned();
            }
            other => return Err(format!("unexpected CTREGV13 row type {other}").into()),
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

struct InputColumns {
    record_type: usize,
    summary_label: usize,
    document_date: usize,
    voucher_date: usize,
    subjournal: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    customer_name: usize,
    exports: usize,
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
            document_type: index(headers, "document_type")?,
            series: index(headers, "series")?,
            document_number: index(headers, "document_number")?,
            customer_name: index(headers, "customer_name")?,
            exports: index(headers, "exports")?,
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
