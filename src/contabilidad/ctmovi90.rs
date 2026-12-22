use crate::{contabilidad::comprobantes, vouchers};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const TAX_FIELDS: [&str; 10] = [
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "igv_rate_code",
    "igv_rate",
    "igv_amount",
    "igv_without_credit",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_igv_amount",
];

const OUTPUT_FIELDS: [&str; 28] = [
    "record_type",
    "parity",
    "month",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "currency",
    "side",
    "amount",
    "annex",
    "cost_center",
    "document_type",
    "document_number",
    "document_date",
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "igv_rate_code",
    "igv_rate",
    "igv_amount",
    "igv_without_credit",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_igv_amount",
    "memo",
    "source_row",
];

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    month: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    let data = fs::read(journal_path)?;
    let accounts = fs::read(accounts_path)?;
    comprobantes::validate_account_types_with_cost_centers(&accounts, &data, None)?;
    let details = comprobantes::translate_journal(&data)?;
    let chart = comprobantes::translate_accounts(&accounts)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    for header in &headers {
        if !seen.insert(header) {
            return Err(format!("journal has duplicate column {header}").into());
        }
    }
    let required = [
        "date",
        "subjournal",
        "voucher",
        "account",
        "currency",
        "side",
        "amount",
    ];
    let columns = required
        .into_iter()
        .map(|name| Ok((name, vouchers::column(&headers, name)?)))
        .collect::<Result<std::collections::HashMap<_, _>, Box<dyn Error>>>()?;
    let optional = |name: &str| headers.iter().position(|header| header == name);
    let tax_columns: Vec<_> = TAX_FIELDS
        .iter()
        .filter_map(|name| optional(name).map(|index| (*name, index)))
        .collect();
    if tax_columns.is_empty() {
        return Err("journal has no tax-rate or IGV fields".into());
    }
    let deleted_column = optional("_deleted");
    let month_prefix = format!("{month}-");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(OUTPUT_FIELDS)?;
    let mut criteria = blank_row();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    writer.write_record(criteria)?;

    for (index, result) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let date = &row[columns["date"]];
        if !comprobantes::valid_date(date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if !date.starts_with(&month_prefix) {
            continue;
        }
        if !tax_columns
            .iter()
            .any(|(_, column)| !row[*column].trim().is_empty())
        {
            continue;
        }

        let mut output = blank_row();
        output[0] = "detail".to_owned();
        output[1] = "partial".to_owned();
        output[2] = month.to_owned();
        for (field, destination) in [
            ("date", 3),
            ("subjournal", 4),
            ("voucher", 5),
            ("account", 7),
            ("currency", 8),
            ("side", 9),
            ("amount", 10),
        ] {
            output[destination] = row[columns[field]].to_owned();
        }
        for (field, destination) in [
            ("sequence", 6),
            ("annex", 11),
            ("cost_center", 12),
            ("document_type", 13),
            ("document_number", 14),
            ("document_date", 15),
            ("tax_rate_type", 16),
            ("tax_rate", 17),
            ("tax_base", 18),
            ("igv_rate_code", 19),
            ("igv_rate", 20),
            ("igv_amount", 21),
            ("igv_without_credit", 22),
            ("sales_igv_rate_code", 23),
            ("sales_igv_rate", 24),
            ("sales_igv_amount", 25),
            ("memo", 26),
        ] {
            if let Some(column) = optional(field) {
                output[destination] = row[column].to_owned();
            }
        }
        output[27] = row_number.to_string();
        writer.write_record(output)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}

fn blank_row() -> Vec<String> {
    vec![String::new(); OUTPUT_FIELDS.len()]
}
