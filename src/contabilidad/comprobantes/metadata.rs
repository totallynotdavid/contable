use super::{unique_columns, valid_date};
use crate::{
    contabilidad::{moneda::MonedaAsiento, tipo_cambio},
    vouchers::column,
};
use std::error::Error;

#[derive(Default)]
pub(super) struct VoucherMetadata {
    pub(super) description: Option<String>,
    pub(super) conversion: Option<String>,
    pub(super) conversion_type: Option<String>,
    pub(super) exchange_rate: Option<String>,
    pub(super) exchange_date: Option<String>,
    pub(super) rate_selection: Option<String>,
    pub(super) source_currency: Option<String>,
}

pub(super) const DETAIL_CONVERSION_COLUMNS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "exchange_rate",
];

pub(super) fn split_voucher_metadata(
    journal_data: &[u8],
    voucher_data: &[u8],
) -> Result<(VoucherMetadata, Vec<u8>), Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let description_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_description");
    let conversion_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_conversion");
    let conversion_type_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_conversion_type");
    let exchange_rate_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_exchange_rate");
    let exchange_date_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_exchange_date");
    let rate_selection_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_rate_selection");
    let source_currency_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_source_currency");
    let metadata_columns = [
        description_column,
        conversion_column,
        conversion_type_column,
        exchange_rate_column,
        exchange_date_column,
        rate_selection_column,
        source_currency_column,
    ];
    if metadata_columns.iter().all(Option::is_none) {
        return Ok((VoucherMetadata::default(), voucher_data.to_vec()));
    }
    unique_columns(&voucher_headers, "voucher")?;
    for (column, name) in [
        (description_column, "voucher_description"),
        (conversion_column, "voucher_conversion"),
        (conversion_type_column, "voucher_conversion_type"),
        (exchange_rate_column, "voucher_exchange_rate"),
        (exchange_date_column, "voucher_exchange_date"),
        (rate_selection_column, "voucher_rate_selection"),
        (source_currency_column, "voucher_source_currency"),
    ] {
        if column.is_some() && journal_headers.iter().any(|header| header == name) {
            return Err(format!("{name} is reserved for voucher header metadata").into());
        }
    }

    let mut metadata = VoucherMetadata::default();
    let mut voucher_date = None;
    let mut rows = Vec::new();
    for (index, row) in voucher_reader.records().enumerate() {
        let row = row?;
        if row.len() != voucher_headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if let Some(column) = description_column {
            let value = row[column].to_owned();
            if value.chars().count() > 40 {
                return Err(format!(
                    "row {}: voucher description must contain at most 40 characters",
                    index + 2
                )
                .into());
            }
            capture_header_value(
                &mut metadata.description,
                &row,
                column,
                "voucher description",
                index + 2,
            )?;
        }
        if let Some(column) = conversion_column {
            let value = match &row[column] {
                "" | "N" => "N".to_owned(),
                "S" => "S".to_owned(),
                _ => {
                    return Err(
                        format!("row {}: voucher_conversion must be S or N", index + 2).into(),
                    );
                }
            };
            if metadata
                .conversion
                .as_ref()
                .is_some_and(|first| first != &value)
            {
                return Err(format!(
                    "row {}: voucher conversion must be identical on every row",
                    index + 2
                )
                .into());
            }
            metadata.conversion = Some(value);
        }
        let date_column = voucher_headers.iter().position(|header| header == "date");
        if let Some(date_column) = date_column {
            let value = row[date_column].to_owned();
            if voucher_date.as_ref().is_some_and(|first| first != &value) {
                return Err(
                    format!("row {}: input must contain one dated voucher", index + 2).into(),
                );
            }
            voucher_date = Some(value);
        }
        for (column, target, name) in [
            (
                conversion_type_column,
                &mut metadata.conversion_type,
                "conversion type",
            ),
            (
                exchange_rate_column,
                &mut metadata.exchange_rate,
                "exchange rate",
            ),
            (
                exchange_date_column,
                &mut metadata.exchange_date,
                "exchange date",
            ),
            (
                rate_selection_column,
                &mut metadata.rate_selection,
                "rate selection",
            ),
        ] {
            if let Some(column) = column {
                capture_header_value(target, &row, column, name, index + 2)?;
            }
        }
        if let Some(column) = source_currency_column {
            capture_header_value(
                &mut metadata.source_currency,
                &row,
                column,
                "source currency",
                index + 2,
            )?;
        }
        rows.push(row);
    }

    metadata.conversion_type = nonempty(metadata.conversion_type);
    metadata.exchange_rate = nonempty(metadata.exchange_rate);
    metadata.exchange_date = nonempty(metadata.exchange_date);
    metadata.rate_selection = nonempty(metadata.rate_selection);
    metadata.source_currency = nonempty(metadata.source_currency);
    if let Some(source_currency) = metadata.source_currency.as_deref() {
        MonedaAsiento::parse(source_currency)
            .map_err(|_| "voucher_source_currency must be MN or US")?;
    }
    if metadata.conversion_type.is_some()
        || metadata.exchange_rate.is_some()
        || metadata.exchange_date.is_some()
        || metadata.rate_selection.is_some()
    {
        validate_conversion_metadata(
            &mut metadata,
            voucher_date.as_deref().ok_or("voucher is missing date")?,
        )?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    let mut headers = csv::StringRecord::new();
    for (index, header) in voucher_headers.iter().enumerate() {
        if !metadata_columns.contains(&Some(index)) {
            headers.push_field(header);
        }
    }
    writer.write_record(&headers)?;
    for row in rows {
        let mut detail = csv::StringRecord::new();
        for (index, value) in row.iter().enumerate() {
            if !metadata_columns.contains(&Some(index)) {
                detail.push_field(value);
            }
        }
        writer.write_record(&detail)?;
    }
    Ok((metadata, writer.into_inner()?))
}

