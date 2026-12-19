use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::libro_mayor_bimoneda::{self, Selection},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 16] = [
    "record_type",
    "parity",
    "currency",
    "account_start",
    "account_end",
    "glosa",
    "print_extended_company",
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
    glosa: &str,
    print_extended_company: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if !matches!(glosa, "principal" | "movimientos") {
        return Err("glosa must be principal or movimientos".into());
    }
    if !matches!(print_extended_company, "S" | "N") {
        return Err("print-extended-company must be S or N".into());
    }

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
            print_date: "N",
            report_date: "-",
        },
        &mut ledger,
    )?;

    let (mut movements, openings) = read_movements(&ledger, currency)?;
    movements.sort_by(|left, right| {
        (&left.account, &left.subjournal, &left.voucher).cmp(&(
            &right.account,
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
        glosa,
        print_extended_company,
        out,
    )
}

fn read_movements(
    data: &[u8],
    currency: &str,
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
    let mut accounting_year: Option<String> = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("ledger row {} has the wrong number of columns", index + 2).into());
        }
        if &row[record_type] != "movement" {
            continue;
        }
        let date_value = row[date].trim();
        let year = date_value
            .get(..4)
            .filter(|year| year.bytes().all(|byte| byte.is_ascii_digit()))
            .ok_or_else(|| format!("ledger row {} has an invalid date", index + 2))?
            .to_owned();
        if accounting_year
            .as_deref()
            .is_some_and(|selected| selected != year)
        {
            return Err("CTMAYO02 input must contain one accounting year".into());
        }
        accounting_year = Some(year);
        if !libro_mayor_bimoneda::row_includes_currency(&row[row_currency], currency) {
            continue;
        }
        let account_code = row[account].trim().to_owned();
        let account_label = row[account_name].trim().to_owned();
        let debit_amount = cents(&row[debit])?;
        let credit_amount = cents(&row[credit])?;
        if row[subjournal].trim() == "00" {
            let opening = openings
                .entry(account_code)
                .or_insert_with(|| OpeningBalance {
                    account_name: account_label.clone(),
                    debit: 0,
                    credit: 0,
                });
            if opening.account_name != account_label {
                return Err(format!(
                    "account {} has conflicting names in opening entries",
                    row[account].trim()
                )
                .into());
            }
            opening.debit = opening
                .debit
                .checked_add(debit_amount)
                .ok_or("opening debit total overflow")?;
            opening.credit = opening
                .credit
                .checked_add(credit_amount)
                .ok_or("opening credit total overflow")?;
            continue;
        }
        movements.push(Movement {
            account: account_code,
            account_name: account_label,
            date: date_value.to_owned(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            memo: row[memo].to_owned(),
            debit: debit_amount,
            credit: credit_amount,
        });
    }
    Ok((movements, openings))
}

fn write_workpaper(
    movements: &[Movement],
    openings: &BTreeMap<String, OpeningBalance>,
    currency: &str,
    account_start: &str,
    account_end: &str,
    glosa: &str,
    print_extended_company: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        currency,
        account_start,
        account_end,
        glosa,
        print_extended_company,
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
        let account_name = match (opening, movement_name) {
            (Some(opening), Some(name)) if opening.account_name != name => {
                return Err(format!("account {account} has conflicting names").into());
            }
            (Some(opening), _) => opening.account_name.as_str(),
            (None, Some(name)) => name,
            (None, None) => continue,
        };
        account_names.insert(account.clone(), account_name.to_owned());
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
        if opening.is_some() {
            writer.write_record([
                "opening_balance",
                "partial",
                currency,
                account_start,
                account_end,
                glosa,
                print_extended_company,
                &account,
                account_name,
                "",
                "00",
                "",
                "Saldo inicial derivado de subdiario 00",
                &money(opening_debit),
                &money(opening_credit),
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
                account_start,
                account_end,
                glosa,
                print_extended_company,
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
            account_start,
            account_end,
            glosa,
            print_extended_company,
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
        account_start,
        account_end,
        glosa,
        print_extended_company,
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
