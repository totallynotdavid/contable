use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{centros_costo, plan_de_cuentas},
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 16] = [
    "record_type",
    "currency",
    "account",
    "account_name",
    "cost_center",
    "cost_center_name",
    "debit_destination",
    "credit_destination",
    "movement_debit",
    "movement_credit",
    "balance_debit",
    "balance_credit",
    "scope",
    "filter_account_start",
    "filter_account_end",
    "filter_page_break",
];

pub struct Selection<'a> {
    pub currency: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub page_break: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("invalid debit/credit side".into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("cost account total overflow")?;
        Ok(())
    }

    fn balance(self) -> Result<(i128, i128), Box<dyn Error>> {
        let net = self
            .debit
            .checked_sub(self.credit)
            .ok_or("cost account balance overflow")?;
        if net >= 0 {
            Ok((net, 0))
        } else {
            Ok((0, net.checked_neg().ok_or("cost account balance overflow")?))
        }
    }
}

struct Account {
    name: String,
    requires_cost_center: bool,
    debit_destination: String,
    credit_destination: String,
}

struct AccountReport {
    code: String,
    account: Account,
    centers: BTreeMap<String, Totals>,
    total: Totals,
}

type AccountOrder = (bool, String, bool, String, String);

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let accounts = load_accounts(&fs::read(accounts)?)?;
    validate_account_range(&accounts, &selection)?;
    let reports = collect_accounts(&fs::read(journal)?, &accounts, &centers, &selection)?;
    write_workpaper(&reports, &centers, &selection, out)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.account_start > selection.account_end {
        return Err("account range start must not be greater than end".into());
    }
    if !matches!(selection.page_break, "S" | "N") {
        return Err("page break must be S or N".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let debit_destination = headers
        .iter()
        .position(|header| header == "debit_destination");
    let credit_destination = headers
        .iter()
        .position(|header| header == "credit_destination");
    let mut accounts = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            name: row[name].to_owned(),
            requires_cost_center: plan_de_cuentas::cost_center_enabled(
                &row[cost_center],
                &account_code,
            )
            .map_err(|error| format!("row {}: {error}", index + 2))?,
            debit_destination: value_at(&row, debit_destination).trim().to_owned(),
            credit_destination: value_at(&row, credit_destination).trim().to_owned(),
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|column| &row[column]).unwrap_or_default()
}

fn validate_account_range(
    accounts: &HashMap<String, Account>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    if !accounts.contains_key(selection.account_start)
        || !accounts.contains_key(selection.account_end)
    {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }
    Ok(())
}

fn account_order(code: &str, account: &Account) -> AccountOrder {
    (
        account.debit_destination.is_empty(),
        account.debit_destination.clone(),
        account.credit_destination.is_empty(),
        account.credit_destination.clone(),
        code.to_owned(),
    )
}

fn collect_accounts(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<AccountOrder, AccountReport>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut reports = BTreeMap::<AccountOrder, AccountReport>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let account_code = &row[account];
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let account_settings = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !account_settings.requires_cost_center {
            continue;
        }
        let center_code = &row[center];
        if center_code.is_empty() {
            continue;
        }
        if !centers.contains_key(center_code) {
            return Err(format!("row {row_number}: unknown cost center {center_code}").into());
        }
        match &row[currency] {
            "MN" | "US" if row.get(currency) != Some(selection.currency) => continue,
            "MN" | "US" => {}
            other => {
                return Err(format!("row {row_number}: unsupported currency {other}").into());
            }
        }
        if !matches!(&row[side], "D" | "H" | "+" | "-") {
            return Err(format!("row {row_number}: invalid debit/credit side").into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let order = account_order(account_code, account_settings);
        let report = reports.entry(order).or_insert_with(|| AccountReport {
            code: account_code.to_owned(),
            account: Account {
                name: account_settings.name.clone(),
                requires_cost_center: true,
                debit_destination: account_settings.debit_destination.clone(),
                credit_destination: account_settings.credit_destination.clone(),
            },
            centers: BTreeMap::new(),
            total: Totals::default(),
        });
        let center_totals = report.centers.entry(center_code.to_owned()).or_default();
        center_totals.add(&row[side], value)?;
        report.total.add(&row[side], value)?;
    }
    Ok(reports)
}

fn write_workpaper(
    reports: &BTreeMap<AccountOrder, AccountReport>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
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
        "",
        "partial",
        selection.account_start,
        selection.account_end,
        selection.page_break,
    ])?;

    for report in reports.values() {
        for (center_code, totals) in &report.centers {
            write_record(
                &mut writer,
                "detail",
                &report.code,
                &report.account,
                center_code,
                centers[center_code].as_str(),
                *totals,
                selection,
            )?;
        }
        write_record(
            &mut writer,
            "account_total",
            &report.code,
            &report.account,
            "",
            "",
            report.total,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn write_record<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    code: &str,
    account: &Account,
    center_code: &str,
    center_name: &str,
    totals: Totals,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let (balance_debit, balance_credit) = totals.balance()?;
    writer.write_record([
        record_type.to_owned(),
        selection.currency.to_owned(),
        code.to_owned(),
        account.name.clone(),
        center_code.to_owned(),
        center_name.to_owned(),
        account.debit_destination.clone(),
        account.credit_destination.clone(),
        money(totals.debit),
        money(totals.credit),
        money(balance_debit),
        money(balance_credit),
        "partial".to_owned(),
        selection.account_start.to_owned(),
        selection.account_end.to_owned(),
        selection.page_break.to_owned(),
    ])?;
    Ok(())
}
