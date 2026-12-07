use crate::{
    contabilidad::{comprobantes, cuentas_bancos},
    vouchers::{cents, column, deleted, money},
};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

const HEADERS: [&str; 13] = [
    "record_type",
    "parity",
    "account",
    "account_description",
    "account_currency",
    "ledger_account",
    "cheque_date",
    "cheque_number",
    "amount",
    "source_currency",
    "payee_name",
    "state",
    "filter_account",
];

const PARITY: &str = "partial";

struct Cheque {
    date: String,
    number: String,
    amount: i128,
    source_currency: String,
    payee_name: String,
    state: String,
}

pub fn emit(
    cheques_path: &Path,
    bank_accounts_path: &Path,
    account_code: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_code = account_code.trim();
    if account_code.is_empty() || account_code.len() > 8 {
        return Err("bank account code must contain one to eight characters".into());
    }
    let account = cuentas_bancos::load_report_accounts(bank_accounts_path)?
        .into_iter()
        .find(|account| account.code == account_code)
        .ok_or_else(|| format!("bank account {account_code} does not exist"))?;
    if !matches!(account.currency.as_str(), "MN" | "US") {
        return Err(format!(
            "bank account {account_code} has unsupported currency {}",
            account.currency
        )
        .into());
    }

    let mut reader = csv::Reader::from_path(cheques_path)?;
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("cheque CSV has empty or duplicate columns".into());
    }
    let deleted_column = column(&headers, "_deleted")?;
    let bank_column = column(&headers, "CH_CNUMCTA")?;
    let date_column = column(&headers, "CH_DFECCHE")?;
    let number_column = column(&headers, "CH_CNUMCHE")?;
    let amount_column = column(&headers, "CH_NIMPOCH")?;
    let currency_column = column(&headers, "CH_CCODMON")?;
    let payee_column = column(&headers, "CH_CNOMCHE")?;
    let state_column = column(&headers, "CH_CESTADO")?;

    let mut cheques = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let source_row = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {source_row}: wrong number of cheque fields").into());
        }
        if deleted(&row[deleted_column])? || row[bank_column].trim() != account_code {
            continue;
        }
        let raw_date = row[date_column].trim();
        let date = normalize_date(raw_date, source_row)?;
        let amount =
            cents(&row[amount_column]).map_err(|error| format!("row {source_row}: {error}"))?;
        cheques.push(Cheque {
            date,
            number: row[number_column].trim().to_owned(),
            amount,
            source_currency: row[currency_column].trim().to_owned(),
            payee_name: row[payee_column].trim_end().to_owned(),
            state: row[state_column].trim().to_owned(),
        });
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = PARITY.to_owned();
    criteria[2] = account.code.clone();
    criteria[3] = account.description.clone();
    criteria[4] = account.currency.clone();
    criteria[5] = account.ledger_account.clone();
    criteria[12] = account.code.clone();
    writer.write_record(criteria)?;
    for cheque in &cheques {
        write_cheque(&mut writer, &account, cheque)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn normalize_date(value: &str, row: usize) -> Result<String, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let date = if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        value.to_owned()
    };
    if !comprobantes::valid_date(&date) {
        return Err(format!("row {row}: invalid cheque date {value}").into());
    }
    Ok(date)
}

fn write_cheque(
    writer: &mut csv::Writer<Vec<u8>>,
    account: &cuentas_bancos::BankAccountDetails,
    cheque: &Cheque,
) -> Result<(), Box<dyn Error>> {
    let amount = money(cheque.amount);
    writer.write_record([
        "cheque",
        PARITY,
        &account.code,
        &account.description,
        &account.currency,
        &account.ledger_account,
        &cheque.date,
        &cheque.number,
        &amount,
        &cheque.source_currency,
        &cheque.payee_name,
        &cheque.state,
        &account.code,
    ])?;
    Ok(())
}
