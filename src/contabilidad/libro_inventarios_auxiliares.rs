use crate::{
    contabilidad::{anexos, balance_comprobacion, comprobantes, plan_de_cuentas},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "parity",
    "period",
    "mode",
    "account",
    "account_name",
    "client_code",
    "document_type",
    "document_number",
    "client_name",
    "currency",
    "debit_balance",
    "credit_balance",
    "signed_balance",
    "filter_account_start",
    "filter_account_end",
    "filter_currency",
    "filter_extended_name",
    "filter_mode",
];

#[derive(Default)]
struct Balance {
    debit: i128,
    credit: i128,
}

struct Account {
    name: String,
    annex_type: String,
    balance: Balance,
}

#[derive(Default)]
struct ClientBalance {
    name: String,
    ruc: String,
    signed: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    annexes: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    currency: &str,
    extended_name: &str,
    mode: &str,
    annex_type_filter: Option<&str>,
    summary_by_annex: bool,
    include_all_accounts: bool,
    cost_centers: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    if !valid_account_bound(account_start)
        || !valid_account_bound(account_end)
        || account_start > account_end
    {
        return Err(
            "account range must contain ordered account codes of one to eight digits".into(),
        );
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(extended_name, "S" | "N") {
        return Err("extended-name must be S or N".into());
    }
    if !matches!(mode, "RESUMEN" | "DETALLADO") {
        return Err("mode must be RESUMEN or DETALLADO".into());
    }

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    for code in [account_start, account_end] {
        if !account_names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }
    let mut selected_accounts = account_names
        .iter()
        .filter(|(code, _)| {
            code.as_str() >= account_start
                && code.as_str() <= account_end
                && account_settings.get(*code).is_some_and(|settings| {
                    include_all_accounts
                        || (!settings.annex_type.is_empty()
                            && annex_type_filter.is_none_or(|kind| settings.annex_type == kind))
                })
        })
        .map(|(code, name)| {
            (
                code.clone(),
                Account {
                    name: name.clone(),
                    annex_type: account_settings[code].annex_type.clone(),
                    balance: Balance::default(),
                },
            )
        })
        .collect::<BTreeMap<_, _>>();
    if selected_accounts.is_empty() {
        return Err("account range contains no accounts with the requested annex type".into());
    }

    let mut balance_csv = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            account_start: Some(account_start),
            account_end: Some(account_end),
            currency: Some(currency),
        },
        cost_centers,
        Some(annexes),
        document_types,
        &mut balance_csv,
    )?;
    load_account_balances(&balance_csv, currency, &mut selected_accounts)?;

    let client_balances = if mode == "DETALLADO" || summary_by_annex {
        let annex_data = fs::read(annexes)?;
        let clients = anexos::load_report_identities(&annex_data)?;
        load_client_balances(journal, month, currency, &selected_accounts, &clients)?
    } else {
        BTreeMap::new()
    };

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = mode.to_owned();
    criteria[14] = account_start.to_owned();
    criteria[15] = account_end.to_owned();
    criteria[16] = currency.to_owned();
    criteria[17] = extended_name.to_owned();
    criteria[18] = mode.to_owned();
    writer.write_record(criteria)?;

    let mut total = 0_i128;
    match mode {
        "RESUMEN" => {
            if summary_by_annex {
                for (key, client) in &client_balances {
                    if client.signed == 0 {
                        continue;
                    }
                    let (debit, credit) = balance_sides(client.signed)?;
                    writer.write_record([
                        "annex_summary".to_owned(),
                        "partial".to_owned(),
                        month.to_owned(),
                        mode.to_owned(),
                        String::new(),
                        String::new(),
                        format!("{}/{}", key.0, key.1),
                        document_type(&client.ruc).to_owned(),
                        client.ruc.clone(),
                        client.name.clone(),
                        currency.to_owned(),
                        money(debit),
                        money(credit),
                        money(client.signed),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ])?;
                    total = total
                        .checked_add(client.signed)
                        .ok_or("general balance overflow")?;
                }
            } else {
                for (code, account) in &selected_accounts {
                    let signed = net(&account.balance)?;
                    if signed == 0 {
                        continue;
                    }
                    let (debit, credit) = balance_sides(signed)?;
                    writer.write_record([
                        "account_summary".to_owned(),
                        "partial".to_owned(),
                        month.to_owned(),
                        mode.to_owned(),
                        code.clone(),
                        account.name.clone(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        currency.to_owned(),
                        money(debit),
                        money(credit),
                        money(signed),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ])?;
                    total = total
                        .checked_add(signed)
                        .ok_or("general balance overflow")?;
                }
            }
        }
        "DETALLADO" => {
            for (code, client) in &client_balances {
                if client.signed == 0 {
                    continue;
                }
                let (debit, credit) = balance_sides(client.signed)?;
                let document_type = document_type(&client.ruc);
                writer.write_record([
                    "client_balance".to_owned(),
                    "partial".to_owned(),
                    month.to_owned(),
                    mode.to_owned(),
                    String::new(),
                    String::new(),
                    format!("{}/{}", code.0, code.1),
                    document_type.to_owned(),
                    client.ruc.clone(),
                    client.name.clone(),
                    currency.to_owned(),
                    money(debit),
                    money(credit),
                    money(client.signed),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ])?;
                total = total
                    .checked_add(client.signed)
                    .ok_or("general balance overflow")?;
            }
        }
        _ => unreachable!(),
    }

    write_general(&mut writer, month, currency, mode, total)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn valid_account_bound(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn load_account_balances(
    data: &[u8],
    currency: &str,
    accounts: &mut BTreeMap<String, Account>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let row_currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit_balance")?;
    let credit = column(&headers, "credit_balance")?;
    for row in reader.records() {
        let row = row?;
        if &row[row_currency] != currency {
            return Err("balance currency filter returned a different currency".into());
        }
        let code = &row[account];
        let Some(account) = accounts.get_mut(code) else {
            continue;
        };
        if account.name != row[name] {
            return Err(format!("inconsistent chart details for account {code}").into());
        }
        account.balance.debit = cents(&row[debit])?;
        account.balance.credit = cents(&row[credit])?;
    }
    Ok(())
}

fn load_client_balances(
    journal: &Path,
    month: &str,
    currency: &str,
    accounts: &BTreeMap<String, Account>,
    clients: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<BTreeMap<(String, String), ClientBalance>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency_column = column(&headers, "currency")?;
    let annex = column(&headers, "annex")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::<(String, String), ClientBalance>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let voucher_date = &row[date];
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &voucher_date[..7] > month || &row[currency_column] != currency {
            continue;
        }
        let Some(ledger_account) = accounts.get(&row[account]) else {
            continue;
        };
        let code = &row[annex];
        if code.is_empty() {
            return Err(format!("row {}: annex is required", index + 2).into());
        }
        let key = (ledger_account.annex_type.clone(), code.to_owned());
        let client = clients
            .get(&key)
            .ok_or_else(|| format!("row {}: unknown annex {}/{}", index + 2, key.0, code))?;
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let signed = match &row[side] {
            "D" | "+" => value,
            "H" | "-" => value.checked_neg().ok_or("client balance overflow")?,
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let balance = balances.entry(key).or_insert_with(|| ClientBalance {
            name: client.name.clone(),
            ruc: client.ruc.clone(),
            signed: 0,
        });
        balance.signed = balance
            .signed
            .checked_add(signed)
            .ok_or("client balance overflow")?;
    }
    Ok(balances)
}

fn net(balance: &Balance) -> Result<i128, Box<dyn Error>> {
    balance
        .debit
        .checked_sub(balance.credit)
        .ok_or_else(|| "account balance overflow".into())
}

fn balance_sides(balance: i128) -> Result<(i128, i128), Box<dyn Error>> {
    if balance >= 0 {
        Ok((balance, 0))
    } else {
        Ok((0, balance.checked_neg().ok_or("balance overflow")?))
    }
}

fn document_type(identity_number: &str) -> &str {
    if identity_number.len() == 8 && identity_number.bytes().all(|byte| byte.is_ascii_digit()) {
        "1"
    } else if identity_number.len() == 11
        && identity_number.bytes().all(|byte| byte.is_ascii_digit())
    {
        "6"
    } else {
        ""
    }
}

fn write_general(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    currency: &str,
    mode: &str,
    total: i128,
) -> Result<(), Box<dyn Error>> {
    let (debit, credit) = balance_sides(total)?;
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "general_total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[3] = mode.to_owned();
    row[10] = currency.to_owned();
    row[11] = money(debit);
    row[12] = money(credit);
    row[13] = money(total);
    writer.write_record(row)?;
    Ok(())
}
