use crate::{
    contabilidad::{comprobantes::valid_date, tipo_cambio},
    vouchers::{cents, column, money},
};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

pub enum TipoConversion<'a> {
    Diaria {
        tasas: &'a Path,
        tipo: &'a str,
    },
    Fecha {
        tasas: &'a Path,
        fecha: &'a str,
        seleccion: &'a str,
    },
    Especial {
        tasa: &'a str,
    },
}

pub fn convertir(
    voucher: &Path,
    moneda_origen: &str,
    tipo: TipoConversion<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(voucher)?;
    let converted = convertir_bytes(&data, moneda_origen, tipo)?;
    out.write_all(&converted)?;
    Ok(())
}

pub(crate) fn convertir_bytes(
    data: &[u8],
    moneda_origen: &str,
    tipo: TipoConversion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if !matches!(moneda_origen, "MN" | "US") {
        return Err("source currency must be MN or US".into());
    }
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut unique = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique.insert(header))
    {
        return Err("voucher has empty or duplicate columns".into());
    }
    if headers.iter().any(|header| header == "voucher_conversion") {
        return Err("voucher_conversion is reserved for conversion metadata".into());
    }
    if ["currency", "mn_amount", "us_amount"]
        .iter()
        .any(|name| headers.iter().any(|header| header == *name))
    {
        return Err("conversion input must use one amount column without currency fields".into());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher_number = column(&headers, "voucher")?;
    let amount = column(&headers, "amount")?;
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    let first = rows.first().ok_or("voucher has no lines")?;
    let voucher_date = &first[date];
    let subjournal_code = &first[subjournal];
    let number = &first[voucher_number];
    if !valid_date(voucher_date) || subjournal_code.is_empty() || number.is_empty() {
        return Err("voucher has invalid date, subjournal, or number".into());
    }
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if row[date] != *voucher_date
            || row[subjournal] != *subjournal_code
            || row[voucher_number] != *number
        {
            return Err(format!("row {}: input must contain one dated voucher", index + 2).into());
        }
    }

    let rate = match tipo {
        TipoConversion::Diaria { tasas, tipo } => rate_diaria(tasas, voucher_date, tipo)?,
        TipoConversion::Fecha {
            tasas,
            fecha,
            seleccion,
        } => rate_fecha(tasas, fecha, seleccion)?,
        TipoConversion::Especial { tasa } => rate_especial(tasa)?,
    };

    let mut output_headers = csv::StringRecord::new();
    for header in &headers {
        if header == "amount" {
            output_headers.push_field("mn_amount");
            output_headers.push_field("us_amount");
        } else {
            output_headers.push_field(header);
        }
    }
    output_headers.push_field("voucher_conversion");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for (index, row) in rows.iter().enumerate() {
        let source = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        if source == 0 {
            return Err(format!("row {}: amount must be nonzero", index + 2).into());
        }
        let converted = convert_amount(source, rate, moneda_origen)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        let (mn, us) = match moneda_origen {
            "MN" => (source, converted),
            "US" => (converted, source),
            _ => unreachable!(),
        };
        let mut output_row = csv::StringRecord::new();
        for (column_index, header) in headers.iter().enumerate() {
            if header == "amount" {
                output_row.push_field(&money(mn));
                output_row.push_field(&money(us));
            } else {
                output_row.push_field(&row[column_index]);
            }
        }
        output_row.push_field("S");
        writer.write_record(&output_row)?;
    }
    Ok(writer.into_inner()?)
}

