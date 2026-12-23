use crate::contabilidad::{
    anexos,
    importes::{cents, money},
};
use crate::vouchers::{column, deleted};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

pub const USAGE: &str = concat!(
    "contable ctgyp09 lineas ANEXOS.csv\n",
    "contable ctgyp09 movimientos CTCOST.csv YYYY-MM MN|US LINE_CODE mes|acumulado|ambos",
);

#[derive(Clone, Copy, Default)]
struct Totals {
    month_debit: i128,
    month_credit: i128,
    accumulated_debit: i128,
    accumulated_credit: i128,
}

#[derive(Clone, Copy)]
enum Columns {
    Month,
    Accumulated,
    Both,
}

impl Columns {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "mes" => Ok(Self::Month),
            "acumulado" => Ok(Self::Accumulated),
            "ambos" => Ok(Self::Both),
            _ => Err("columns must be mes, acumulado, or ambos".into()),
        }
    }

    fn contains_month(self) -> bool {
        matches!(self, Self::Month | Self::Both)
    }

    fn contains_accumulated(self) -> bool {
        matches!(self, Self::Accumulated | Self::Both)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Month => "mes",
            Self::Accumulated => "acumulado",
            Self::Both => "ambos",
        }
    }
}

pub fn run(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(2).and_then(|value| value.to_str()) {
        Some("lineas") if args.len() == 4 => {
            emitir_lineas(Path::new(&args[3]), std::io::stdout().lock())
        }
        Some("movimientos") if args.len() == 8 => emitir_movimientos(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

fn emitir_lineas(annexes_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let annexes = anexos::load_names(&fs::read(annexes_path)?, "L")?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["code", "name"])?;
    for (code, name) in annexes {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

fn emitir_movimientos(
    cost_path: &Path,
    month: &str,
    currency: &str,
    line_code: &str,
    columns: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = parse_ctgyp09_month(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if line_code.is_empty() || line_code.chars().count() > 6 {
        return Err("line code must contain 1 to 6 characters".into());
    }
    let columns = Columns::parse(columns)?;
    let totals = read_ctgyp09_costs(cost_path, period, currency, line_code)?;
    if totals.is_empty() {
        return Err("no CTCOST rows match the selected line and period".into());
    }
    write_ctgyp09_workpaper(out, month, currency, line_code, columns, &totals)
}

fn parse_ctgyp09_month(month: &str) -> Result<u32, Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM with month 01 through 12".into());
    }
    let year = month[..4].parse::<u32>()?;
    if year == 0 {
        return Err("month year must be greater than 0000".into());
    }
    Ok(year * 100 + month[5..].parse::<u32>()?)
}

fn read_ctgyp09_costs(
    path: &Path,
    selected_period: u32,
    currency: &str,
    selected_line: &str,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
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
    let selected_year = selected_period / 100;
    let selected_month = selected_period % 100;
    let mut totals = BTreeMap::<String, Totals>::new();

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

        let row_period = parse_ctgyp09_cost_period(record[period].trim(), row_number)?;
        let row_year = row_period / 100;
        let row_month = row_period % 100;
        if row_year != selected_year || row_month > selected_month {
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
        let account_totals = totals.entry(account_code.to_owned()).or_default();
        add_ctgyp09_amount(&mut account_totals.accumulated_debit, debit_amount, "debit")?;
        add_ctgyp09_amount(
            &mut account_totals.accumulated_credit,
            credit_amount,
            "credit",
        )?;
        if row_period == selected_period {
            add_ctgyp09_amount(
                &mut account_totals.month_debit,
                debit_amount,
                "monthly debit",
            )?;
            add_ctgyp09_amount(
                &mut account_totals.month_credit,
                credit_amount,
                "monthly credit",
            )?;
        }
    }
    Ok(totals)
}

fn parse_ctgyp09_cost_period(value: &str, row_number: usize) -> Result<u32, Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(format!("CTCOST row {row_number} has an invalid CT_FECPRO2 period").into());
    }
    let period = value.parse::<u32>()?;
    let month = period % 100;
    if !(1..=12).contains(&month) {
        return Err(format!("CTCOST row {row_number} has an invalid CT_FECPRO2 month").into());
    }
    Ok(period)
}

fn add_ctgyp09_amount(target: &mut i128, amount: i128, label: &str) -> Result<(), Box<dyn Error>> {
    *target = target
        .checked_add(amount)
        .ok_or_else(|| format!("CTGYP09 {label} total overflow"))?;
    Ok(())
}

fn write_ctgyp09_workpaper(
    out: impl Write,
    month: &str,
    currency: &str,
    line_code: &str,
    columns: Columns,
    totals: &BTreeMap<String, Totals>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "record_type",
        "parity",
        "month",
        "currency",
        "line_code",
        "account",
        "scope",
        "debit",
        "credit",
    ])?;
    writer.write_record([
        "meta",
        "partial",
        month,
        currency,
        line_code,
        "",
        columns.label(),
        "",
        "",
    ])?;

    let mut month_total = Totals::default();
    let mut accumulated_total = Totals::default();
    for (account, amount) in totals {
        add_ctgyp09_amount(
            &mut month_total.month_debit,
            amount.month_debit,
            "monthly debit",
        )?;
        add_ctgyp09_amount(
            &mut month_total.month_credit,
            amount.month_credit,
            "monthly credit",
        )?;
        add_ctgyp09_amount(
            &mut accumulated_total.accumulated_debit,
            amount.accumulated_debit,
            "accumulated debit",
        )?;
        add_ctgyp09_amount(
            &mut accumulated_total.accumulated_credit,
            amount.accumulated_credit,
            "accumulated credit",
        )?;
        if columns.contains_month() {
            writer.write_record([
                "detail",
                "partial",
                month,
                currency,
                line_code,
                account,
                "mes",
                &money(amount.month_debit),
                &money(amount.month_credit),
            ])?;
        }
        if columns.contains_accumulated() {
            writer.write_record([
                "detail",
                "partial",
                month,
                currency,
                line_code,
                account,
                "acumulado",
                &money(amount.accumulated_debit),
                &money(amount.accumulated_credit),
            ])?;
        }
    }
    if columns.contains_month() {
        writer.write_record([
            "total",
            "partial",
            month,
            currency,
            line_code,
            "",
            "mes",
            &money(month_total.month_debit),
            &money(month_total.month_credit),
        ])?;
    }
    if columns.contains_accumulated() {
        writer.write_record([
            "total",
            "partial",
            month,
            currency,
            line_code,
            "",
            "acumulado",
            &money(accumulated_total.accumulated_debit),
            &money(accumulated_total.accumulated_credit),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
