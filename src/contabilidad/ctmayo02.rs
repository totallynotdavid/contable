use crate::{
    contabilidad::libro_mayor_bimoneda::{self, Selection},
    vouchers::{cents, column, money},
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

    let mut movements = read_movements(&ledger, currency)?;
    movements.sort_by(|left, right| {
        (&left.account, &left.subjournal, &left.voucher).cmp(&(
            &right.account,
            &right.subjournal,
            &right.voucher,
        ))
    });
    write_workpaper(
        &movements,
        currency,
        account_start,
        account_end,
        glosa,
        print_extended_company,
        out,
    )
}

fn read_movements(data: &[u8], currency: &str) -> Result<Vec<Movement>, Box<dyn Error>> {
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
        if &row[record_type] != "movement"
            || row[row_currency].trim() != currency
            || row[subjournal].trim() == "00"
        {
            continue;
        }
        movements.push(Movement {
            account: row[account].trim().to_owned(),
            account_name: row[account_name].trim().to_owned(),
            date: row[date].trim().to_owned(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            memo: row[memo].to_owned(),
            debit: cents(&row[debit])?,
            credit: cents(&row[credit])?,
        });
    }
    Ok(movements)
}

fn write_workpaper(
    movements: &[Movement],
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

    let mut totals = BTreeMap::<String, Totals>::new();
    let mut balances = BTreeMap::<String, i128>::new();
    let mut account_names = BTreeMap::<String, String>::new();
    for movement in movements {
        account_names
            .entry(movement.account.clone())
            .or_insert_with(|| movement.account_name.clone());
        let total = totals.entry(movement.account.clone()).or_default();
        total.debit = total
            .debit
            .checked_add(movement.debit)
            .ok_or("account debit total overflow")?;
        total.credit = total
            .credit
            .checked_add(movement.credit)
            .ok_or("account credit total overflow")?;
        total.balance = total
            .balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("account balance overflow")?;
        let balance = balances.entry(movement.account.clone()).or_default();
        *balance = balance
            .checked_add(movement.debit)
            .and_then(|value| value.checked_sub(movement.credit))
            .ok_or("running balance overflow")?;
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
            &money(*balance),
        ])?;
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