pub(super) fn prepare_detail_conversion_schema(
    journal_data: &[u8],
    voucher_data: &[u8],
    voucher_conversion: Option<&str>,
) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let voucher_columns = unique_columns(&voucher_headers, "voucher")?;
    let voucher_metadata = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter_map(|name| voucher_columns.get(*name).copied())
        .collect::<Vec<_>>();
    if !voucher_metadata.is_empty() && voucher_metadata.len() != DETAIL_CONVERSION_COLUMNS.len() {
        return Err("per-line conversion metadata requires conversion_type, rate_date, rate_selection, and exchange_rate".into());
    }

    if voucher_metadata.len() == DETAIL_CONVERSION_COLUMNS.len() {
        let rows = voucher_reader.records().collect::<Result<Vec<_>, _>>()?;
        validate_detail_conversion_metadata(&voucher_headers, &rows, voucher_conversion)?;
    }

    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_columns = unique_columns(&journal_headers, "journal")?;
    let columns = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter(|name| {
            voucher_metadata.len() == DETAIL_CONVERSION_COLUMNS.len()
                || journal_columns.contains_key(**name)
        })
        .copied()
        .collect::<Vec<_>>();
    let missing_journal = columns
        .iter()
        .filter(|name| !journal_columns.contains_key(**name))
        .copied()
        .collect::<Vec<_>>();
    let missing_voucher = columns
        .iter()
        .filter(|name| !voucher_columns.contains_key(**name))
        .copied()
        .collect::<Vec<_>>();

    Ok((
        append_csv_columns(journal_data, &journal_headers, &missing_journal, "journal")?,
        append_csv_columns(voucher_data, &voucher_headers, &missing_voucher, "voucher")?,
    ))
}

pub(super) fn require_detail_conversion_metadata_for_modify(
    journal_data: &[u8],
    voucher_data: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_columns = unique_columns(&journal_headers, "journal")?;
    let detail_columns = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter_map(|name| journal_columns.get(*name).copied())
        .collect::<Vec<_>>();
    if detail_columns.is_empty() {
        return Ok(());
    }

    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let voucher_columns = unique_columns(&voucher_headers, "voucher")?;
    let present_count = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter(|name| voucher_columns.contains_key(**name))
        .count();
    if present_count == DETAIL_CONVERSION_COLUMNS.len() {
        return Ok(());
    }
    if present_count != 0 {
        return Err("per-line conversion metadata requires conversion_type, rate_date, rate_selection, and exchange_rate".into());
    }

    let voucher_subjournal = column(&voucher_headers, "subjournal")?;
    let voucher_number = column(&voucher_headers, "voucher")?;
    let first = voucher_reader
        .records()
        .next()
        .ok_or("voucher has no lines")??;
    let key = (&first[voucher_subjournal], &first[voucher_number]);
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if row.len() != journal_headers.len() {
            return Err(format!("journal row {}: wrong number of columns", index + 2).into());
        }
        if (&row[journal_subjournal], &row[journal_voucher]) == key
            && detail_columns.iter().any(|column| !row[*column].is_empty())
        {
            return Err("modified voucher must include its per-line conversion metadata".into());
        }
    }
    Ok(())
}

