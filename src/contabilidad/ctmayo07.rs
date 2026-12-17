use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::libro_mayor_bimoneda::{self, Selection},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 19] = [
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
    "balance",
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

struct OpeningBalance {
    account_name: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
    balance: i128,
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

    let (mut movements, openings) = read_movements(&ledger, currency, period_start, period_end)?;
    movements.sort_by(|left, right| {
        (&left.account, &left.date, &left.subjournal, &left.voucher).cmp(&(
            &right.account,
            &right.date,
            &right.subjournal,
            &right.voucher,
        ))
    });
    write_workpaper(
        &movements,
        &openings,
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
) -> Result<(Vec<Movement>, BTreeMap<String, OpeningBalance>), Box<dyn Error>> {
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
    let mut openings = BTreeMap::<String, OpeningBalance>::new();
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
        if month < period_start {
            let account_code = row[account].trim().to_owned();
            let account_label = row[account_name].trim().to_owned();
            let opening = openings
                .entry(account_code.clone())
                .or_insert_with(|| OpeningBalance {
                    account_name: account_label.clone(),
                    debit: 0,
                    credit: 0,
                });
            if opening.account_name != account_label {
                return Err(format!(
                    "account {account_code} has conflicting names in opening entries"
                )
                .into());
            }
            opening.debit = opening
                .debit
                .checked_add(cents(&row[debit])?)
                .ok_or("opening debit total overflow")?;
            opening.credit = opening
                .credit
                .checked_add(cents(&row[credit])?)
                .ok_or("opening credit total overflow")?;
        } else if month <= period_end {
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
    }
    Ok((movements, openings))
}

#[allow(clippy::too_many_arguments)]
fn write_workpaper(
    movements: &[Movement],
    openings: &BTreeMap<String, OpeningBalance>,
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
    writer.write_record([
        "criteria",
        "partial",
        currency,
        period_start,
        period_end,
        account_start,
        account_end,
        glosa,
        print_date,
        report_date,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    let mut grouped = BTreeMap::<String, Vec<&Movement>>::new();
    for movement in movements {
        grouped
            .entry(movement.account.clone())
            .or_default()
            .push(movement);
    }
    for account in openings.keys() {
        grouped.entry(account.clone()).or_default();
    }

    let mut totals = BTreeMap::<String, Totals>::new();
    let mut account_names = BTreeMap::<String, String>::new();
    for (account, account_movements) in grouped {
        let opening = openings.get(&account);
        let movement_name = account_movements
            .first()
            .map(|movement| movement.account_name.as_str());
        if account_movements
            .iter()
            .any(|movement| Some(movement.account_name.as_str()) != movement_name)
        {
            return Err(format!("account {account} has conflicting names").into());
        }
        let account_label = match (opening, movement_name) {
            (Some(opening), Some(name)) if opening.account_name != name => {
                return Err(format!("account {account} has conflicting names").into());
            }
            (Some(opening), _) => opening.account_name.as_str(),
            (None, Some(name)) => name,
            (None, None) => continue,
        };
        account_names.insert(account.clone(), account_label.to_owned());
        let opening_debit = opening.map_or(0, |opening| opening.debit);
        let opening_credit = opening.map_or(0, |opening| opening.credit);
        let opening_balance = opening_debit
            .checked_sub(opening_credit)
            .ok_or("opening balance overflow")?;
        let mut total = Totals {
            debit: opening_debit,
            credit: opening_credit,
            balance: opening_balance,
        };
        let mut balance = opening_balance;
        if let Some(opening) = opening {
            writer.write_record([
                "opening_balance",
                "partial",
                currency,
                period_start,
                period_end,
                account_start,
                account_end,
                glosa,
                print_date,
                report_date,
                &account,
                &account_label.to_owned(),
                "",
                "00",
                "",
                "Saldo de movimientos anteriores al periodo seleccionado",
                &money(opening.debit),
                &money(opening.credit),
                &money(opening_balance),
            ])?;
        }
        for movement in account_movements {
            total.debit = total
                .debit
                .checked_add(movement.debit)
                .ok_or("account debit total overflow")?;
            total.credit = total
                .credit
                .checked_add(movement.credit)
                .ok_or("account credit total overflow")?;
            balance = balance
                .checked_add(movement.debit)
                .and_then(|value| value.checked_sub(movement.credit))
                .ok_or("running balance overflow")?;
            total.balance = balance;
            writer.write_record([
                "movement",
                "partial",
                currency,
                period_start,
                period_end,
                account_start,
                account_end,
                glosa,
                print_date,
                report_date,
                &movement.account,
                &movement.account_name,
                &movement.date,
                &movement.subjournal,
                &movement.voucher,
                &movement.memo,
                &money(movement.debit),
                &money(movement.credit),
                &money(balance),
            ])?;
        }
        totals.insert(account, total);
    }

    let mut general = Totals::default();
    for (account, total) in &totals {
        general.debit = general
            .debit
            .checked_add(total.debit)
            .ok_or("general debit total overflow")?;
        general.credit = general
            .credit
            .checked_add(total.credit)
            .ok_or("general credit total overflow")?;
        general.balance = general
            .balance
            .checked_add(total.balance)
            .ok_or("general balance overflow")?;
        writer.write_record([
            "account_total",
            "partial",
            currency,
            period_start,
            period_end,
            account_start,
            account_end,
            glosa,
            print_date,
            report_date,
            account,
            &account_names[account],
            "",
            "",
            "",
            "",
            &money(total.debit),
            &money(total.credit),
            &money(total.balance),
        ])?;
    }
    writer.write_record([
        "general_total",
        "partial",
        currency,
        period_start,
        period_end,
        account_start,
        account_end,
        glosa,
        print_date,
        report_date,
        "",
        "TOTAL GENERAL",
        "",
        "",
        "",
        "",
        &money(general.debit),
        &money(general.credit),
        &money(general.balance),
    ])?;
    writer.flush()?;
    Ok(())
}
