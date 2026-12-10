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

const HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "period",
    "account",
    "account_name",
    "worker_code",
    "document_type",
    "document_number",
    "worker_name",
    "currency",
    "signed_balance",
    "filter_account_start",
    "filter_account_end",
    "filter_currency",
    "filter_extended_name",
];

struct Account {
    name: String,
}

struct WorkerBalance {
    name: String,
    identity_number: String,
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

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    for code in [account_start, account_end] {
        if !account_names.contains_key(code) {
            return Err(format!("unknown account {code}").into());
        }
    }
    let selected_accounts = account_names
        .into_iter()
        .filter(|(code, _)| {
            code.as_str() >= account_start
                && code.as_str() <= account_end
                && account_settings
                    .get(code)
                    .is_some_and(|settings| settings.annex_type == "T")
        })
        .map(|(code, name)| (code, Account { name }))
        .collect::<BTreeMap<_, _>>();
    if selected_accounts.is_empty() {
        return Err("account range contains no worker-annex accounts".into());
    }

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
        std::io::sink(),
    )?;
    let annex_data = fs::read(annexes)?;
    let identities = anexos::load_report_identities(&annex_data)?;
    let worker_balances =
        load_worker_balances(journal, month, currency, &selected_accounts, &identities)?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[11] = account_start.to_owned();
    criteria[12] = account_end.to_owned();
    criteria[13] = currency.to_owned();
    criteria[14] = extended_name.to_owned();
    writer.write_record(criteria)?;

    let mut general_total = 0_i128;
    for (account_code, account) in &selected_accounts {
        let mut account_total = 0_i128;
        for ((_, worker_code), worker) in worker_balances
            .iter()
            .filter(|((code, _), _)| code == account_code)
        {
            let document_type = document_type(&worker.identity_number);
            writer.write_record([
                "worker_balance".to_owned(),
                "partial".to_owned(),
                month.to_owned(),
                account_code.clone(),
                account.name.clone(),
                worker_code.clone(),
                document_type.to_owned(),
                worker.identity_number.clone(),
                worker.name.clone(),
                currency.to_owned(),
                money(worker.signed),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ])?;
            account_total = account_total
                .checked_add(worker.signed)
                .ok_or("account balance overflow")?;
        }
        if account_total == 0 && !worker_balances.keys().any(|(code, _)| code == account_code) {
            continue;
        }
        writer.write_record([
            "account_total".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            account_code.clone(),
            account.name.clone(),
            String::new(),
            String::new(),
            String::new(),
            "SALDO CUENTA".to_owned(),
            currency.to_owned(),
            money(account_total),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ])?;
        general_total = general_total
            .checked_add(account_total)
            .ok_or("general balance overflow")?;
    }
    write_general(&mut writer, month, currency, general_total)?;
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

fn load_worker_balances(
    journal: &Path,
    month: &str,
    currency: &str,
    accounts: &BTreeMap<String, Account>,
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<BTreeMap<(String, String), WorkerBalance>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let annex = column(&headers, "annex")?;
    let row_currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::<(String, String), WorkerBalance>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let voucher_date = &row[date];
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {}: invalid voucher date", index + 2).into());
        }
        if &voucher_date[..7] > month || &row[row_currency] != currency {
            continue;
        }
        let account_code = &row[account];
        if !accounts.contains_key(account_code) {
            continue;
        }
        let worker_code = &row[annex];
        if worker_code.is_empty() {
            return Err(format!("row {}: worker annex is required", index + 2).into());
        }
        let identity_key = ("T".to_owned(), worker_code.to_owned());
        let identity = identities
            .get(&identity_key)
            .ok_or_else(|| format!("row {}: unknown worker annex {worker_code}", index + 2))?;
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let signed = match &row[side] {
            "D" | "+" => value,
            "H" | "-" => value.checked_neg().ok_or("worker balance overflow")?,
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        let balance = balances
            .entry((account_code.to_owned(), worker_code.to_owned()))
            .or_insert_with(|| WorkerBalance {
                name: identity.name.clone(),
                identity_number: identity.ruc.clone(),
                signed: 0,
            });
        balance.signed = balance
            .signed
            .checked_add(signed)
            .ok_or("worker balance overflow")?;
    }
    Ok(balances)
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
    total: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "general_total".to_owned();
    row[1] = "partial".to_owned();
    row[2] = month.to_owned();
    row[9] = currency.to_owned();
    row[10] = money(total);
    writer.write_record(row)?;
    Ok(())
}
