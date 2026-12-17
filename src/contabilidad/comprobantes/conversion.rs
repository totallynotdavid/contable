use crate::{
    contabilidad::{
        comprobantes::valid_date,
        importes::{cents, money},
        moneda::MonedaAsiento,
        tipo_cambio,
    },
    vouchers::column,
};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

#[derive(Clone, Copy)]
pub enum TipoConversion<'a> {
    Diaria {
        tasas: &'a Path,
        tipo: TipoConversionDiaria,
    },
    Fecha {
        tasas: &'a Path,
        fecha: &'a str,
        seleccion: SeleccionTasa,
    },
    Especial {
        tasa: &'a str,
    },
}

#[derive(Clone, Copy)]
pub enum TipoConversionDiaria {
    Compra,
    Venta,
}

impl TipoConversionDiaria {
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "M" => Some(Self::Compra),
            "V" => Some(Self::Venta),
            _ => None,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Compra => "M",
            Self::Venta => "V",
        }
    }

    fn selection(self) -> SeleccionTasa {
        match self {
            Self::Compra => SeleccionTasa::Compra,
            Self::Venta => SeleccionTasa::Venta,
        }
    }
}

#[derive(Clone, Copy)]
pub enum SeleccionTasa {
    Compra,
    Venta,
}

impl SeleccionTasa {
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "buy" => Some(Self::Compra),
            "sell" => Some(Self::Venta),
            _ => None,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Compra => "buy",
            Self::Venta => "sell",
        }
    }
}

pub(crate) fn seleccionar<'a>(
    kind: &'a str,
    date: &'a str,
    selection: &'a str,
    custom_rate: &'a str,
    rates_path: Option<&'a Path>,
) -> Result<Option<TipoConversion<'a>>, Box<dyn Error>> {
    let conversion = match kind {
        "" => {
            if !date.is_empty() || !selection.is_empty() || !custom_rate.is_empty() {
                return Err("conversion details require conversion_type".into());
            }
            if rates_path.is_some() {
                return Err("RATES.csv must be '-' when conversion is blank".into());
            }
            return Ok(None);
        }
        "M" | "V" => {
            if !date.is_empty() || !selection.is_empty() || !custom_rate.is_empty() {
                return Err("M/V conversion uses the voucher date and no extra rate fields".into());
            }
            TipoConversion::Diaria {
                tasas: rates_path.ok_or("M/V conversion requires a rate CSV")?,
                tipo: TipoConversionDiaria::from_code(kind)
                    .ok_or("conversion_type must be M, V, F, or C")?,
            }
        }
        "F" => {
            let Some(seleccion) = SeleccionTasa::from_code(selection) else {
                return Err("F conversion needs a rate date and buy or sell selection".into());
            };
            if !super::valid_date(date) || !custom_rate.is_empty() {
                return Err("F conversion needs a rate date and buy or sell selection".into());
            }
            TipoConversion::Fecha {
                tasas: rates_path.ok_or("F conversion requires a rate CSV")?,
                fecha: date,
                seleccion,
            }
        }
        "C" => {
            if !date.is_empty() || !selection.is_empty() || custom_rate.is_empty() {
                return Err("C conversion needs a custom rate only".into());
            }
            if rates_path.is_some() {
                return Err("RATES.csv must be '-' for C conversion".into());
            }
            TipoConversion::Especial { tasa: custom_rate }
        }
        _ => return Err("conversion_type must be M, V, F, or C".into()),
    };
    Ok(Some(conversion))
}

struct ConversionMetadata {
    kind: String,
    rate: String,
    date: String,
    selection: String,
}

fn has_conversion_metadata(headers: &csv::StringRecord) -> bool {
    [
        "voucher_conversion",
        "voucher_conversion_type",
        "voucher_exchange_rate",
        "voucher_exchange_date",
        "voucher_rate_selection",
        "voucher_source_currency",
    ]
    .iter()
    .any(|reserved| headers.iter().any(|header| header == *reserved))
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
    let moneda_origen = MonedaAsiento::parse(moneda_origen)?;
    convertir_bytes_con_moneda(data, moneda_origen, tipo)
}