fn validate_detail_conversion_metadata(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
    voucher_conversion: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let conversion_type = column(headers, "conversion_type")?;
    let rate_date = column(headers, "rate_date")?;
    let rate_selection = column(headers, "rate_selection")?;
    let exchange_rate = column(headers, "exchange_rate")?;
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        let kind = &row[conversion_type];
        let rate_date_value = &row[rate_date];
        let selection = &row[rate_selection];
        let rate = &row[exchange_rate];
        match kind {
            "" if [rate_date_value, selection, rate]
                .iter()
                .all(|value| value.is_empty()) => {}
            "M" | "V" => {
                let expected_selection = if kind == "M" { "buy" } else { "sell" };
                if !valid_date(rate_date_value) || selection != expected_selection {
                    return Err(format!(
                        "row {}: M/V detail conversion requires a valid rate date and matching rate selection",
                        index + 2
                    )
                    .into());
                }
                tipo_cambio::rate_units(rate)?;
            }
            "F" => {
                if !valid_date(rate_date_value) || !matches!(selection, "buy" | "sell") {
                    return Err(format!(
                        "row {}: F detail conversion requires a valid rate date and buy/sell selection",
                        index + 2
                    )
                    .into());
                }
                tipo_cambio::rate_units(rate)?;
            }
            "C" => {
                if !rate_date_value.is_empty() || selection != "custom" {
                    return Err(format!(
                        "row {}: C detail conversion requires a custom rate without a lookup date",
                        index + 2
                    )
                    .into());
                }
                tipo_cambio::custom_rate_units(rate)?;
            }
            "" => {
                return Err(
                    format!("row {}: rate fields require a conversion type", index + 2).into(),
                );
            }
            _ => {
                return Err(format!(
                    "row {}: conversion type must be M, V, C, F, or blank",
                    index + 2
                )
                .into());
            }
        }
    }
    if rows.iter().any(|row| !row[conversion_type].is_empty())
        && voucher_conversion.is_some_and(|value| value != "S")
    {
        return Err("per-line conversion requires voucher_conversion=S".into());
    }
    Ok(())
}

pub(crate) fn append_csv_columns(
    data: &[u8],
    headers: &csv::StringRecord,
    columns: &[&str],
    label: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if columns.is_empty() {
        return Ok(data.to_vec());
    }
    let mut reader = csv::Reader::from_reader(data);
    let mut writer = csv::Writer::from_writer(Vec::new());
    let mut output_headers = headers.clone();
    for name in columns {
        output_headers.push_field(name);
    }
    writer.write_record(&output_headers)?;
    for (index, row) in reader.records().enumerate() {
        let mut row = row?;
        if row.len() != headers.len() {
            return Err(format!("{label} row {}: wrong number of columns", index + 2).into());
        }
        for _ in columns {
            row.push_field("");
        }
        writer.write_record(&row)?;
    }
    Ok(writer.into_inner()?)
}

fn capture_header_value(
    first: &mut Option<String>,
    row: &csv::StringRecord,
    column: usize,
    name: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    let value = row[column].to_owned();
    if first.as_ref().is_some_and(|initial| initial != &value) {
        return Err(
            format!("row {row_number}: voucher {name} must be identical on every row").into(),
        );
    }
    *first = Some(value);
    Ok(())
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

fn validate_conversion_metadata(
    metadata: &mut VoucherMetadata,
    voucher_date: &str,
) -> Result<(), Box<dyn Error>> {
    let kind = metadata
        .conversion_type
        .as_deref()
        .ok_or("conversion rate fields require voucher_conversion_type")?;
    let rate = metadata
        .exchange_rate
        .as_deref()
        .ok_or("voucher conversion type requires voucher_exchange_rate")?;
    let date = metadata.exchange_date.as_deref().unwrap_or("");
    let selection = metadata.rate_selection.as_deref().unwrap_or("");
    match kind {
        "M" | "V" => {
            tipo_cambio::rate_units(rate)?;
            let expected_selection = if kind == "M" { "buy" } else { "sell" };
            if date != voucher_date || selection != expected_selection {
                return Err(
                    "M/V conversion metadata must use the voucher date and matching rate selection"
                        .into(),
                );
            }
        }
        "F" => {
            tipo_cambio::rate_units(rate)?;
            if !valid_date(date) || !matches!(selection, "buy" | "sell") {
                return Err(
                    "F conversion metadata requires a valid exchange date and buy/sell selection"
                        .into(),
                );
            }
        }
        "C" => {
            tipo_cambio::custom_rate_units(rate)?;
            if !date.is_empty() || selection != "custom" {
                return Err(
                    "C conversion metadata uses a custom rate without a lookup date".into(),
                );
            }
        }
        _ => return Err("voucher_conversion_type must be M, V, F, or C".into()),
    }
    if metadata
        .conversion
        .as_deref()
        .is_some_and(|value| value != "S")
    {
        return Err("voucher conversion type requires voucher_conversion=S".into());
    }
    metadata.conversion = Some("S".to_owned());
    Ok(())
}
