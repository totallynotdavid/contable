use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{libro_mayor_bimoneda, plan_de_cuentas},
    vouchers::column,
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "currency",
    "month",
    "account_start",
    "account_end",
    "split_by_class",
    "heading_mode",
    "line_spacing",
    "account_class",
    "account",
    "account_name",
    "debit",
    "credit",
    "net",
];

#[derive(Default, Clone, Copy)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }

    fn net(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "net total overflow".into())
    }
}

struct AccountTotals {
    class: String,
    name: String,
    totals: Totals,
}

#[derive(Clone, Copy)]
struct ReportCriteria<'a> {
    currency: &'a str,
    month: &'a str,
    account_start: &'a str,
    account_end: &'a str,
    split_by_class: bool,
    heading_mode: &'a str,
    line_spacing: &'a str,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    currency: &str,
    month: &str,
    account_start: &str,
    account_end: &str,
    split_by_class: &str,
    heading_mode: &str,
    line_spacing: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(
        currency,
        month,
        account_start,
        account_end,
        split_by_class,
        heading_mode,
        line_spacing,
    )?;

    let account_data = fs::read(accounts)?;
    let names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    for code in [account_start, account_end] {
        if !names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }

    let mut ledger = Vec::new();
    libro_mayor_bimoneda::emitir(
        journal,
        accounts,
        None,
        None,
        None,
        None,
        libro_mayor_bimoneda::Selection {
            account_start,
            account_end,
            glosa: "movimientos",
            print_date: "N",
            report_date: "-",
        },
        &mut ledger,
    )?;

    let mut reader = csv::Reader::from_reader(ledger.as_slice());
    let headers = reader.headers()?.clone();
    let record_type = column(&headers, "record_type")?;
    let row_currency = column(&headers, "currency")?;
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let account_name = column(&headers, "account_name")?;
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
    let year = &month[..4];
    let mut account_totals = BTreeMap::<String, AccountTotals>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("ledger row {} has the wrong number of columns", index + 2).into());
        }
        if row.get(record_type) != Some("movement") || row.get(row_currency) != Some(currency) {
            continue;
        }
        let movement_date = row[date].trim();
        if !crate::contabilidad::comprobantes::valid_date(movement_date) {
            return Err(format!("ledger row {} has an invalid date", index + 2).into());
        }
        let movement_month = &movement_date[..7];
        if !movement_month.starts_with(year) || movement_month > month {
            continue;
        }

        let code = row[account].trim();
        let name = row[account_name].trim().to_owned();
        let class = settings
            .get(code)
            .ok_or_else(|| format!("account {code} has no chart settings"))?
            .kind
            .code()
            .to_owned();
        let entry = account_totals
            .entry(code.to_owned())
            .or_insert_with(|| AccountTotals {
                class,
                name: name.clone(),
                totals: Totals::default(),
            });
        if entry.name != name {
            return Err(format!("account {code} has conflicting names in journal rows").into());
        }
        entry
            .totals
            .add(cents(&row[debit])?, cents(&row[credit])?)?;
    }

    write_workpaper(
        &account_totals,
        ReportCriteria {
            currency,
            month,
            account_start,
            account_end,
            split_by_class: split_by_class == "S",
            heading_mode,
            line_spacing,
        },
        &mut out,
    )
}

fn validate_selection(
    currency: &str,
    month: &str,
    account_start: &str,
    account_end: &str,
    split_by_class: &str,
    heading_mode: &str,
    line_spacing: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !valid_month(month) {
        return Err("month must be YYYY-MM".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if !matches!(split_by_class, "S" | "N") {
        return Err("split-by-class must be S or N".into());
    }
    if !matches!(heading_mode, "standard" | "6.1") {
        return Err("heading mode must be standard or 6.1".into());
    }
    if !matches!(line_spacing, "1" | "2") {
        return Err("line spacing must be 1 or 2".into());
    }
    Ok(())
}

fn valid_month(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..].iter().all(u8::is_ascii_digit)
        && &bytes[..4] != b"0000"
        && value[5..]
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

fn write_workpaper(
    accounts: &BTreeMap<String, AccountTotals>,
    criteria: ReportCriteria<'_>,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria_row = vec![String::new(); HEADERS.len()];
    criteria_row[0] = "criteria".to_owned();
    criteria_row[1] = "partial".to_owned();
    criteria_row[2] = criteria.currency.to_owned();
    criteria_row[3] = criteria.month.to_owned();
    criteria_row[4] = criteria.account_start.to_owned();
    criteria_row[5] = criteria.account_end.to_owned();
    criteria_row[6] = if criteria.split_by_class { "S" } else { "N" }.to_owned();
    criteria_row[7] = criteria.heading_mode.to_owned();
    criteria_row[8] = criteria.line_spacing.to_owned();
    writer.write_record(criteria_row)?;

    let mut by_class = BTreeMap::<String, Vec<(&str, &AccountTotals)>>::new();
    for (code, account) in accounts {
        if account.totals.debit == 0 && account.totals.credit == 0 {
            continue;
        }
        by_class
            .entry(account.class.clone())
            .or_default()
            .push((code, account));
    }

    let mut grand_total = Totals::default();
    if criteria.split_by_class {
        for (class, rows) in &by_class {
            write_row(
                &mut writer,
                "class_header",
                class,
                "",
                "",
                Totals::default(),
                criteria,
            )?;
            let mut class_total = Totals::default();
            for (code, account) in rows {
                write_row(
                    &mut writer,
                    "account",
                    class,
                    code,
                    &account.name,
                    account.totals,
                    criteria,
                )?;
                class_total.add(account.totals.debit, account.totals.credit)?;
                grand_total.add(account.totals.debit, account.totals.credit)?;
            }
            write_row(
                &mut writer,
                "class_total",
                class,
                "",
                "TOTAL CLASE",
                class_total,
                criteria,
            )?;
        }
    } else {
        for (code, account) in accounts {
            if account.totals.debit == 0 && account.totals.credit == 0 {
                continue;
            }
            write_row(
                &mut writer,
                "account",
                &account.class,
                code,
                &account.name,
                account.totals,
                criteria,
            )?;
            grand_total.add(account.totals.debit, account.totals.credit)?;
        }
    }
    write_row(
        &mut writer,
        "grand_total",
        "",
        "",
        "TOTAL GENERAL",
        grand_total,
        criteria,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn write_row(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    class: &str,
    account: &str,
    name: &str,
    totals: Totals,
    criteria: ReportCriteria<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = criteria.currency.to_owned();
    row[3] = criteria.month.to_owned();
    row[4] = criteria.account_start.to_owned();
    row[5] = criteria.account_end.to_owned();
    row[6] = if criteria.split_by_class { "S" } else { "N" }.to_owned();
    row[7] = criteria.heading_mode.to_owned();
    row[8] = criteria.line_spacing.to_owned();
    row[9] = class.to_owned();
    row[10] = account.to_owned();
    row[11] = name.to_owned();
    row[12] = money(totals.debit);
    row[13] = money(totals.credit);
    row[14] = money(totals.net()?);
    writer.write_record(row)?;
    Ok(())
}