fn convertir_bytes_con_moneda(
    data: &[u8],
    moneda_origen: MonedaAsiento,
    tipo: TipoConversion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut unique = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique.insert(header))
    {
        return Err("voucher has empty or duplicate columns".into());
    }
    if has_conversion_metadata(&headers) {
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

    let (rate, metadata) = resolve_voucher_rate(voucher_date, tipo)?;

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
    output_headers.push_field("voucher_conversion_type");
    output_headers.push_field("voucher_exchange_rate");
    output_headers.push_field("voucher_exchange_date");
    output_headers.push_field("voucher_rate_selection");
    output_headers.push_field("voucher_source_currency");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for (index, row) in rows.iter().enumerate() {
        let source = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let converted = convertir_importe(source, rate, moneda_origen)
            .map_err(|error| format!("row {}: {error}", index + 2))?;
        let (mn, us) = match moneda_origen {
            MonedaAsiento::Nacional => (source, converted),
            MonedaAsiento::Dolar => (converted, source),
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
        output_row.push_field(&metadata.kind);
        output_row.push_field(&metadata.rate);
        output_row.push_field(&metadata.date);
        output_row.push_field(&metadata.selection);
        output_row.push_field(moneda_origen.code());
        writer.write_record(&output_row)?;
    }
    Ok(writer.into_inner()?)
}

pub(crate) fn convertir_journal_bytes(
    data: &[u8],
    tipo: TipoConversion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let columns = super::unique_columns(&headers, "generated voucher")?;
    let currency_column = *columns
        .get("currency")
        .ok_or("generated voucher is missing currency")?;
    let mut rows = Vec::new();
    let mut currency: Option<MonedaAsiento> = None;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "generated voucher row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        let Ok(row_currency) = MonedaAsiento::parse(&record[currency_column]) else {
            return Err("generated voucher must use one MN or US currency".into());
        };
        if currency.is_some_and(|value| value != row_currency) {
            return Err("generated voucher must use one MN or US currency".into());
        }
        currency = Some(row_currency);
        rows.push(record);
    }
    let currency = currency.ok_or("generated voucher has no lines")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(
        headers
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (index != currency_column).then_some(value)),
    )?;
    for row in rows {
        writer.write_record(
            row.iter()
                .enumerate()
                .filter_map(|(index, value)| (index != currency_column).then_some(value)),
        )?;
    }
    convertir_bytes_con_moneda(&writer.into_inner()?, currency, tipo)
}

fn resolve_voucher_rate(
    voucher_date: &str,
    tipo: TipoConversion<'_>,
) -> Result<(i128, ConversionMetadata), Box<dyn Error>> {
    let metadata = match tipo {
        TipoConversion::Diaria { tasas, tipo } => {
            let selection = tipo.selection();
            ConversionMetadata {
                kind: tipo.code().to_owned(),
                rate: tipo_cambio::resolver_tasa(tasas, voucher_date, "US", selection.code())?,
                date: voucher_date.to_owned(),
                selection: selection.code().to_owned(),
            }
        }
        TipoConversion::Fecha {
            tasas,
            fecha,
            seleccion,
        } => ConversionMetadata {
            kind: "F".to_owned(),
            rate: rate_fecha_value(tasas, fecha, seleccion)?,
            date: fecha.to_owned(),
            selection: seleccion.code().to_owned(),
        },
        TipoConversion::Especial { tasa } => {
            tipo_cambio::custom_rate_units(tasa)?;
            ConversionMetadata {
                kind: "C".to_owned(),
                rate: tasa.to_owned(),
                date: String::new(),
                selection: "custom".to_owned(),
            }
        }
    };
    let units = tipo_cambio::rate_units(&metadata.rate)?;
    Ok((units, metadata))
}

pub(crate) fn resolved_rate_units(
    voucher_date: &str,
    tipo: &TipoConversion<'_>,
) -> Result<i128, Box<dyn Error>> {
    resolve_voucher_rate(voucher_date, *tipo).map(|(rate, _)| rate)
}

