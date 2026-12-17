use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, comprobantes, ctplex01},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 17] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "consider_net_month",
    "spacing",
    "external_code",
    "external_description",
    "account",
    "account_description",
    "month_debit",
    "month_credit",
    "month_net",
    "reported_debit",
    "reported_credit",
    "opening_balance",
    "closing_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub consider_net_month: &'a str,
    pub spacing: &'a str,
}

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
            .ok_or("external trial-balance debit overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("external trial-balance credit overflow")?;
        Ok(())
    }

    fn net(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "external trial-balance net overflow".into())
    }
}

struct CompanyAccount {
    name: String,
    kind: String,
    external_code: String,
}

#[derive(Default)]
struct ExternalGroup {
    month: Amounts,
    reported: Amounts,
    opening: i128,
    closing: i128,
    accounts: Vec<AccountRow>,
}

struct AccountRow {
    account: String,
    name: String,
    month: Amounts,
    reported: Amounts,
    opening: i128,
    closing: i128,
}

pub fn emitir(
    periods_path: &Path,
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    rates_path: &Path,
    external_accounts_path: &Path,
    cost_centers_path: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types_path: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let external_accounts = ctplex01::load_file(external_accounts_path)?;
    let company_accounts = load_company_accounts(accounts_path, &external_accounts)?;

    let mut trial_balance = Vec::new();
    balance_comprobacion::emitir(
        periods_path,
        states_path,
        journal_path,
        accounts_path,
        rates_path,
        selection.month,
        balance_comprobacion::Filters {
            currency: Some(selection.currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers_path,
        annexes_path,
        document_types_path,
        &mut trial_balance,
    )?;

    let closing_balances = load_closing_balances(&trial_balance, selection.currency)?;
    let month_movements = load_month_movements(journal_path, selection)?;
    let codes: BTreeSet<String> = closing_balances
        .keys()
        .chain(month_movements.keys())
        .cloned()
        .collect();
    let mut groups = BTreeMap::<String, ExternalGroup>::new();

    for account_code in codes {
        let Some(company_account) = company_accounts.get(&account_code) else {
            continue;
        };
        if company_account.kind == "X" || company_account.external_code.is_empty() {
            continue;
        }
        external_accounts
            .get(&company_account.external_code)
            .ok_or_else(|| {
                format!(
                    "account {account_code} maps to unknown external account {}",
                    company_account.external_code
                )
            })?;
        let month = month_movements
            .get(&account_code)
            .copied()
            .unwrap_or_default();
        let closing = closing_balances
            .get(&account_code)
            .copied()
            .unwrap_or_default();
        let month_net = month.net()?;
        let opening = closing
            .checked_sub(month_net)
            .ok_or("external trial-balance opening balance overflow")?;
        if month.debit == 0 && month.credit == 0 && closing == 0 {
            continue;
        }
        let reported = if selection.consider_net_month == "S" {
            Amounts {
                debit: month_net.max(0),
                credit: month_net
                    .checked_neg()
                    .ok_or("external trial-balance month net overflow")?
                    .max(0),
            }
        } else {
            month
        };

        let group = groups
            .entry(company_account.external_code.clone())
            .or_default();
        group.month.add(month)?;
        group.reported.add(reported)?;
        group.opening = group
            .opening
            .checked_add(opening)
            .ok_or("external trial-balance opening total overflow")?;
        group.closing = group
            .closing
            .checked_add(closing)
            .ok_or("external trial-balance closing total overflow")?;
        group.accounts.push(AccountRow {
            account: account_code,
            name: company_account.name.clone(),
            month,
            reported,
            opening,
            closing,
        });
    }

    write_report(&groups, &external_accounts, selection, out)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    let month = selection.month.as_bytes();
    let valid_month = month.len() == 7
        && month.get(4) == Some(&b'-')
        && month[..4].iter().all(u8::is_ascii_digit)
        && month[5..].iter().all(u8::is_ascii_digit)
        && selection
            .month
            .get(5..7)
            .and_then(|month| month.parse::<u8>().ok())
            .is_some_and(|month| (1..=12).contains(&month));
    if !valid_month {
        return Err("month must use YYYY-MM".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.consider_net_month, "S" | "N") {
        return Err("consider-net-month must be S or N".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2 lines".into());
    }
    Ok(())
}

fn load_company_accounts(
    path: &Path,
    external_accounts: &ctplex01::Accounts,
) -> Result<BTreeMap<String, CompanyAccount>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "company accounts")?;
    let code_column = column(&headers, "code")?;
    let name_column = column(&headers, "name")?;
    let type_column = column(&headers, "type")?;
    let external_column = column(&headers, "legacy_PCTAEXT")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("company account row {row_number}: wrong number of columns").into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let code = row[code_column].trim();
        if code.is_empty() {
            return Err(format!("company account row {row_number}: account code is empty").into());
        }
        let external_code = row[external_column].trim();
        if !external_code.is_empty() && !external_accounts.contains_key(external_code) {
            return Err(format!(
                "company account row {row_number}: unknown external account {external_code}"
            )
            .into());
        }
        let account = CompanyAccount {
            name: row[name_column].trim().to_owned(),
            kind: row[type_column].trim().to_owned(),
            external_code: external_code.to_owned(),
        };
        if accounts.insert(code.to_owned(), account).is_some() {
            return Err(
                format!("company account row {row_number}: duplicate account {code}").into(),
            );
        }
    }
    Ok(accounts)
}

fn load_closing_balances(
    data: &[u8],
    selected_currency: &str,
) -> Result<BTreeMap<String, i128>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let mut balances = BTreeMap::<String, i128>::new();

    for row in reader.records() {
        let row = row?;
        if row[currency].trim() != selected_currency {
            continue;
        }
        let net = cents(&row[debit])?
            .checked_sub(cents(&row[credit])?)
            .ok_or("external trial-balance closing balance overflow")?;
        let balance = balances.entry(row[account].trim().to_owned()).or_default();
        *balance = balance
            .checked_add(net)
            .ok_or("external trial-balance closing balance overflow")?;
    }
    Ok(balances)
}

