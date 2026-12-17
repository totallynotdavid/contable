use super::{balance_comprobacion, centros_costo};
use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{self, column};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 15] = [
    "row_type",
    "month",
    "currency",
    "subtotal_by",
    "cost_center",
    "cost_center_name",
    "cost_format",
    "cost_format_name",
    "title_account",
    "title_name",
    "account",
    "account_name",
    "debit",
    "credit",
    "scope",
];

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTCOST08 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTCOST08 credit total overflow")?;
        Ok(())
    }
}

struct Account {
    name: String,
    kind: String,
    cost_format: String,
}

struct Detail {
    cost_center_name: String,
    cost_format_name: String,
    title_name: String,
    account_name: String,
    amounts: Amounts,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    formats: &Path,
    rates: &Path,
    month: &str,
    currency: &str,
    centers_path: &Path,
    center_start: &str,
    center_end: &str,
    subtotal_by: &str,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(subtotal_by, "rubro" | "cuenta") {
        return Err("subtotal-by must be rubro or cuenta".into());
    }

    let centers_data = fs::read(centers_path)?;
    let centers = centros_costo::load_centers(&centers_data)?;
    if !centers.contains_key(center_start) {
        return Err(format!("unknown initial cost center {center_start}").into());
    }
    if !centers.contains_key(center_end) {
        return Err(format!("unknown final cost center {center_end}").into());
    }
    if center_start > center_end {
        return Err("initial cost center is greater than final cost center".into());
    }

    // Reports use only finalized data. This also validates journal references
    // against the same chart, center, and optional reference catalogs.
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        Some(centers_path),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let accounts_data = fs::read(accounts)?;
    let account_rows = load_accounts(&accounts_data)?;
    let format_names = load_format_names(formats)?;
    let details = accumulate(
        journal,
        month,
        currency,
        center_start,
        center_end,
        &centers,
        &account_rows,
        &format_names,
    )?;
    write_workpaper(details, month, currency, subtotal_by, &centers, out)
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must be YYYY-MM".into());
    }
    let number = usize::from(bytes[5] - b'0') * 10 + usize::from(bytes[6] - b'0');
    if !(1..=12).contains(&number) {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let cost_format = column(&headers, "cost_format")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            kind: row[kind].trim().to_owned(),
            cost_format: row[cost_format].trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_format_names(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut formats = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != "12" {
            continue;
        }
        let format_code = row[code].trim().to_owned();
        if format_code.is_empty() {
            return Err("Table 12 cost format code is required".into());
        }
        if formats
            .insert(format_code.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 12 cost format {format_code}").into());
        }
    }
    Ok(formats)
}

type DetailKey = (String, String, String, String);
type Details = BTreeMap<DetailKey, Detail>;

fn accumulate(
    journal: &Path,
    month: &str,
    currency: &str,
    center_start: &str,
    center_end: &str,
    centers: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
    format_names: &HashMap<String, String>,
) -> Result<Details, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let center_column = column(&headers, "cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut details = Details::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let row_date = &row[date];
        let row_month = row_date
            .get(..7)
            .ok_or("journal date must use YYYY-MM-DD")?;
        if row_month != month || row[source_currency] != *currency {
            continue;
        }

        let center_code = &row[center_column];
        if center_code.is_empty() || center_code < center_start || center_code > center_end {
            continue;
        }
        let center_name = centers
            .get(center_code)
            .ok_or_else(|| format!("unknown cost center {center_code} in journal"))?;
        let account_code = &row[account_column];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        let title_code: String = account_code.chars().take(2).collect();
        let title_name = accounts
            .get(&title_code)
            .filter(|title| title.kind == "X")
            .map(|title| title.name.as_str())
            .unwrap_or_default()
            .to_owned();
        let cost_format = &account.cost_format;
        let cost_format_name = format_names.get(cost_format).cloned().unwrap_or_default();
        let amount = cents(&row[amount])?;
        let movement = match &row[side] {
            "D" | "+" => Amounts {
                debit: amount,
                credit: 0,
            },
            "H" | "-" => Amounts {
                debit: 0,
                credit: amount,
            },
            _ => return Err("invalid debit/credit side".into()),
        };

        let key = (
            center_code.to_owned(),
            cost_format.clone(),
            title_code,
            account_code.to_owned(),
        );
        let detail = details.entry(key).or_insert_with(|| Detail {
            cost_center_name: center_name.clone(),
            cost_format_name,
            title_name,
            account_name: account.name.clone(),
            amounts: Amounts::default(),
        });
        detail.amounts.add(movement)?;
    }
    Ok(details)
}

