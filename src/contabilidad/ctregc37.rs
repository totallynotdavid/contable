use std::{error::Error, io::Write, path::Path};
use time::{Date, Month};

const INPUT_COLUMNS: [&str; 19] = [
    "dfeccom2",
    "dsubdia",
    "dcompro",
    "dcuenta",
    "dcodane",
    "dcodane2",
    "dnumdoc",
    "dtipdoc",
    "dcodmon",
    "dimport",
    "ctipcam",
    "dmnimport",
    "ddh",
    "dxglosa",
    "ch_cnomche",
    "ct_cnumcta",
    "ct_cdescta",
    "ct_cdescor",
    "ct_ccodmon",
];

const OUTPUT_COLUMNS: [&str; 23] = [
    "record_type",
    "parity",
    "month",
    "selected_account",
    "dfeccom2",
    "dsubdia",
    "dcompro",
    "dcuenta",
    "dcodane",
    "dcodane2",
    "dnumdoc",
    "dtipdoc",
    "dcodmon",
    "dimport_raw",
    "ctipcam_raw",
    "dmnimport_raw",
    "ddh",
    "dxglosa",
    "ch_cnomche",
    "ct_cnumcta",
    "ct_cdescta",
    "ct_cdescor",
    "ct_ccodmon",
];

pub fn emitir(
    input_path: &Path,
    month: &str,
    account: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let account = account.trim();
    if account.is_empty() || account.chars().count() > 8 {
        return Err("account must contain 1 to 8 characters".into());
    }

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

    let mut selected = Vec::new();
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
        validar_fecha(&fields[0], offset + 2)?;
        if fields[0].starts_with(month) && fields[3].trim() == account {
            selected.push(fields);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_COLUMNS)?;
    let mut criteria = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        account.to_owned(),
    ];
    criteria.resize(OUTPUT_COLUMNS.len(), String::new());
    writer.write_record(criteria)?;

    for fields in selected {
        let mut row = vec![
            "detail".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            account.to_owned(),
        ];
        row.extend(fields);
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
        return Err(format!("row {row}: dfeccom2 must be a valid YYYY-MM-DD date").into());
    }
    Ok(())
}
