use crate::{
    contabilidad::{
        comprobantes::{self, JournalAmounts},
        importes::money,
    },
    vouchers::{self, column},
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
    "date",
    "subjournal",
    "voucher",
    "account",
    "account_name",
    "mn_debit",
    "mn_credit",
    "us_debit",
    "us_credit",
    "scope",
    "filter_subjournal_start",
    "filter_subjournal_end",
    "filter_voucher_totals",
];

pub struct Selection<'a> {
    pub subjournal_start: &'a str,
    pub subjournal_end: &'a str,
    pub voucher_totals: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Totals {
    fn add(&mut self, currency: &str, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match (currency, side) {
            ("MN", "D" | "+") => &mut self.mn_debit,
            ("MN", "H" | "-") => &mut self.mn_credit,
            ("US", "D" | "+") => &mut self.us_debit,
            ("US", "H" | "-") => &mut self.us_credit,
            ("MN" | "US", _) => return Err("invalid debit/credit side".into()),
            _ => return Err(format!("unsupported currency {currency}").into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("journal voucher total overflow")?;
        Ok(())
    }
}

struct Entry {
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    account_name: String,
    side: String,
    mn_amount: i128,
    us_amount: i128,
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    subjournals_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let journal = fs::read(journal_path)?;
    let accounts = fs::read(accounts_path)?;
    let chart = comprobantes::translate_accounts(&accounts)?;
    let details = comprobantes::translate_journal(&journal)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }
    let account_names = load_accounts(&accounts)?;
    let subjournals = load_subjournals(subjournals_path)?;
    validate_subjournal_range(&subjournals, &selection)?;
    let entries = load_entries(&journal, &account_names, &subjournals, &selection)?;
    let totals = collect_totals(&entries)?;
    write_workpaper(&entries, &totals, &selection, out)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.subjournal_start > selection.subjournal_end {
        return Err("subjournal start must not be greater than end".into());
    }
    if !matches!(selection.voucher_totals, "S" | "N") {
        return Err("voucher totals must be S or N".into());
    }
    Ok(())
}

fn load_accounts(path: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(path);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && vouchers::deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        if row[code].is_empty()
            || accounts
                .insert(row[code].to_owned(), row[name].to_owned())
                .is_some()
        {
            return Err(format!("empty or duplicate account code {}", &row[code]).into());
        }
    }
    Ok(accounts)
}

fn load_subjournals(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut subjournals = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if row[code].is_empty()
            || subjournals
                .insert(row[code].to_owned(), row[name].to_owned())
                .is_some()
        {
            return Err(format!("empty or duplicate subjournal code {}", &row[code]).into());
        }
    }
    Ok(subjournals)
}

fn validate_subjournal_range(
    subjournals: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    if (!subjournals.contains_key(selection.subjournal_start)
        && !super::subdiarios::is_system_code(selection.subjournal_start))
        || (!subjournals.contains_key(selection.subjournal_end)
            && !super::subdiarios::is_system_code(selection.subjournal_end))
    {
        return Err("subjournal endpoints must exist in the catalog or be system codes".into());
    }
    Ok(())
}

