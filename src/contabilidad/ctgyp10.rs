use crate::contabilidad::{
    anexos,
    importes::{cents, money},
};
use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

pub const USAGE: &str = concat!(
    "contable ctgyp10 lineas ANEXOS.csv\n",
    "contable ctgyp10 movimientos ANEXOS.csv CTCOST.csv ",
    "START_YYYYMM END_YYYYMM MN|US LINE_CODE",
);

#[derive(Clone, Copy, Default)]
struct Movement {
    debit: i128,
    credit: i128,
}

type AccountMovements = BTreeMap<String, Movement>;
type PeriodMovements = BTreeMap<String, AccountMovements>;

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(2).and_then(|value| value.to_str()) {
        Some("lineas") if args.len() == 4 => {
            emitir_lineas(Path::new(&args[3]), std::io::stdout().lock())
        }
        Some("movimientos") if args.len() == 9 => emitir_movimientos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

pub fn emitir_lineas(annexes_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let lines = anexos::load_names(&fs::read(annexes_path)?, "L")?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in lines {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

fn emitir_movimientos(
    annexes_path: &Path,
    cost_path: &Path,
    initial_period: &str,
    final_period: &str,
    currency: &str,
    line_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_rango(
        annexes_path,
        cost_path,
        initial_period,
        final_period,
        currency,
        line_code,
        out,
    )
}

pub(crate) fn emitir_rango(
    annexes_path: &Path,
    cost_path: &Path,
    initial_period: &str,
    final_period: &str,
    currency: &str,
    line_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let periods = period_range(initial_period, final_period)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if line_code.is_empty() || line_code.chars().count() > 6 {
        return Err("line code must contain 1 to 6 characters".into());
    }
    let lines = anexos::load_names(&fs::read(annexes_path)?, "L")?;
    if !lines.contains_key(line_code) {
        return Err(
            format!("line code {line_code} is not present in the type-L annex catalog").into(),
        );
    }

    let movements = read_costs(cost_path, &periods, currency, line_code)?;
    if movements.is_empty() {
        return Err("no CTCOST rows match the selected line and period range".into());
    }
    write_workpaper(
        out,
        initial_period,
        final_period,
        currency,
        line_code,
        &periods,
        &movements,
    )
}

fn period_range(initial: &str, final_period: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let (initial_year, initial_month) = split_period(initial)?;
    let (final_year, final_month) = split_period(final_period)?;
    if initial_year != final_year {
        return Err("initial and final periods must be in the same year".into());
    }
    if initial_month > final_month {
        return Err("initial period must be on or before final period".into());
    }
    Ok((initial_month..=final_month)
        .map(|month| format!("{initial_year}{month:02}"))
        .collect())
}

fn split_period(period: &str) -> Result<(&str, u8), Box<dyn Error>> {
    let bytes = period.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err("periods must use YYYYMM".into());
    }
    let month = period[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be between 01 and 12".into());
    }
    if period[..4].parse::<u16>()? == 0 {
        return Err("period year must be greater than 0000".into());
    }
    Ok((&period[..4], month))
}

fn read_costs(
    path: &Path,
    periods: &[String],
    currency: &str,
    selected_line: &str,
) -> Result<PeriodMovements, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let period = column(&headers, "CT_FECPRO2")?;
    let account = column(&headers, "CT_CUENTA")?;
    let line = column(&headers, "CT_CENCOS")?;
    let (debit_name, credit_name) = match currency {
        "MN" => ("CT_MNDEBE", "CT_MNHABER"),
        "US" => ("CT_USDEBE", "CT_USHABER"),
        _ => unreachable!("currency was validated"),
    };
    let debit = column(&headers, debit_name)?;
    let credit = column(&headers, credit_name)?;
    let deleted_index = headers.iter().position(|header| header == "_deleted");
    let selected_periods = periods
        .iter()
        .map(String::as_str)
        .collect::<std::collections::HashSet<_>>();
    let mut movements = PeriodMovements::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("CTCOST row {row_number} has the wrong number of columns").into());
        }
        if let Some(deleted_index) = deleted_index
            && deleted(record.get(deleted_index).unwrap_or_default())
                .map_err(|error| format!("CTCOST row {row_number}: {error}"))?
        {
            continue;
        }
        if record[line].trim() != selected_line {
            continue;
        }
        let row_period = record[period].trim();
        parse_period(row_period, row_number)?;
        if !selected_periods.contains(row_period) {
            continue;
        }
        let account_code = record[account].trim();
        if account_code.is_empty() {
            return Err(format!("CTCOST row {row_number} has an empty account code").into());
        }
        let debit_amount = cents(record[debit].trim()).map_err(|error| {
            format!("CTCOST row {row_number} has invalid {debit_name}: {error}")
        })?;
        let credit_amount = cents(record[credit].trim()).map_err(|error| {
            format!("CTCOST row {row_number} has invalid {credit_name}: {error}")
        })?;
        let account_movement = movements
            .entry(row_period.to_owned())
            .or_default()
            .entry(account_code.to_owned())
            .or_default();
        account_movement.debit = account_movement
            .debit
            .checked_add(debit_amount)
            .ok_or_else(|| {
                format!("line report debit total overflow at CTCOST row {row_number}")
            })?;
        account_movement.credit = account_movement
            .credit
            .checked_add(credit_amount)
            .ok_or_else(|| {
                format!("line report credit total overflow at CTCOST row {row_number}")
            })?;
    }
    Ok(movements)
}

fn parse_period(value: &str, row_number: usize) -> Result<(), Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(format!("CTCOST row {row_number} has an invalid CT_FECPRO2 period").into());
    }
    let month = value[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) || value[..4].parse::<u16>()? == 0 {
        return Err(format!("CTCOST row {row_number} has an invalid CT_FECPRO2 period").into());
    }
    Ok(())
}

fn write_workpaper(
    out: impl Write,
    initial_period: &str,
    final_period: &str,
    currency: &str,
    line_code: &str,
    periods: &[String],
    movements: &PeriodMovements,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "record_type",
        "parity",
        "initial_period",
        "final_period",
        "currency",
        "line_code",
        "period",
        "account",
        "debit",
        "credit",
    ])?;
    writer.write_record([
        "meta",
        "partial",
        initial_period,
        final_period,
        currency,
        line_code,
        "",
        "",
        "",
        "",
    ])?;

    for period in periods {
        let accounts = movements.get(period).cloned().unwrap_or_default();
        let mut total = Movement::default();
        for (account, movement) in accounts {
            total.debit = total
                .debit
                .checked_add(movement.debit)
                .ok_or("line report monthly debit total overflow")?;
            total.credit = total
                .credit
                .checked_add(movement.credit)
                .ok_or("line report monthly credit total overflow")?;
            writer.write_record([
                "detail",
                "partial",
                initial_period,
                final_period,
                currency,
                line_code,
                period,
                &account,
                &money(movement.debit),
                &money(movement.credit),
            ])?;
        }
        writer.write_record([
            "total",
            "partial",
            initial_period,
            final_period,
            currency,
            line_code,
            period,
            "",
            &money(total.debit),
            &money(total.credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
