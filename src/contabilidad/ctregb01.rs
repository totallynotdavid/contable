use crate::{
    contabilidad::{comprobantes, consolidacion},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};
use time::OffsetDateTime;

const HEADERS: [&str; 19] = [
    "record_type",
    "month",
    "currency",
    "account",
    "account_name",
    "glosa_mode",
    "print_date",
    "report_date",
    "date",
    "subjournal",
    "voucher",
    "glosa",
    "principal_glosa",
    "movement_glosa",
    "debit",
    "credit",
    "opening_balance",
    "running_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account: &'a str,
    pub currency: &'a str,
    pub glosa_mode: &'a str,
    pub print_date: &'a str,
}

#[derive(Clone, Copy)]
enum GlosaMode {
    Principal,
    Movement,
    Both,
}

impl GlosaMode {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            "ambas" => Ok(Self::Both),
            _ => Err("glosa must be principal, movimientos, or ambas".into()),
        }
    }
}

struct Movement {
    source_row: usize,
    date: String,
    subjournal: String,
    voucher: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let glosa_mode = GlosaMode::parse(selection.glosa_mode)?;
    let cutoff = month_end(selection.month)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states, journal, accounts, &cutoff, None, None, None,
    )?;

    let account_names = load_account_names(&fs::read(accounts)?)?;
    let account_name = account_names
        .get(selection.account)
        .ok_or_else(|| format!("unknown account {}", selection.account))?;
    if !selection.account.starts_with("10") {
        return Err("Libro Caja requires a class-10 cash account".into());
    }
    let principal_glosas = load_principal_glosas(&fs::read(states)?)?;
    let mut opening_balance = 0_i128;
    let mut has_movement = false;
    let mut movements = Vec::new();
    select_movements(
        &fs::read(journal)?,
        selection,
        &principal_glosas,
        &mut opening_balance,
        &mut has_movement,
        &mut movements,
    )?;
    if !has_movement {
        return Err("cash account has no balance movement through selected month".into());
    }
    movements.sort_by(|left, right| {
        (&left.date, &left.subjournal, &left.voucher, left.source_row).cmp(&(
            &right.date,
            &right.subjournal,
            &right.voucher,
            right.source_row,
        ))
    });

    let report_date = if selection.print_date == "S" {
        OffsetDateTime::now_utc().date().to_string()
    } else {
        String::new()
    };
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    write_criteria(&mut writer, selection, &report_date)?;
    let mut opening = row("opening_balance", selection, &report_date);
    opening[3] = selection.account.to_owned();
    opening[4] = account_name.clone();
    opening[16] = money(opening_balance);
    opening[17] = money(opening_balance);
    writer.write_record(opening)?;

    let mut debit_total = 0_i128;
    let mut credit_total = 0_i128;
    let mut running_balance = opening_balance;
    for movement in &movements {
        debit_total = debit_total
            .checked_add(movement.debit)
            .ok_or("debit total overflow")?;
        credit_total = credit_total
            .checked_add(movement.credit)
            .ok_or("credit total overflow")?;
        running_balance = running_balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("running balance overflow")?;
        let mut output = row("movement", selection, &report_date);
        output[3] = selection.account.to_owned();
        output[4] = account_name.clone();
        output[8] = movement.date.clone();
        output[9] = movement.subjournal.clone();
        output[10] = movement.voucher.clone();
        output[11] = display_glosa(glosa_mode, movement);
        output[12] = movement.principal_glosa.clone();
        output[13] = movement.movement_glosa.clone();
        output[14] = money(movement.debit);
        output[15] = money(movement.credit);
        output[17] = money(running_balance);
        writer.write_record(output)?;
    }

    let mut total = row("account_total", selection, &report_date);
    total[3] = selection.account.to_owned();
    total[4] = account_name.clone();
    total[14] = money(debit_total);
    total[15] = money(credit_total);
    total[16] = money(opening_balance);
    total[17] = money(running_balance);
    writer.write_record(total)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{}-01", selection.month)) {
        return Err("month must be YYYY-MM".into());
    }
    if selection.account.is_empty()
        || selection.account.len() > 8
        || !selection.account.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("account must be a one-to-eight-digit code".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.print_date, "S" | "N") {
        return Err("print-date must be S or N".into());
    }
    Ok(())
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    let year = month[..4].parse::<u32>()?;
    let month_number = month[5..].parse::<u32>()?;
    let last_day = match month_number {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        _ => return Err("month must be YYYY-MM".into()),
    };
    Ok(format!("{month}-{last_day:02}"))
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

type VoucherKey = (String, String, String);

fn load_principal_glosas(data: &[u8]) -> Result<HashMap<VoucherKey, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let Some(description) = optional_column(&headers, "description")? else {
        return Ok(HashMap::new());
    };
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        descriptions.insert(
            (
                row[date].to_owned(),
                row[subjournal].trim().to_owned(),
                row[voucher].trim().to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn select_movements(
    data: &[u8],
    selection: Selection<'_>,
    principal_glosas: &HashMap<VoucherKey, String>,
    opening_balance: &mut i128,
    has_movement: &mut bool,
    movements: &mut Vec<Movement>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let movement_glosa = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let movement_date = &row[date];
        if !comprobantes::valid_date(movement_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if row.get(currency) != Some(selection.currency)
            || row.get(account).map(str::trim) != Some(selection.account)
        {
            continue;
        }
        let movement_month = movement_date
            .get(..7)
            .ok_or_else(|| format!("row {row_number}: voucher date must be YYYY-MM-DD"))?;
        if movement_month > selection.month {
            continue;
        }
        *has_movement = true;
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        if movement_month < selection.month {
            *opening_balance = opening_balance
                .checked_add(debit)
                .and_then(|balance| balance.checked_sub(credit))
                .ok_or("opening balance overflow")?;
            continue;
        }
        let voucher_key = (
            movement_date.to_owned(),
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        movements.push(Movement {
            source_row: row_number,
            date: movement_date.to_owned(),
            subjournal: voucher_key.1.clone(),
            voucher: voucher_key.2.clone(),
            principal_glosa: principal_glosas
                .get(&voucher_key)
                .cloned()
                .unwrap_or_default(),
            movement_glosa: movement_glosa
                .and_then(|column| row.get(column))
                .unwrap_or_default()
                .to_owned(),
            debit,
            credit,
        });
    }
    Ok(())
}

fn display_glosa(mode: GlosaMode, movement: &Movement) -> String {
    match mode {
        GlosaMode::Principal => movement.principal_glosa.clone(),
        GlosaMode::Movement => movement.movement_glosa.clone(),
        GlosaMode::Both if movement.principal_glosa.is_empty() => movement.movement_glosa.clone(),
        GlosaMode::Both if movement.movement_glosa.is_empty() => movement.principal_glosa.clone(),
        GlosaMode::Both => format!("{} — {}", movement.principal_glosa, movement.movement_glosa),
    }
}

fn write_criteria(
    writer: &mut csv::Writer<Vec<u8>>,
    selection: Selection<'_>,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    let output = row("criteria", selection, report_date);
    writer.write_record(output)?;
    Ok(())
}

fn row(record_type: &str, selection: Selection<'_>, report_date: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = selection.month.to_owned();
    row[2] = selection.currency.to_owned();
    row[3] = selection.account.to_owned();
    row[5] = selection.glosa_mode.to_owned();
    row[6] = selection.print_date.to_owned();
    row[7] = report_date.to_owned();
    row[18] = "partial".to_owned();
    row
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let column = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate CSV column {name}").into());
    }
    Ok(column)
}
