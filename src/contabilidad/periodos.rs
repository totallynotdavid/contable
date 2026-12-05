use crate::vouchers::column;
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

pub fn validar_abierto(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let periods = leer(path)?;
    require_open(&periods, month)
}

pub fn validar_consolidado(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let periods = leer(path)?;
    if ultimo_cierre(&periods).is_some_and(|closed_through| month <= closed_through)
        || periods.get(month).is_some_and(|status| status == "P")
    {
        return Ok(());
    }
    Err(format!("accounting month {month} has not been consolidated").into())
}

pub fn validar_definitivo(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let periods = leer(path)?;
    if periods.get(month).is_some_and(|status| status == "D") {
        return Ok(());
    }
    Err(format!("accounting month {month} is not definitively consolidated").into())
}

pub fn ultimo_procesado(path: &Path) -> Result<String, Box<dyn Error>> {
    let periods = leer(path)?;
    periods
        .keys()
        .next_back()
        .cloned()
        .ok_or_else(|| "no accounting month has been consolidated".into())
}

pub fn consultar(path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let periods = leer(path)?;
    let status = if ultimo_cierre(&periods).is_some_and(|closed_through| month <= closed_through) {
        "D"
    } else if periods.get(month).is_some_and(|status| status == "P") {
        "P"
    } else {
        ""
    };
    let kind = match status {
        "P" => "PREVIO",
        "D" => "DEFINITIVO",
        _ => "",
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["month", "status", "date", "time", "user", "type"])?;
    writer.write_record([month, status, "", "", "", kind])?;
    writer.flush()?;
    Ok(())
}

fn require_open(periods: &BTreeMap<String, String>, month: &str) -> Result<(), Box<dyn Error>> {
    if let Some(closed_through) = ultimo_cierre(periods)
        && month <= closed_through
    {
        return Err(format!("accounting month {month} is closed").into());
    }
    Ok(())
}

pub fn registrar(
    path: &Path,
    month: &str,
    status: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(status, "P" | "D") {
        return Err("consolidation status must be P or D".into());
    }
    validar_mes(month)?;
    let mut periods = leer(path)?;
    require_open(&periods, month)?;
    if status == "D" {
        periods.retain(|period, _| period.as_str() > month);
    }
    periods.insert(month.to_owned(), status.to_owned());
    escribir(&periods, out)
}

pub fn reabrir(path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let mut periods = leer(path)?;
    let closed_through = ultimo_cierre(&periods).ok_or("no month is closed")?;
    if month > closed_through {
        return Err(format!("accounting month {month} is not closed").into());
    }
    let prior_month = mes_anterior(month)?.ok_or("cannot reopen before year 0001")?;
    periods.clear();
    periods.insert(prior_month, "D".to_owned());
    escribir(&periods, out)
}

fn leer(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(["month", "status"]) {
        return Err("consolidation CSV columns must be month,status".into());
    }
    let month = column(&headers, "month")?;
    let status = column(&headers, "status")?;
    let mut periods = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let period = row[month].to_owned();
        let state = row[status].to_owned();
        validar_mes(&period)?;
        if !matches!(state.as_str(), "P" | "D") {
            return Err(format!("invalid consolidation status for {period}").into());
        }
        if periods.insert(period.clone(), state).is_some() {
            return Err(format!("duplicate consolidation month {period}").into());
        }
    }
    if periods
        .values()
        .filter(|status| status.as_str() == "D")
        .count()
        > 1
    {
        return Err("consolidation CSV can contain only one definitive month".into());
    }
    if ultimo_cierre(&periods).is_some_and(|closed_through| {
        periods
            .iter()
            .any(|(month, status)| status == "P" && month.as_str() <= closed_through)
    }) {
        return Err("preview month must be later than the definitive month".into());
    }
    Ok(periods)
}

fn escribir(periods: &BTreeMap<String, String>, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["month", "status"])?;
    for (month, status) in periods {
        writer.write_record([month, status])?;
    }
    writer.flush()?;
    Ok(())
}

fn ultimo_cierre(periods: &BTreeMap<String, String>) -> Option<&str> {
    periods
        .iter()
        .filter(|(_, status)| status.as_str() == "D")
        .map(|(month, _)| month.as_str())
        .max()
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, byte)| i == 4 || byte.is_ascii_digit())
    {
        return Err("month must be YYYY-MM".into());
    }
    let year = month[..4].parse::<u16>()?;
    let number = month[5..7].parse::<u8>()?;
    if year == 0 || !(1..=12).contains(&number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

pub fn mes_anterior(month: &str) -> Result<Option<String>, Box<dyn Error>> {
    validar_mes(month)?;
    let year = month[..4].parse::<u16>()?;
    let number = month[5..7].parse::<u8>()?;
    if number == 1 {
        if year == 1 {
            return Ok(None);
        }
        let year = year - 1;
        return Ok(Some(format!("{year:04}-12")));
    }
    Ok(Some(format!("{year:04}-{:02}", number - 1)))
}