fn write_workpaper(
    details: Details,
    month: &str,
    currency: &str,
    subtotal_by: &str,
    centers: &BTreeMap<String, String>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut center_totals = BTreeMap::<String, Amounts>::new();
    let mut general_total = Amounts::default();
    for ((center, _, _, _), detail) in &details {
        center_totals
            .entry(center.clone())
            .or_default()
            .add(detail.amounts)?;
        general_total.add(detail.amounts)?;
    }

    for (center_code, center_total) in &center_totals {
        let selected = details
            .iter()
            .filter(|((center, _, _, _), _)| center == center_code)
            .collect::<Vec<_>>();
        if subtotal_by == "rubro" {
            let mut formats = BTreeMap::<String, Vec<(&DetailKey, &Detail)>>::new();
            for item in &selected {
                formats.entry((item.0).1.clone()).or_default().push(*item);
            }
            for (format_code, format_details) in formats {
                let mut format_total = Amounts::default();
                for (_, detail) in &format_details {
                    format_total.add(detail.amounts)?;
                }
                let format_name = format_details
                    .first()
                    .map(|(_, detail)| detail.cost_format_name.as_str())
                    .unwrap_or_default();
                let center_name = format_details
                    .first()
                    .map(|(_, detail)| detail.cost_center_name.as_str())
                    .unwrap_or_default();
                emit_row(
                    &mut writer,
                    "rubro_subtotal",
                    month,
                    currency,
                    subtotal_by,
                    Some((center_code, center_name)),
                    Some((&format_code, format_name)),
                    None,
                    None,
                    format_total,
                )?;

                let mut titles = BTreeMap::<String, Vec<(&DetailKey, &Detail)>>::new();
                for item in &format_details {
                    titles.entry((item.0).2.clone()).or_default().push(*item);
                }
                for (title_code, title_details) in titles {
                    let mut title_total = Amounts::default();
                    for (_, detail) in &title_details {
                        title_total.add(detail.amounts)?;
                    }
                    let title_name = title_details
                        .first()
                        .map(|(_, detail)| detail.title_name.as_str())
                        .unwrap_or_default();
                    emit_row(
                        &mut writer,
                        "title_subtotal",
                        month,
                        currency,
                        subtotal_by,
                        Some((center_code, center_name)),
                        Some((&format_code, format_name)),
                        Some((&title_code, title_name)),
                        None,
                        title_total,
                    )?;
                    for ((_, account_format, account_title, account_code), detail) in title_details
                    {
                        emit_row(
                            &mut writer,
                            "register_detail",
                            month,
                            currency,
                            subtotal_by,
                            Some((center_code, detail.cost_center_name.as_str())),
                            Some((account_format, detail.cost_format_name.as_str())),
                            Some((account_title, detail.title_name.as_str())),
                            Some((account_code, detail.account_name.as_str())),
                            detail.amounts,
                        )?;
                    }
                }
            }
        } else {
            let mut titles = BTreeMap::<String, Vec<(&DetailKey, &Detail)>>::new();
            for item in &selected {
                titles.entry((item.0).2.clone()).or_default().push(*item);
            }
            for (title_code, title_details) in titles {
                let mut title_total = Amounts::default();
                for (_, detail) in &title_details {
                    title_total.add(detail.amounts)?;
                }
                let title_name = title_details
                    .first()
                    .map(|(_, detail)| detail.title_name.as_str())
                    .unwrap_or_default();
                let center_name = title_details
                    .first()
                    .map(|(_, detail)| detail.cost_center_name.as_str())
                    .unwrap_or_default();
                emit_row(
                    &mut writer,
                    "title_subtotal",
                    month,
                    currency,
                    subtotal_by,
                    Some((center_code, center_name)),
                    None,
                    Some((&title_code, title_name)),
                    None,
                    title_total,
                )?;
                for ((_, format_code, account_title, account_code), detail) in title_details {
                    emit_row(
                        &mut writer,
                        "account_subtotal",
                        month,
                        currency,
                        subtotal_by,
                        Some((center_code, detail.cost_center_name.as_str())),
                        Some((format_code, detail.cost_format_name.as_str())),
                        Some((account_title, detail.title_name.as_str())),
                        Some((account_code, detail.account_name.as_str())),
                        detail.amounts,
                    )?;
                }
            }
        }
        emit_row(
            &mut writer,
            "center_total",
            month,
            currency,
            subtotal_by,
            Some((
                center_code,
                centers
                    .get(center_code)
                    .map(String::as_str)
                    .unwrap_or_default(),
            )),
            None,
            None,
            None,
            *center_total,
        )?;
    }
    if !details.is_empty() {
        emit_row(
            &mut writer,
            "general_total",
            month,
            currency,
            subtotal_by,
            None,
            None,
            None,
            None,
            general_total,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn emit_row<W: Write>(
    writer: &mut csv::Writer<W>,
    row_type: &str,
    month: &str,
    currency: &str,
    subtotal_by: &str,
    center: Option<(&str, &str)>,
    format: Option<(&str, &str)>,
    title: Option<(&str, &str)>,
    account: Option<(&str, &str)>,
    amounts: Amounts,
) -> Result<(), Box<dyn Error>> {
    let (center_code, center_name) = center.unwrap_or_default();
    let (format_code, format_name) = format.unwrap_or_default();
    let (title_code, title_name) = title.unwrap_or_default();
    let (account_code, account_name) = account.unwrap_or_default();
    writer.write_record([
        row_type.to_owned(),
        month.to_owned(),
        currency.to_owned(),
        subtotal_by.to_owned(),
        center_code.to_owned(),
        center_name.to_owned(),
        format_code.to_owned(),
        format_name.to_owned(),
        title_code.to_owned(),
        title_name.to_owned(),
        account_code.to_owned(),
        account_name.to_owned(),
        money(amounts.debit),
        money(amounts.credit),
        "partial".to_owned(),
    ])?;
    Ok(())
}
