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
    "principal_glosa",
    "movement_glosa",
    "debit",
    "credit",
    "balance",
];

#[derive(Clone)]
struct Entry {
    account: String,
    account_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
    balance: i128,
}

#[derive(Clone, Copy)]
enum Glosa {
    Principal,
    Movement,
    Both,
}

impl Glosa {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            "ambas" => Ok(Self::Both),
            _ => Err("glosa must be principal, movimientos, or ambas".into()),
        }
    }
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
    print_date: &str,
    report_date: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if print_date == "S" && !crate::contabilidad::comprobantes::valid_date(report_date) {
        return Err("report date must be YYYY-MM-DD when print-date is S".into());
    }
    if print_date == "N" && report_date != "-" {
        return Err("report date must be - when print-date is N".into());
    }
    if !matches!(print_date, "S" | "N") {
        return Err("print-date must be S or N".into());
    }
    let glosa = Glosa::parse(glosa)?;
    let principal = if matches!(glosa, Glosa::Principal | Glosa::Both) {
        Some(read_entries(
            &run_ledger(
                journal,
                accounts,
                states,
                cost_centers,
                annexes,
                document_types,
                Selection {
                    account_start,
                    account_end,
                    glosa: "principal",
                    print_date,
                    report_date,
                },
            )?,
            currency,
            "principal",
        )?)
    } else {
        None
    };
    let movement = if matches!(glosa, Glosa::Movement | Glosa::Both) {
        Some(read_entries(
            &run_ledger(
                journal,
                accounts,
                states,
                cost_centers,
                annexes,
                document_types,
                Selection {
                    account_start,
                    account_end,
                    glosa: "movimientos",
                    print_date,
                    report_date,
                },
            )?,
            currency,
            "movimientos",
        )?)
    } else {
        None
    };
    let entries = match (principal, movement) {
        (Some(entries), None) => entries,
        (None, Some(entries)) => entries,
        (Some(principal), Some(movement)) => combine_glosas(principal, movement)?,
        (None, None) => return Err("glosa selection is empty".into()),
    };
    write_workpaper(
        &entries,
        currency,
        account_start,
        account_end,
        glosa,
        print_date,
        report_date,
        out,
    )
}

fn run_ledger(
    journal: &Path,
    accounts: &Path,
    states: Option<&Path>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    libro_mayor_bimoneda::emitir(
        journal,
        accounts,
        states,
        cost_centers,
        annexes,
        document_types,
        selection,
        &mut bytes,
    )?;
    Ok(bytes)
}

fn read_entries(data: &[u8], currency: &str, glosa: &str) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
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
    let row_currency = column(&headers, "currency")?;
    let mut entries = Vec::new();
    for row in reader.records() {
        let row = row?;
        if &row[record_type] != "movement"
            || !libro_mayor_bimoneda::row_includes_currency(&row[row_currency], currency)
        {
            continue;
        }
        entries.push(Entry {
            account: row[account].trim().to_owned(),
            account_name: row[account_name].trim().to_owned(),
            date: row[date].trim().to_owned(),
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            principal_glosa: if glosa == "principal" {
                row[memo].to_owned()
            } else {
                String::new()
            },
            movement_glosa: if glosa == "movimientos" {
                row[memo].to_owned()
            } else {
                String::new()
            },
            debit: cents(&row[debit])?,
            credit: cents(&row[credit])?,
        });
    }
    Ok(entries)
}

fn combine_glosas(
    mut principal: Vec<Entry>,
    movement: Vec<Entry>,
) -> Result<Vec<Entry>, Box<dyn Error>> {
    if principal.len() != movement.len() {
        return Err("principal and movement glosa rows do not align".into());
    }
    for (principal, movement) in principal.iter_mut().zip(movement) {
        if principal.account != movement.account
            || principal.account_name != movement.account_name
            || principal.date != movement.date
            || principal.subjournal != movement.subjournal
            || principal.voucher != movement.voucher
            || principal.debit != movement.debit
            || principal.credit != movement.credit
        {
            return Err("principal and movement glosa rows do not align".into());
        }
        principal.movement_glosa = movement.movement_glosa;
    }
    Ok(principal)
}

fn write_workpaper(
    entries: &[Entry],
    currency: &str,
    account_start: &str,
    account_end: &str,
    glosa: Glosa,
    print_date: &str,
    report_date: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let glosa_name = match glosa {
        Glosa::Principal => "principal",
        Glosa::Movement => "movimientos",
        Glosa::Both => "ambas",
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        currency,
        account_start,
        account_end,
        glosa_name,
        print_date,
        if print_date == "S" { report_date } else { "" },
        "",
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

    let mut balances = BTreeMap::<String, i128>::new();
    let mut totals = BTreeMap::<String, Totals>::new();
    let mut account_names = BTreeMap::<String, String>::new();
    for entry in entries {
        account_names
            .entry(entry.account.clone())
            .or_insert_with(|| entry.account_name.clone());
        let balance = balances.entry(entry.account.clone()).or_default();
        *balance = balance
            .checked_add(entry.debit)
            .and_then(|value| value.checked_sub(entry.credit))
            .ok_or("running balance overflow")?;
        let total = totals.entry(entry.account.clone()).or_default();
        total.debit = total
            .debit
            .checked_add(entry.debit)
            .ok_or("account debit total overflow")?;
        total.credit = total
            .credit
            .checked_add(entry.credit)
            .ok_or("account credit total overflow")?;
        total.balance = total
            .balance
            .checked_add(entry.debit)
            .and_then(|value| value.checked_sub(entry.credit))
            .ok_or("account balance overflow")?;
        writer.write_record([
            "movement",
            "partial",
            currency,
            account_start,
            account_end,
            glosa_name,
            print_date,
            "",
            &entry.account,
            &entry.account_name,
            &entry.date,
            &entry.subjournal,
            &entry.voucher,
            &entry.principal_glosa,
            &entry.movement_glosa,
            &money(entry.debit),
            &money(entry.credit),
            &money(*balance),
        ])?;
    }
    let mut general = Totals::default();
    for (account, total) in &totals {
        writer.write_record([
            "account_total",
            "partial",
            currency,
            account_start,
            account_end,
            glosa_name,
            print_date,
            "",
            account,
            &account_names[account],
            "",
            "",
            "",
            "",
            "",
            &money(total.debit),
            &money(total.credit),
            &money(total.balance),
        ])?;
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
    }
    writer.write_record([
        "general_total",
        "partial",
        currency,
        account_start,
        account_end,
        glosa_name,
        print_date,
        "",
        "",
        "TOTAL GENERAL",
        "",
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
