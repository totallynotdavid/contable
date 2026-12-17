use crate::{
    contabilidad::{comprobantes::valid_date, periodos::MesContable},
    vouchers::column,
};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

pub(crate) type Rate = (String, String, String, String);
pub(crate) const RATE_SCALE: i128 = 10_000_000;
pub(crate) const MAX_CUSTOM_CONVERSION_RATE_UNITS: i128 = 9_999 * RATE_SCALE + 9_999_990;

fn rates(path: &Path) -> Result<Vec<Rate>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let currency = column(&headers, "currency")?;
    let buy = column(&headers, "buy")?;
    let sell = column(&headers, "sell")?;
    if headers.len() != 4 {
        return Err("exchange rate CSV must have exactly four columns".into());
    }
    let mut seen = HashSet::new();
    let mut values = Vec::new();
    for row in reader.records() {
        let row = row?;
        validate(&row[date], &row[currency], &row[buy], &row[sell])?;
        let key = (row[date].to_owned(), row[currency].to_owned());
        if !seen.insert(key) {
            return Err("duplicate exchange rate date and currency".into());
        }
        values.push((
            row[date].to_owned(),
            row[currency].to_owned(),
            row[buy].to_owned(),
            row[sell].to_owned(),
        ));
    }
    Ok(values)
}

pub(crate) fn rates_for_month(path: &Path, month: &str) -> Result<Vec<Rate>, Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    let month_code = month.code();
    let mut selected: Vec<_> = rates(path)?
        .into_iter()
        .filter(|rate| rate.0.starts_with(&month_code))
        .collect();
    selected.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    Ok(selected)
}

pub(crate) fn validate(
    date: &str,
    currency: &str,
    buy: &str,
    sell: &str,
) -> Result<(), Box<dyn Error>> {
    validate_key(date, currency)?;
    if !positive_decimal(buy) || !positive_decimal(sell) {
        return Err("rates must be positive decimals with at most seven fractional digits".into());
    }
    Ok(())
}

fn validate_key(date: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if !valid_date(date) {
        return Err("invalid date".into());
    }
    if currency.len() != 2 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("currency must be two uppercase letters".into());
    }
    if currency == "UZ" && !is_month_end(date) {
        return Err("UZ exchange rate date must be the last day of the month".into());
    }
    Ok(())
}

pub fn validar_tasa_cierre(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    validar_tasa_cierre_mes(path, MesContable::parse(month)?)
}

pub(crate) fn validar_tasa_cierre_mes(
    path: &Path,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    let first_day = month.first_day();
    if !rates(path)?
        .iter()
        .any(|rate| rate.0 == first_day && rate.1 == "US")
    {
        return Err(format!("missing US exchange rate for first day of {}", month.code()).into());
    }
    Ok(())
}

fn is_month_end(date: &str) -> bool {
    let year = date[..4].parse::<u32>().unwrap();
    let month = date[5..7].parse::<u32>().unwrap();
    let day = date[8..10].parse::<u32>().unwrap();
    let last_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => return false,
    };
    day == last_day
}

pub(crate) fn positive_decimal(value: &str) -> bool {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.len() <= 7
        && fraction.bytes().all(|b| b.is_ascii_digit())
        && !value.ends_with('.')
        && value.bytes().any(|b| matches!(b, b'1'..=b'9'))
}

pub(crate) fn rate_units(value: &str) -> Result<i128, Box<dyn Error>> {
    if !positive_decimal(value) {
        return Err("rate must be a positive decimal with at most seven fractional digits".into());
    }
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let whole = whole.parse::<i128>()?;
    let fraction = format!("{fraction:0<7}").parse::<i128>()?;
    whole
        .checked_mul(RATE_SCALE)
        .and_then(|integer| integer.checked_add(fraction))
        .ok_or_else(|| "exchange rate overflow".into())
}

pub(crate) fn custom_rate_units(value: &str) -> Result<i128, Box<dyn Error>> {
    let units = rate_units(value)?;
    if units > MAX_CUSTOM_CONVERSION_RATE_UNITS {
        return Err("custom rate must not exceed 9999.999999".into());
    }
    Ok(units)
}

pub(crate) fn resolver_tasa(
    path: &Path,
    date: &str,
    currency: &str,
    selection: &str,
) -> Result<String, Box<dyn Error>> {
    validate_key(date, currency)?;
    let rate = rates(path)?
        .into_iter()
        .find(|rate| rate.0 == date && rate.1 == currency)
        .ok_or("exchange rate not found")?;
    match selection {
        "buy" => Ok(rate.2),
        "sell" => Ok(rate.3),
        _ => Err("rate selection must be buy or sell".into()),
    }
}

fn write_resolution(
    out: impl Write,
    kind: &str,
    date: &str,
    rate_date: &str,
    currency: &str,
    selection: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["type", "date", "rate_date", "currency", "selection", "rate"])?;
    writer.write_record([kind, date, rate_date, currency, selection, value])?;
    writer.flush()?;
    Ok(())
}

pub fn resolver_diario(
    path: &Path,
    kind: &str,
    date: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selection = match kind {
        "M" => "buy",
        "V" => "sell",
        _ => return Err("conversion type must be M or V".into()),
    };
    let rate = resolver_tasa(path, date, currency, selection)?;
    write_resolution(out, kind, date, date, currency, selection, &rate)
}

