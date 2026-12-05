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
    if !matches!(moneda_origen, "MN" | "US") {
        return Err("source currency must be MN or US".into());
    }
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
        TipoConversion::Diaria { tasas, tipo } => {
            let selection = match tipo {
                "M" => "buy",
                "V" => "sell",
                _ => return Err("daily conversion type must be M or V".into()),
            };
            tipo_cambio::resolver_tasa(tasas, voucher_date, "US", selection)?
        }
        TipoConversion::Fecha {
            tasas,
            fecha,
            seleccion,
        } => {
            if !matches!(seleccion, "buy" | "sell") {
                return Err("rate selection must be buy or sell".into());
            }
            tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion)?
        }
        TipoConversion::Especial { tasa } => {
            if !tipo_cambio::positive_decimal(tasa) {
                return Err(
                    "custom rate must be a positive decimal with at most seven fractional digits"
                        .into(),
                );
            }
            tasa.to_owned()
        }
    };
    let rate = tipo_cambio::rate_units(&rate)?;

    let mut output_headers = csv::StringRecord::new();
    for header in &headers {
        if header == "amount" {
            output_headers.push_field("mn_amount");
            output_headers.push_field("us_amount");
        } else {
            output_headers.push_field(header);
        }
    }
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
        writer.write_record(&output_row)?;
    }
    let converted = writer.into_inner()?;
    out.write_all(&converted)?;
    Ok(())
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
