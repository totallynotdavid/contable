use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, consolidacion, periodos},
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 14] = [
    "record_type",
    "parity",
    "month",
    "subjournal_filter",
    "currency",
    "date",
    "subjournal",
    "voucher",
    "description",
    "balance_debit",
    "balance_credit",
    "other_debit",
    "other_credit",
    "review_candidate",
];

pub struct Selection<'a> {
    pub month: &'a str,
    pub subjournal: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, value: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err(format!("invalid debit/credit side {side}").into()),
        };
        *total = total.checked_add(value).ok_or("voucher total overflow")?;
        Ok(())
    }
}

#[derive(Default)]
struct Voucher {
    date: String,
    subjournal: String,
    number: String,
    description: String,
    balance_accounts: Totals,
    other_accounts: Totals,
}

pub fn emitir(
    periods_path: &Path,
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    rates_path: &Path,
    selection: Selection<'_>,
    cost_centers_path: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    periodos::validar_consolidado_mes(
        periods_path,
        periodos::MesContable::parse(selection.month)?,
    )?;
    consolidacion::verificar_con_referencias(
        states_path,
        journal_path,
        accounts_path,
        rates_path,
        selection.month,
        cost_centers_path,
        annexes_path,
        document_types_path,
        std::io::sink(),
    )?;

    let accounts = load_accounts(&fs::read(accounts_path)?)?;
    let descriptions = load_descriptions(states_path)?;
    let journal_data = fs::read(journal_path)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date_column = column(&headers, "date")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let currency_column = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side_column = column(&headers, "side")?;
    let amount_column = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut vouchers = BTreeMap::<(String, String, String), Voucher>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of fields", index + 2).into());
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let date = row[date_column].trim();
        if !comprobantes::valid_date(date) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        let subjournal_value = row[subjournal_column].trim();
        let currency_value = row[currency_column].trim();
        if date.get(..7) != Some(selection.month)
            || (selection.subjournal != "XX" && subjournal_value != selection.subjournal)
            || currency_value != selection.currency
        {
            continue;
        }

        let subjournal = row[subjournal_column].trim();
        let number = row[voucher_column].trim();
        if subjournal.is_empty() || number.is_empty() {
            return Err(format!("journal row {} has no voucher identity", index + 2).into());
        }
        let account_code = row[account_column].trim();
        let account = accounts.get(account_code).ok_or_else(|| {
            format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
        })?;
        let value = cents(row[amount_column].trim())
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let key = (date.to_owned(), subjournal.to_owned(), number.to_owned());
        let voucher = vouchers.entry(key).or_insert_with(|| Voucher {
            date: date.to_owned(),
            subjournal: subjournal.to_owned(),
            number: number.to_owned(),
            description: descriptions
                .get(&(subjournal.to_owned(), number.to_owned()))
                .cloned()
                .unwrap_or_default(),
            ..Voucher::default()
        });
        if matches!(account.kind.as_str(), "A" | "P" | "G") {
            voucher.balance_accounts.add(&row[side_column], value)?;
        } else {
            voucher.other_accounts.add(&row[side_column], value)?;
        }
    }

    write_workpaper(&vouchers, &selection, out)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7 || !comprobantes::valid_date(&format!("{}-01", selection.month)) {
        return Err("month must use YYYY-MM format".into());
    }
    if selection.subjournal.trim().is_empty() {
        return Err("subjournal must be a code or XX for all".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

struct Account {
    kind: String,
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account = row[code].trim();
        let account_kind = row[kind].trim();
        if account.is_empty() || account_kind.is_empty() {
            return Err(format!("account row {} has no code or type", index + 2).into());
        }
        if accounts
            .insert(
                account.to_owned(),
                Account {
                    kind: account_kind.to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_descriptions(path: &Path) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let description = headers.iter().position(|header| header == "description");
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if let Some(description) = description {
            descriptions.insert(
                (row[subjournal].to_owned(), row[voucher].to_owned()),
                row[description].to_owned(),
            );
        }
    }
    Ok(descriptions)
}

fn write_workpaper(
    vouchers: &BTreeMap<(String, String, String), Voucher>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.month,
        selection.subjournal,
        selection.currency,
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

    let mut grand_balance = Totals::default();
    let mut grand_other = Totals::default();
    for voucher in vouchers.values() {
        grand_balance.debit = grand_balance
            .debit
            .checked_add(voucher.balance_accounts.debit)
            .ok_or("report total overflow")?;
        grand_balance.credit = grand_balance
            .credit
            .checked_add(voucher.balance_accounts.credit)
            .ok_or("report total overflow")?;
        grand_other.debit = grand_other
            .debit
            .checked_add(voucher.other_accounts.debit)
            .ok_or("report total overflow")?;
        grand_other.credit = grand_other
            .credit
            .checked_add(voucher.other_accounts.credit)
            .ok_or("report total overflow")?;
        writer.write_record([
            "detail",
            "partial",
            selection.month,
            selection.subjournal,
            selection.currency,
            &voucher.date,
            &voucher.subjournal,
            &voucher.number,
            &voucher.description,
            &money(voucher.balance_accounts.debit),
            &money(voucher.balance_accounts.credit),
            &money(voucher.other_accounts.debit),
            &money(voucher.other_accounts.credit),
            if voucher.other_accounts.credit == 0 {
                "S"
            } else {
                "N"
            },
        ])?;
    }
    writer.write_record([
        "grand_total",
        "partial",
        selection.month,
        selection.subjournal,
        selection.currency,
        "",
        "",
        "",
        "",
        &money(grand_balance.debit),
        &money(grand_balance.credit),
        &money(grand_other.debit),
        &money(grand_other.credit),
        "",
    ])?;
    writer.flush()?;
    Ok(())
}