fn load_month_movements(
    path: &Path,
    selection: Selection<'_>,
) -> Result<BTreeMap<String, Amounts>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = BTreeMap::<String, Amounts>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number}: wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        if row[date].get(..7) != Some(selection.month) || row[currency].trim() != selection.currency
        {
            continue;
        }
        let amount =
            cents(&row[amount]).map_err(|error| format!("journal row {row_number}: {error}"))?;
        let movement = movements.entry(row[account].trim().to_owned()).or_default();
        let total = match row[side].trim() {
            "D" | "+" => &mut movement.debit,
            "H" | "-" => &mut movement.credit,
            _ => return Err(format!("journal row {row_number}: invalid debit/credit side").into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("external trial-balance month movement overflow")?;
    }
    Ok(movements)
}

fn write_report(
    groups: &BTreeMap<String, ExternalGroup>,
    external_accounts: &ctplex01::Accounts,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.month,
        selection.currency,
        selection.consider_net_month,
        selection.spacing,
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
        "",
    ])?;

    for (code, group) in groups {
        let external = external_accounts
            .get(code)
            .ok_or_else(|| format!("unknown external account {code}"))?;
        writer.write_record(report_row(
            "external",
            selection,
            code,
            &external.description,
            "",
            "",
            group.month,
            group.reported,
            group.opening,
            group.closing,
        )?)?;
        for account in &group.accounts {
            writer.write_record(report_row(
                "account",
                selection,
                code,
                &external.description,
                &account.account,
                &account.name,
                account.month,
                account.reported,
                account.opening,
                account.closing,
            )?)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn report_row(
    record_type: &str,
    selection: Selection<'_>,
    external_code: &str,
    external_description: &str,
    account: &str,
    account_description: &str,
    month: Amounts,
    reported: Amounts,
    opening: i128,
    closing: i128,
) -> Result<[String; HEADERS.len()], Box<dyn Error>> {
    Ok([
        record_type.to_owned(),
        "partial".to_owned(),
        selection.month.to_owned(),
        selection.currency.to_owned(),
        selection.consider_net_month.to_owned(),
        selection.spacing.to_owned(),
        external_code.to_owned(),
        external_description.to_owned(),
        account.to_owned(),
        account_description.to_owned(),
        money(month.debit),
        money(month.credit),
        money(month.net()?),
        money(reported.debit),
        money(reported.credit),
        money(opening),
        money(closing),
    ])
}