pub fn resolver_fecha(
    path: &Path,
    date: &str,
    currency: &str,
    rate_date: &str,
    selection: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !valid_date(date) {
        return Err("invalid date".into());
    }
    if !matches!(selection, "buy" | "sell") {
        return Err("rate selection must be buy or sell".into());
    }
    let rate = resolver_tasa(path, rate_date, currency, selection)?;
    write_resolution(out, "F", date, rate_date, currency, selection, &rate)
}

pub fn resolver_especial(
    date: &str,
    currency: &str,
    rate: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_key(date, currency)?;
    custom_rate_units(rate)?;
    write_resolution(out, "C", date, "", currency, "custom", rate)
}

fn write_rates(out: impl Write, values: Vec<Rate>) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["date", "currency", "buy", "sell"])?;
    for (date, currency, buy, sell) in values {
        writer.write_record([date, currency, buy, sell])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_rates(out, Vec::new())
}

pub fn consultar(
    path: &Path,
    date: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_key(date, currency)?;
    let found: Vec<_> = rates(path)?
        .into_iter()
        .filter(|r| r.0 == date && r.1 == currency)
        .collect();
    if found.is_empty() {
        return Err("exchange rate not found".into());
    }
    write_rates(out, found)
}

pub fn emitir(path: &Path, date: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    emitir_filtrado(path, date, None, out)
}

pub fn emitir_filtrado(
    path: &Path,
    date: &str,
    currency: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if let Some(currency) = currency {
        validate_key(date, currency)?;
    } else if !valid_date(date) {
        return Err("invalid date".into());
    }
    let mut found: Vec<_> = rates(path)?
        .into_iter()
        .filter(|rate| rate.0 == date && currency.is_none_or(|code| rate.1 == code))
        .collect();
    if found.is_empty() {
        return Err(if currency.is_some() {
            "exchange rate not found for date and currency"
        } else {
            "exchange rates not found for date"
        }
        .into());
    }
    found.sort_by(|left, right| left.1.cmp(&right.1));
    write_rates(out, found)
}

pub fn aplicar_rango(
    path: &Path,
    currency: &str,
    start_date: &str,
    end_date: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if currency == "UZ" {
        return Err("CTCAMB02 does not support UZ closing rates".into());
    }
    validate_key(start_date, currency)?;
    validate_key(end_date, currency)?;
    if start_date > end_date {
        return Err("start date must be on or before end date".into());
    }
    if start_date[..7] != end_date[..7] {
        return Err("date range must stay within one month".into());
    }

    let mut values = rates(path)?;
    let mut source: Vec<_> = values
        .iter()
        .filter(|rate| rate.1 == currency && rate.0.as_str() <= end_date)
        .cloned()
        .collect();
    source.sort_by(|left, right| left.0.cmp(&right.0));

    let mut source_index = 0;
    let mut effective: Option<Rate> = None;
    let mut date = start_date.to_owned();
    loop {
        while source_index < source.len() && source[source_index].0 <= date {
            effective = Some(source[source_index].clone());
            source_index += 1;
        }
        let rate = effective
            .as_ref()
            .ok_or("no exchange rate exists on or before the start date")?;
        let daily = (
            date.clone(),
            currency.to_owned(),
            rate.2.clone(),
            rate.3.clone(),
        );
        if let Some(existing) = values
            .iter_mut()
            .find(|value| value.0 == date && value.1 == currency)
        {
            *existing = daily;
        } else {
            values.push(daily);
        }

        if date == end_date {
            break;
        }
        date = next_date(&date)?;
    }

    values.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    write_rates(out, values)
}

fn next_date(date: &str) -> Result<String, Box<dyn Error>> {
    let year = date[..4].parse::<u32>()?;
    let month = date[5..7].parse::<u32>()?;
    let day = date[8..10].parse::<u32>()?;
    if !is_month_end(date) {
        Ok(format!("{year:04}-{month:02}-{:02}", day + 1))
    } else if month < 12 {
        Ok(format!("{year:04}-{:02}-01", month + 1))
    } else {
        Ok(format!("{:04}-01-01", year + 1))
    }
}

pub fn agregar(
    path: &Path,
    date: &str,
    currency: &str,
    buy: &str,
    sell: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(date, currency, buy, sell)?;
    let mut values = rates(path)?;
    if values.iter().any(|r| r.0 == date && r.1 == currency) {
        return Err("exchange rate already exists".into());
    }
    values.push((date.into(), currency.into(), buy.into(), sell.into()));
    values.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    write_rates(out, values)
}

pub fn modificar(
    path: &Path,
    date: &str,
    currency: &str,
    buy: &str,
    sell: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate(date, currency, buy, sell)?;
    let mut values = rates(path)?;
    let rate = values
        .iter_mut()
        .find(|rate| rate.0 == date && rate.1 == currency)
        .ok_or("exchange rate not found")?;
    rate.2 = buy.to_owned();
    rate.3 = sell.to_owned();
    write_rates(out, values)
}

pub fn eliminar(
    path: &Path,
    date: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_key(date, currency)?;
    let mut values = rates(path)?;
    let old_len = values.len();
    values.retain(|rate| rate.0 != date || rate.1 != currency);
    if values.len() == old_len {
        return Err("exchange rate not found".into());
    }
    write_rates(out, values)
}