pub fn convertir_detalle(
    tasas: &Path,
    voucher: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(voucher)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut unique = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique.insert(header))
    {
        return Err("voucher has empty or duplicate columns".into());
    }
    if headers.iter().any(|header| header == "voucher_conversion") {
        return Err("voucher_conversion is reserved for conversion metadata".into());
    }
    if ["currency", "amount"]
        .iter()
        .any(|name| headers.iter().any(|header| header == *name))
    {
        return Err("detail conversion input must use MN/US amount columns".into());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher_number = column(&headers, "voucher")?;
    let mn_amount = column(&headers, "mn_amount")?;
    let us_amount = column(&headers, "us_amount")?;
    let conversion_type = column(&headers, "conversion_type")?;
    let rate_date = column(&headers, "rate_date")?;
    let rate_selection = column(&headers, "rate_selection")?;
    let exchange_rate = column(&headers, "exchange_rate")?;
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    let first = rows.first().ok_or("voucher has no lines")?;
    let voucher_date = &first[date];
    let subjournal_code = &first[subjournal];
    let number = &first[voucher_number];
    if !valid_date(voucher_date) || subjournal_code.is_empty() || number.is_empty() {
        return Err("voucher has invalid date, subjournal, or number".into());
    }
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if row[date] != *voucher_date
            || row[subjournal] != *subjournal_code
            || row[voucher_number] != *number
        {
            return Err(format!("row {}: input must contain one dated voucher", index + 2).into());
        }
    }
    let voucher_conversion = if rows.iter().any(|row| !row[conversion_type].is_empty()) {
        "S"
    } else {
        "N"
    };

    let metadata = [conversion_type, rate_date, rate_selection, exchange_rate];
    let mut output_headers = csv::StringRecord::new();
    for (index, header) in headers.iter().enumerate() {
        if !metadata.contains(&index) {
            output_headers.push_field(header);
        }
    }
    output_headers.push_field("voucher_conversion");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for (index, row) in rows.iter().enumerate() {
        let mn = super::optional_cents(&row[mn_amount])
            .map_err(|error| format!("row {}: invalid mn_amount: {error}", index + 2))?;
        let mut us = super::optional_cents(&row[us_amount])
            .map_err(|error| format!("row {}: invalid us_amount: {error}", index + 2))?;
        let custom_rate = &row[exchange_rate];
        let conversion_rate = match &row[conversion_type] {
            "" => {
                if [rate_date, rate_selection, exchange_rate]
                    .iter()
                    .any(|column| !row[*column].is_empty())
                {
                    return Err(format!(
                        "row {}: rate fields require a conversion type",
                        index + 2
                    )
                    .into());
                }
                None
            }
            "M" | "V" => {
                if !row[rate_date].is_empty()
                    || !row[rate_selection].is_empty()
                    || !custom_rate.is_empty()
                {
                    return Err(format!(
                        "row {}: M/V conversion uses the voucher date only",
                        index + 2
                    )
                    .into());
                }
                Some(rate_diaria(tasas, &row[date], &row[conversion_type])?)
            }
            "F" => {
                if custom_rate.is_empty() {
                    Some(rate_fecha(tasas, &row[rate_date], &row[rate_selection])?)
                } else {
                    return Err(format!(
                        "row {}: F conversion cannot include a custom rate",
                        index + 2
                    )
                    .into());
                }
            }
            "C" => {
                if !row[rate_date].is_empty() || !row[rate_selection].is_empty() {
                    return Err(
                        format!("row {}: C conversion uses a custom rate only", index + 2).into(),
                    );
                }
                Some(rate_especial(custom_rate)?)
            }
            _ => {
                return Err(format!(
                    "row {}: conversion type must be M, V, C, F, or blank",
                    index + 2
                )
                .into());
            }
        };
        if let Some(rate) = conversion_rate {
            if mn == 0 {
                return Err(
                    format!("row {}: conversion requires a nonzero MN amount", index + 2).into(),
                );
            }
            if us != 0 {
                return Err(format!(
                    "row {}: leave us_amount blank when conversion is selected",
                    index + 2
                )
                .into());
            }
            us = convert_amount(mn, rate, "MN")
                .map_err(|error| format!("row {}: {error}", index + 2))?;
        }
        if mn == 0 && us == 0 {
            return Err(format!(
                "row {}: at least one currency amount is required",
                index + 2
            )
            .into());
        }
        let mut output_row = csv::StringRecord::new();
        for (column_index, _) in headers.iter().enumerate() {
            if metadata.contains(&column_index) {
                continue;
            }
            if column_index == mn_amount {
                output_row.push_field(&money(mn));
            } else if column_index == us_amount {
                output_row.push_field(&money(us));
            } else {
                output_row.push_field(&row[column_index]);
            }
        }
        output_row.push_field(voucher_conversion);
        writer.write_record(&output_row)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn rate_diaria(tasas: &Path, fecha: &str, tipo: &str) -> Result<i128, Box<dyn Error>> {
    let seleccion = match tipo {
        "M" => "buy",
        "V" => "sell",
        _ => return Err("daily conversion type must be M or V".into()),
    };
    let rate = tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion)?;
    tipo_cambio::rate_units(&rate)
}

fn rate_fecha(tasas: &Path, fecha: &str, seleccion: &str) -> Result<i128, Box<dyn Error>> {
    if !matches!(seleccion, "buy" | "sell") {
        return Err("rate selection must be buy or sell".into());
    }
    let rate = tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion)?;
    tipo_cambio::rate_units(&rate)
}

fn rate_especial(tasa: &str) -> Result<i128, Box<dyn Error>> {
    tipo_cambio::rate_units(tasa)
}

fn convert_amount(amount: i128, rate: i128, source_currency: &str) -> Result<i128, &'static str> {
    let (numerator, denominator) = match source_currency {
        "MN" => (
            amount
                .checked_mul(tipo_cambio::RATE_SCALE)
                .ok_or("amount overflow")?,
            rate,
        ),
        "US" => (
            amount.checked_mul(rate).ok_or("amount overflow")?,
            tipo_cambio::RATE_SCALE,
        ),
        _ => return Err("source currency must be MN or US"),
    };
    round_ratio(numerator, denominator)
}

fn round_ratio(numerator: i128, denominator: i128) -> Result<i128, &'static str> {
    let absolute = numerator.checked_abs().ok_or("amount overflow")?;
    let rounded_up = denominator / 2 + denominator % 2;
    let quotient = absolute / denominator;
    let remainder = absolute % denominator;
    let result = quotient
        .checked_add(i128::from(remainder >= rounded_up))
        .ok_or("amount overflow")?;
    if numerator < 0 {
        result.checked_neg().ok_or("amount overflow")
    } else {
        Ok(result)
    }
}
