use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::libro_mayor_bimoneda::{self, Selection},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "currency",
    "period_start",
    "period_end",
    "account_start",
    "account_end",
    "glosa",
    "print_date",
    "report_date",
    "account",
    "account_name",
    "date",
    "subjournal",
    "voucher",
    "memo",
    "debit",
    "credit",
];

struct Movement {
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    memo: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: Option<&Path>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    currency: &str,
    account_start: &str,
    account_end: &str,
    period_start: &str,
    period_end: &str,
    glosa: &str,
    print_date: &str,
    report_date: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(
        currency,
        account_start,
        account_end,
        period_start,
        period_end,
        glosa,
        print_date,
        report_date,
    )?;

    let mut ledger = Vec::new();
    libro_mayor_bimoneda::emitir(
        journal,
        accounts,
        states,
        cost_centers,
        annexes,
        document_types,
        Selection {
            account_start,
            account_end,
            glosa,
            print_date,
            report_date,
        },
        &mut ledger,
    )?;

    let movements = read_movements(&ledger, currency, period_start, period_end)?;
    write_workpaper(
        &movements,
        currency,
        account_start,
        account_end,
        period_start,
        period_end,
        glosa,
        print_date,
        report_date,
        out,
    )
}

fn validate_selection(
    currency: &str,
    account_start: &str,
    account_end: &str,
    period_start: &str,
    period_end: &str,
    glosa: &str,
    print_date: &str,
    report_date: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if !valid_month(period_start) || !valid_month(period_end) || period_start > period_end {
        return Err("period range must be ordered YYYY-MM months".into());
    }
    if !matches!(glosa, "principal" | "movimientos") {
        return Err("glosa must be principal or movimientos".into());
    }
    match print_date {
        "S" if crate::contabilidad::comprobantes::valid_date(report_date) => Ok(()),
        "S" => Err("report date must be YYYY-MM-DD when print-date is S".into()),
        "N" if report_date == "-" => Ok(()),
        "N" => Err("report date must be - when print-date is N".into()),
        _ => Err("print-date must be S or N".into()),
    }
}

fn valid_month(value: &str) -> bool {
    let Some((year, month)) = value.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && month.len() == 2
        && month
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

fn read_movements(
    data: &[u8],
    currency: &str,
    period_start: &str,
    period_end: &str,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let row_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "account_name")?;
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let memo = column(&headers, "memo")?;
    let debit = column(
        &headers,
        if currency == "MN" {
            "mn_debit"
        } else {
            "us_debit"
        },
    )?;
    let credit = column(
        &headers,
        if currency == "MN" {
            "mn_credit"
        } else {
            "us_credit"
        },
    )?;

    let mut movements = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("ledger row {} has the wrong number of columns", index + 2).into());
        }
        if &row[record_type] != "movement" || row[row_currency].trim() != currency {
            continue;
        }

        let date_value = row[date].trim();
        if !crate::contabilidad::comprobantes::valid_date(date_value) {
            return Err(format!("ledger row {} has an invalid date", index + 2).into());
        }
        let month = &date_value[..7];
        if month < period_start || month > period_end {
            continue;
        }
        movements.push(Movement {
            account: row[account].trim().to_owned(),
            account_name: row[account_name].trim().to_owned(),
            date: date_value.to_owned(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            memo: row[memo].to_owned(),
            debit: cents(&row[debit])?,
            credit: cents(&row[credit])?,
        });
    }
    Ok(movements)
}

#[allow(clippy::too_many_arguments)]
fn write_workpaper(
    movements: &[Movement],
    currency: &str,
    account_start: &str,
    account_end: &str,
    period_start: &str,
    period_end: &str,
    glosa: &str,
    print_date: &str,
    report_date: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = currency.to_owned();
    criteria[3] = period_start.to_owned();
    criteria[4] = period_end.to_owned();
    criteria[5] = account_start.to_owned();
    criteria[6] = account_end.to_owned();
    criteria[7] = glosa.to_owned();
    criteria[8] = print_date.to_owned();
    criteria[9] = report_date.to_owned();
    writer.write_record(&criteria)?;

    let mut account_totals = BTreeMap::<String, Totals>::new();
    let mut account_names = BTreeMap::<String, String>::new();
    for movement in movements {
        if let Some(previous_name) = account_names.get(&movement.account) {
            if previous_name != &movement.account_name {
                return Err(format!("account {} has conflicting names", movement.account).into());
            }
        } else {
            account_names.insert(movement.account.clone(), movement.account_name.clone());
        }
        let totals = account_totals.entry(movement.account.clone()).or_default();
        totals.debit = totals
            .debit
            .checked_add(movement.debit)
            .ok_or("account debit total overflow")?;
        totals.credit = totals
            .credit
            .checked_add(movement.credit)
            .ok_or("account credit total overflow")?;

        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = "movement".to_owned();
        row[1] = "partial".to_owned();
        row[2] = currency.to_owned();
        row[3] = period_start.to_owned();
        row[4] = period_end.to_owned();
        row[5] = account_start.to_owned();
        row[6] = account_end.to_owned();
        row[7] = glosa.to_owned();
        row[8] = print_date.to_owned();
        row[9] = report_date.to_owned();
        row[10] = movement.account.clone();
        row[11] = movement.account_name.clone();
        row[12] = movement.date.clone();
        row[13] = movement.subjournal.clone();
        row[14] = movement.voucher.clone();
        row[15] = movement.memo.clone();
        row[16] = money(movement.debit);
        row[17] = money(movement.credit);
        writer.write_record(row)?;
    }

    let mut general = Totals::default();
    for (account, totals) in account_totals {
        general.debit = general
            .debit
            .checked_add(totals.debit)
            .ok_or("general debit total overflow")?;
        general.credit = general
            .credit
            .checked_add(totals.credit)
            .ok_or("general credit total overflow")?;
        write_total(
            &mut writer,
            "account_total",
            &account,
            &account_names[&account],
            &totals,
            &criteria,
        )?;
    }
    write_total(
        &mut writer,
        "general_total",
        "",
        "TOTAL GENERAL",
        &general,
        &criteria,
    )?;
    writer.flush()?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<impl Write>,
    record_type: &str,
    account: &str,
    account_name: &str,
    totals: &Totals,
    criteria: &[String],
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2..10].clone_from_slice(&criteria[2..10]);
    row[10] = account.to_owned();
    row[11] = account_name.to_owned();
    row[16] = money(totals.debit);
    row[17] = money(totals.credit);
    writer.write_record(row)?;
    Ok(())
}
