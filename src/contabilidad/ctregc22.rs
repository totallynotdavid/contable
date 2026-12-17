use crate::{
    contabilidad::ctregc27,
    contabilidad::importes::{cents, money},
};
use std::{error::Error, io::Write, path::Path};

pub(crate) const MONTH: usize = 2;
pub(crate) const RECALCULATION: usize = 3;
pub(crate) const SOURCE: usize = 4;
pub(crate) const VOUCHER_DATE: usize = 5;
pub(crate) const SUBJOURNAL: usize = 6;
pub(crate) const VOUCHER: usize = 7;
pub(crate) const PURCHASE_COLUMN: usize = 8;
pub(crate) const CURRENCY: usize = 9;
pub(crate) const PROVIDER: usize = 10;
pub(crate) const RUC: usize = 11;
pub(crate) const PROVIDER_NAME: usize = 12;
pub(crate) const DOCUMENT_TYPE: usize = 13;
pub(crate) const DOCUMENT_NUMBER: usize = 14;
pub(crate) const DOCUMENT_DATE: usize = 15;
pub(crate) const DUE_DATE: usize = 16;
pub(crate) const TAXABLE_BASE: usize = 17;
pub(crate) const UNAFFECTED_BASE: usize = 18;
pub(crate) const IGV_RATE: usize = 19;
pub(crate) const IGV_AMOUNT: usize = 20;
pub(crate) const ISC_AMOUNT: usize = 21;
pub(crate) const PERCEPTION_AMOUNT: usize = 22;
pub(crate) const TOTAL_AMOUNT: usize = 23;
pub(crate) const REFERENCE_ANNEX: usize = 24;
pub(crate) const DEDUCTION_NUMBER: usize = 25;
pub(crate) const DEDUCTION_DATE: usize = 26;
pub(crate) const DEDUCTION_AMOUNT: usize = 27;
pub(crate) const PAYMENT_METHOD: usize = 28;
pub(crate) const EXTERNAL_PURCHASE: usize = 29;
pub(crate) const EXTERNAL_SERVICE_DOCUMENT_NUMBER: usize = 30;
pub(crate) const OTHER_TAXES_AMOUNT: usize = 32;
pub(crate) const ICBPER_AMOUNT: usize = 33;
pub(crate) const OTHER_TAX_AMOUNT: usize = 34;

pub(crate) type Row = Vec<String>;

pub(crate) struct Archive {
    pub(crate) rows: Vec<Row>,
    pub(crate) has_separate_other_tax_fields: bool,
}

pub fn listar(
    path: &Path,
    month: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, currency)?;
    let archive = leer(path)?;
    let rows = archive
        .rows
        .iter()
        .filter(|row| row[MONTH] == month && row[CURRENCY] == currency)
        .cloned()
        .collect::<Vec<_>>();
    escribir(&rows, out)
}

pub fn buscar(
    path: &Path,
    month: &str,
    currency: &str,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, currency)?;
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Err("search query must not be empty".into());
    }
    let archive = leer(path)?;
    let rows = archive
        .rows
        .iter()
        .filter(|row| {
            row[MONTH] == month
                && row[CURRENCY] == currency
                && row
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
        })
        .cloned()
        .collect::<Vec<_>>();
    escribir(&rows, out)
}

#[allow(clippy::too_many_arguments)]
pub fn consultar(
    path: &Path,
    month: &str,
    currency: &str,
    voucher_date: &str,
    subjournal: &str,
    voucher: &str,
    provider: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, currency)?;
    let archive = leer(path)?;
    let index = seleccionar(
        &archive.rows,
        month,
        currency,
        voucher_date,
        subjournal,
        voucher,
        provider,
        document_type,
        document_number,
    )?;
    escribir(std::slice::from_ref(&archive.rows[index]), out)
}