fn rate_fecha_value(
    tasas: &Path,
    fecha: &str,
    seleccion: SeleccionTasa,
) -> Result<String, Box<dyn Error>> {
    tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion.code())
}

pub fn convertir_detalle(
    tasas: &Path,
    voucher: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    convertir_detalle_con_moneda(tasas, voucher, "MN", out)
}

pub fn convertir_detalle_con_moneda(
    tasas: &Path,
    voucher: &Path,
    moneda_origen: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let moneda_origen = MonedaAsiento::parse(moneda_origen)?;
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
    if has_conversion_metadata(&headers) {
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
    let (mut source_mn, mut source_us, mut source_unknown) = (false, false, false);
    if voucher_conversion == "S" {
        for row in &rows {
            if !row[conversion_type].is_empty() {
                match moneda_origen {
                    MonedaAsiento::Nacional => source_mn = true,
                    MonedaAsiento::Dolar => source_us = true,
                }
                continue;
            }
            let mn = super::optional_cents(&row[mn_amount])? != 0;
            let us = super::optional_cents(&row[us_amount])? != 0;
            match (mn, us) {
                (true, false) => source_mn = true,
                (false, true) => source_us = true,
                (true, true) => source_unknown = true,
                (false, false) => {}
            }
        }
    }
    let voucher_source_currency = match (source_mn, source_us, source_unknown) {
        (true, false, false) => "MN",
        (false, true, false) => "US",
        _ => "",
    };

    let mut output_headers = csv::StringRecord::new();
    for header in &headers {
        output_headers.push_field(header);
    }
    output_headers.push_field("voucher_conversion");
    output_headers.push_field("voucher_source_currency");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for (index, row) in rows.iter().enumerate() {
        let mut mn = super::optional_cents(&row[mn_amount])
            .map_err(|error| format!("row {}: invalid mn_amount: {error}", index + 2))?;
        let mut us = super::optional_cents(&row[us_amount])
            .map_err(|error| format!("row {}: invalid us_amount: {error}", index + 2))?;
        let custom_rate = &row[exchange_rate];
        let (conversion_rate, resolved_metadata) = match &row[conversion_type] {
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
                (None, None)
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
                let conversion = TipoConversionDiaria::from_code(&row[conversion_type])
                    .ok_or("daily conversion type must be M or V")?;
                let (rate, metadata) = rate_diaria(tasas, &row[date], conversion)?;
                (Some(rate), Some(metadata))
            }
            "F" => {
                if custom_rate.is_empty() {
                    let selection = SeleccionTasa::from_code(&row[rate_selection])
                        .ok_or("rate selection must be buy or sell")?;
                    let (rate, metadata) = rate_fecha(tasas, &row[rate_date], selection)?;
                    (Some(rate), Some(metadata))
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
                let (rate, metadata) = rate_especial(custom_rate)?;
                (Some(rate), Some(metadata))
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
            let (source, target) = if moneda_origen == MonedaAsiento::Nacional {
                (mn, us)
            } else {
                (us, mn)
            };
            if target != 0 {
                let target_field = if moneda_origen == MonedaAsiento::Nacional {
                    "us_amount"
                } else {
                    "mn_amount"
                };
                return Err(format!(
                    "row {}: leave {target_field} blank when conversion is selected",
                    index + 2
                )
                .into());
            }
            let converted = convertir_importe(source, rate, moneda_origen)
                .map_err(|error| format!("row {}: {error}", index + 2))?;
            if moneda_origen == MonedaAsiento::Nacional {
                us = converted;
            } else {
                mn = converted;
            }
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
            if column_index == conversion_type {
                output_row.push_field(
                    resolved_metadata
                        .as_ref()
                        .map_or(&row[column_index], |metadata| &metadata.kind),
                );
            } else if column_index == rate_date {
                output_row.push_field(
                    resolved_metadata
                        .as_ref()
                        .map_or(&row[column_index], |metadata| &metadata.date),
                );
            } else if column_index == rate_selection {
                output_row.push_field(
                    resolved_metadata
                        .as_ref()
                        .map_or(&row[column_index], |metadata| &metadata.selection),
                );
            } else if column_index == exchange_rate {
                output_row.push_field(
                    resolved_metadata
                        .as_ref()
                        .map_or(&row[column_index], |metadata| &metadata.rate),
                );
            } else if column_index == mn_amount {
                output_row.push_field(&money(mn));
            } else if column_index == us_amount {
                output_row.push_field(&money(us));
            } else {
                output_row.push_field(&row[column_index]);
            }
        }
        output_row.push_field(voucher_conversion);
        output_row.push_field(voucher_source_currency);
        writer.write_record(&output_row)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn rate_diaria(
    tasas: &Path,
    fecha: &str,
    tipo: TipoConversionDiaria,
) -> Result<(i128, ConversionMetadata), Box<dyn Error>> {
    let seleccion = tipo.selection();
    let rate = tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion.code())?;
    let units = tipo_cambio::rate_units(&rate)?;
    Ok((
        units,
        ConversionMetadata {
            kind: tipo.code().to_owned(),
            rate,
            date: fecha.to_owned(),
            selection: seleccion.code().to_owned(),
        },
    ))
}

fn rate_fecha(
    tasas: &Path,
    fecha: &str,
    seleccion: SeleccionTasa,
) -> Result<(i128, ConversionMetadata), Box<dyn Error>> {
    let rate = tipo_cambio::resolver_tasa(tasas, fecha, "US", seleccion.code())?;
    let units = tipo_cambio::rate_units(&rate)?;
    Ok((
        units,
        ConversionMetadata {
            kind: "F".to_owned(),
            rate,
            date: fecha.to_owned(),
            selection: seleccion.code().to_owned(),
        },
    ))
}

fn rate_especial(tasa: &str) -> Result<(i128, ConversionMetadata), Box<dyn Error>> {
    let units = tipo_cambio::custom_rate_units(tasa)?;
    Ok((
        units,
        ConversionMetadata {
            kind: "C".to_owned(),
            rate: tasa.to_owned(),
            date: String::new(),
            selection: "custom".to_owned(),
        },
    ))
}

pub(crate) fn convert_amount(
    amount: i128,
    rate: i128,
    source_currency: &str,
) -> Result<i128, &'static str> {
    let currency =
        MonedaAsiento::from_code(source_currency).ok_or("source currency must be MN or US")?;
    convertir_importe(amount, rate, currency)
}

fn convertir_importe(
    amount: i128,
    rate: i128,
    source_currency: MonedaAsiento,
) -> Result<i128, &'static str> {
    let (numerator, denominator) = match source_currency {
        MonedaAsiento::Nacional => (
            amount
                .checked_mul(tipo_cambio::RATE_SCALE)
                .ok_or("amount overflow")?,
            rate,
        ),
        MonedaAsiento::Dolar => (
            amount.checked_mul(rate).ok_or("amount overflow")?,
            tipo_cambio::RATE_SCALE,
        ),
    };
    round_ratio(numerator, denominator)
}

pub(crate) fn minimum_mn_to_us(minimum_mn: i128, rate: i128) -> Result<i128, &'static str> {
    if minimum_mn < 0 {
        return Err("minimum cannot be negative");
    }
    if rate <= 0 {
        return Err("exchange rate must be positive");
    }
    let numerator = minimum_mn
        .checked_mul(tipo_cambio::RATE_SCALE)
        .ok_or("amount overflow")?;
    round_ratio_to_even(numerator, rate)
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

fn round_ratio_to_even(numerator: i128, denominator: i128) -> Result<i128, &'static str> {
    if numerator < 0 || denominator <= 0 {
        return Err("amount and denominator must be nonnegative and positive, respectively");
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let round_up = remainder > denominator - remainder
        || (remainder == denominator - remainder && quotient % 2 == 1);
    if round_up {
        quotient.checked_add(1).ok_or("amount overflow")
    } else {
        Ok(quotient)
    }
}
