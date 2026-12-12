use std::{error::Error, io::Write, path::Path};
use time::{Date, Month};

const INPUT_COLUMNS: [&str; 17] = [
    "register_month",
    "subdia",
    "compro",
    "serdoc",
    "numdoc",
    "fecdoc",
    "ruc",
    "nombre",
    "usafec",
    "tipcam",
    "mnigv",
    "dimport",
    "rubro",
    "cuenta",
    "cencos",
    "dxglosa",
    "tipdoc",
];

const OUTPUT_COLUMNS: [&str; 21] = [
    "record_type",
    "parity",
    "month",
    "form_order",
    "constancia",
    "subdia",
    "compro",
    "serdoc",
    "numdoc",
    "fecdoc",
    "ruc",
    "nombre",
    "usafec_raw",
    "tipcam_raw",
    "mnigv_raw",
    "dimport_raw",
    "rubro",
    "cuenta",
    "cencos",
    "dxglosa",
    "tipdoc",
];

pub fn emitir(
    input_path: &Path,
    month: &str,
    form_order: &str,
    constancia: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;

    let mut reader = csv::Reader::from_path(input_path)?;
    let headers = reader.headers()?.clone();
    let mut positions = Vec::with_capacity(INPUT_COLUMNS.len());
    for name in INPUT_COLUMNS {
        let mut matches = headers
            .iter()
            .enumerate()
            .filter(|(_, header)| *header == name)
            .map(|(index, _)| index);
        let Some(index) = matches.next() else {
            return Err(format!("input is missing required column {name}").into());
        };
        if matches.next().is_some() {
            return Err(format!("input has duplicate column {name}").into());
        }
        positions.push(index);
    }

    let mut purchases = Vec::new();
    for (offset, record) in reader.records().enumerate() {
        let record = record?;
        let fields = positions
            .iter()
            .map(|&index| {
                record
                    .get(index)
                    .map(str::to_owned)
                    .ok_or_else(|| format!("row {} is missing a field", offset + 2))
            })
            .collect::<Result<Vec<_>, _>>()?;
        validar_mes_de_fila(&fields[0], offset + 2)?;
        if fields[0] == month {
            validar_fecha(&fields[5], offset + 2)?;
            purchases.push(fields);
        }
    }

    purchases.sort_by(|left, right| {
        (
            left[12].as_str(),
            left[5].as_str(),
            left[1].as_str(),
            left[2].as_str(),
        )
            .cmp(&(
                right[12].as_str(),
                right[5].as_str(),
                right[1].as_str(),
                right[2].as_str(),
            ))
    });

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_COLUMNS)?;
    let mut criteria = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        form_order.to_owned(),
        constancia.to_owned(),
    ];
    criteria.resize(OUTPUT_COLUMNS.len(), String::new());
    writer.write_record(criteria)?;

    for fields in purchases {
        let mut row = vec![
            "purchase".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            form_order.to_owned(),
            constancia.to_owned(),
        ];
        row.extend(fields.into_iter().skip(1));
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn validar_mes(value: &str) -> Result<(), Box<dyn Error>> {
    let parts = value.split('-').collect::<Vec<_>>();
    if parts.len() != 2
        || parts[0].len() != 4
        || !parts[0].bytes().all(|byte| byte.is_ascii_digit())
        || parts[0] == "0000"
        || parts[1].len() != 2
        || !parts[1].bytes().all(|byte| byte.is_ascii_digit())
        || parts[1]
            .parse::<u8>()
            .ok()
            .and_then(|number| Month::try_from(number).ok())
            .is_none()
    {
        return Err("month must be a valid YYYY-MM month".into());
    }
    Ok(())
}

fn validar_mes_de_fila(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    validar_mes(value).map_err(|_| format!("row {row}: register_month must be YYYY-MM").into())
}

fn validar_fecha(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    let parts = value.split('-').collect::<Vec<_>>();
    let valid = if parts.len() == 3
        && parts[0].len() == 4
        && parts[0].bytes().all(|byte| byte.is_ascii_digit())
        && parts[1].len() == 2
        && parts[1].bytes().all(|byte| byte.is_ascii_digit())
        && parts[2].len() == 2
        && parts[2].bytes().all(|byte| byte.is_ascii_digit())
    {
        match (
            parts[0].parse::<i32>(),
            parts[1].parse::<u8>(),
            parts[2].parse::<u8>(),
        ) {
            (Ok(year), Ok(month), Ok(day)) => {
                year > 0
                    && Month::try_from(month)
                        .ok()
                        .is_some_and(|month| Date::from_calendar_date(year, month, day).is_ok())
            }
            _ => false,
        }
    } else {
        false
    };
    if !valid {
        return Err(format!("row {row}: fecdoc must be a valid YYYY-MM-DD date").into());
    }
    Ok(())
}