#[allow(clippy::too_many_arguments)]
pub fn modificar(
    path: &Path,
    month: &str,
    currency: &str,
    voucher_date: &str,
    subjournal: &str,
    voucher: &str,
    provider: &str,
    document_type: &str,
    document_number: &str,
    field: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, currency)?;
    let mut archive = leer(path)?;
    let index = seleccionar(
        &archive.rows,
        month,
        currency,
        voucher_date,
        subjournal,
        voucher,
        provider,
        document_type,
        document_number,
    )?;

    match field {
        "igv_amount" => {
            let amount = cents(value).map_err(|error| format!("igv_amount: {error}"))?;
            archive.rows[index][IGV_AMOUNT] = money(amount);
        }
        "external_service_document_number" => {
            let value = if value == "-" { "" } else { value };
            if value.chars().count() > 10 || value.contains('\r') || value.contains('\n') {
                return Err(
                    "external service document number must contain at most 10 characters".into(),
                );
            }
            archive.rows[index][EXTERNAL_SERVICE_DOCUMENT_NUMBER] = value.to_owned();
        }
        _ => {
            return Err("field must be igv_amount or external_service_document_number".into());
        }
    }
    escribir(&archive.rows, out)
}

pub(crate) fn leer(path: &Path) -> Result<Archive, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let current_schema = headers
        .iter()
        .eq(ctregc27::REGISTER_COLUMNS.iter().copied());
    let previous_schema = headers
        .iter()
        .eq(ctregc27::REGISTER_COLUMNS[..33].iter().copied());
    let prior_schema = headers
        .iter()
        .eq(ctregc27::REGISTER_COLUMNS[..32].iter().copied());
    let older_schema = headers
        .iter()
        .eq(ctregc27::REGISTER_COLUMNS[..31].iter().copied());
    let oldest_schema = headers.iter().eq(ctregc27::REGISTER_COLUMNS
        [..EXTERNAL_SERVICE_DOCUMENT_NUMBER]
        .iter()
        .copied());
    if !current_schema && !previous_schema && !prior_schema && !older_schema && !oldest_schema {
        return Err(format!(
            "purchase archive columns must be {}",
            ctregc27::REGISTER_COLUMNS.join(",")
        )
        .into());
    }

    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let mut row = record.iter().map(str::to_owned).collect::<Row>();
        while row.len() < ctregc27::REGISTER_COLUMNS.len() {
            row.push(String::new());
        }
        if row.len() != ctregc27::REGISTER_COLUMNS.len() {
            return Err(format!("row {} has the wrong number of fields", index + 2).into());
        }
        if row[0] != "purchase" || !matches!(row[1].as_str(), "partial" | "complete") {
            return Err(format!(
                "row {} is not a CTREGC27 purchase record with known parity",
                index + 2
            )
            .into());
        }
        validar_mes(&row[MONTH]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if !matches!(row[CURRENCY].as_str(), "MN" | "US") {
            return Err(format!("row {} has an invalid currency", index + 2).into());
        }
        rows.push(row);
    }
    Ok(Archive {
        rows,
        has_separate_other_tax_fields: current_schema,
    })
}

fn seleccionar(
    rows: &[Row],
    month: &str,
    currency: &str,
    voucher_date: &str,
    subjournal: &str,
    voucher: &str,
    provider: &str,
    document_type: &str,
    document_number: &str,
) -> Result<usize, Box<dyn Error>> {
    let matches = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            row[MONTH] == month
                && row[CURRENCY] == currency
                && row[VOUCHER_DATE] == voucher_date
                && row[SUBJOURNAL] == subjournal
                && row[VOUCHER] == voucher
                && row[PROVIDER] == provider
                && row[DOCUMENT_TYPE] == document_type
                && row[DOCUMENT_NUMBER] == document_number
        })
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err("purchase archive row not found".into()),
        _ => Err("purchase archive key is ambiguous".into()),
    }
}

fn validar_seleccion(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

pub(crate) fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    let Some((year, month_number)) = month.split_once('-') else {
        return Err("month must be YYYY-MM".into());
    };
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || month_number.len() != 2
        || !month_number.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&month_number.parse::<u8>().unwrap_or_default())
    {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn escribir(rows: &[Row], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ctregc27::REGISTER_COLUMNS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