fn load_entries(
    data: &[u8],
    accounts: &HashMap<String, String>,
    subjournals: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let journal_amounts = JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut entries = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let subjournal_code = &row[subjournal];
        if subjournal_code < selection.subjournal_start
            || subjournal_code > selection.subjournal_end
        {
            continue;
        }
        if !subjournals.contains_key(subjournal_code)
            && !super::subdiarios::is_system_code(subjournal_code)
        {
            return Err(format!("row {row_number}: unknown subjournal {subjournal_code}").into());
        }
        let account_code = &row[account];
        let account_name = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let currency_entries = journal_amounts.entries_by_currency(&row, row_number)?;
        if currency_entries.is_empty() {
            return Err(format!("row {row_number}: journal detail has no currency amount").into());
        }
        let mut check = Totals::default();
        let (mut mn_amount, mut us_amount) = (0, 0);
        for (currency, amount) in currency_entries {
            let selected_amount = match currency.as_str() {
                "MN" => &mut mn_amount,
                "US" => &mut us_amount,
                _ => {
                    return Err(format!("row {row_number}: unsupported currency {currency}").into());
                }
            };
            check
                .add(&currency, &row[side], amount)
                .map_err(|error| format!("row {row_number}: {error}"))?;
            *selected_amount = amount;
        }
        let entry = Entry {
            date: row[date].to_owned(),
            subjournal: subjournal_code.to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            account_name: account_name.clone(),
            side: row[side].to_owned(),
            mn_amount,
            us_amount,
        };
        entries.push(entry);
    }
    entries.sort_by(|left, right| {
        (&left.date, &left.subjournal, &left.voucher, &left.account).cmp(&(
            &right.date,
            &right.subjournal,
            &right.voucher,
            &right.account,
        ))
    });
    Ok(entries)
}

fn collect_totals(
    entries: &[Entry],
) -> Result<BTreeMap<(String, String, String), Totals>, Box<dyn Error>> {
    let mut totals = BTreeMap::new();
    for entry in entries {
        let total = totals
            .entry((
                entry.date.clone(),
                entry.subjournal.clone(),
                entry.voucher.clone(),
            ))
            .or_insert_with(Totals::default);
        total.add("MN", &entry.side, entry.mn_amount)?;
        total.add("US", &entry.side, entry.us_amount)?;
    }
    Ok(totals)
}

fn write_workpaper(
    entries: &[Entry],
    totals: &BTreeMap<(String, String, String), Totals>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
        selection.subjournal_start,
        selection.subjournal_end,
        selection.voucher_totals,
    ])?;
    let mut previous_voucher = None::<(String, String, String)>;
    for entry in entries {
        let key = (
            entry.date.clone(),
            entry.subjournal.clone(),
            entry.voucher.clone(),
        );
        if selection.voucher_totals == "S" {
            if let Some(previous) = previous_voucher.as_ref() {
                if previous != &key {
                    write_total(&mut writer, previous, &totals[previous], selection)?;
                }
            }
        }
        writer.write_record([
            "detail".to_owned(),
            entry.date.clone(),
            entry.subjournal.clone(),
            entry.voucher.clone(),
            entry.account.clone(),
            entry.account_name.clone(),
            money(if matches!(entry.side.as_str(), "D" | "+") {
                entry.mn_amount
            } else {
                0
            }),
            money(if matches!(entry.side.as_str(), "H" | "-") {
                entry.mn_amount
            } else {
                0
            }),
            money(if matches!(entry.side.as_str(), "D" | "+") {
                entry.us_amount
            } else {
                0
            }),
            money(if matches!(entry.side.as_str(), "H" | "-") {
                entry.us_amount
            } else {
                0
            }),
            "partial".to_owned(),
            selection.subjournal_start.to_owned(),
            selection.subjournal_end.to_owned(),
            selection.voucher_totals.to_owned(),
        ])?;
        previous_voucher = Some(key);
    }
    if selection.voucher_totals == "S" {
        if let Some(previous) = previous_voucher.as_ref() {
            write_total(&mut writer, previous, &totals[previous], selection)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn write_total<W: Write>(
    writer: &mut csv::Writer<W>,
    key: &(String, String, String),
    total: &Totals,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        "voucher_total".to_owned(),
        key.0.clone(),
        key.1.clone(),
        key.2.clone(),
        String::new(),
        "Total comprobante".to_owned(),
        money(total.mn_debit),
        money(total.mn_credit),
        money(total.us_debit),
        money(total.us_credit),
        "partial".to_owned(),
        selection.subjournal_start.to_owned(),
        selection.subjournal_end.to_owned(),
        selection.voucher_totals.to_owned(),
    ])?;
    Ok(())
}
