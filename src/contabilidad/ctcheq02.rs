use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        comprobantes,
        cuentas_bancos::{self, BankAccountDetails},
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "bank",
    "bank_description",
    "cheque_date",
    "cheque_number",
    "payee",
    "subjournal",
    "voucher",
    "bank_currency",
    "source_currency",
    "amount_us",
    "amount_mn",
    "state",
    "concept",
    "filter_date_start",
    "filter_date_end",
    "filter_bank_start",
    "filter_bank_end",
    "filter_include_concept",
];

struct Bank {
    code: String,
    description: String,
    currency: String,
}

struct Cheque {
    source_row: usize,
    bank: String,
    bank_description: String,
    date: String,
    number: String,
    payee: String,
    subjournal: String,
    voucher: String,
    bank_currency: String,
    source_currency: String,
    amount: i128,
    state: String,
    concept: String,
}

pub fn emit(
    cheques_path: &Path,
    bank_accounts_path: &Path,
    date_start: &str,
    date_end: &str,
    bank_start: &str,
    bank_end: &str,
    include_concept: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(date_start) || !comprobantes::valid_date(date_end) {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if date_start > date_end {
        return Err("date start must not be after date end".into());
    }
    validate_bank_code(bank_start)?;
    validate_bank_code(bank_end)?;
    if bank_start > bank_end {
        return Err("bank start must not be after bank end".into());
    }
    let include_concept_setting = include_concept;
    let include_concept = match include_concept_setting {
        "S" => true,
        "N" => false,
        _ => return Err("include-concept must be S or N".into()),
    };

    let mut banks = BTreeMap::new();
    for detail in cuentas_bancos::load_report_accounts(bank_accounts_path)? {
        if detail.code.as_str() < bank_start || detail.code.as_str() > bank_end {
            continue;
        }
        let bank = Bank::from_detail(detail)?;
        banks.insert(bank.code.clone(), bank);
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
    let number_column = column(&headers, "CH_CNUMCHE")?;
    let payee_column = column(&headers, "CH_CNOMCHE")?;
    let subjournal_column = column(&headers, "CH_CSUBDIA")?;
    let voucher_column = column(&headers, "CH_CNUMCOM")?;
    let amount_column = column(&headers, "CH_NIMPOCH")?;
    let source_currency_column = column(&headers, "CH_CCODMON")?;
    let state_column = column(&headers, "CH_CESTADO")?;
    let concept_column = column(&headers, "CH_CCONCEP")?;
    let date_column = column(&headers, "CH_DFECCHE")?;

    let mut cheques = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let source_row = index + 2;
        if record.len() != headers.len() {
            return Err(format!("row {source_row}: wrong number of cheque fields").into());
        }
        if deleted(&record[deleted_column])? {
            continue;
        }
        let bank_code = record[bank_column].trim();
        let Some(bank) = banks.get(bank_code) else {
            continue;
        };
        let date = normalize_date(&record[date_column], source_row)?;
        if date.as_str() < date_start || date.as_str() > date_end {
            continue;
        }
        let amount =
            cents(&record[amount_column]).map_err(|error| format!("row {source_row}: {error}"))?;
        let state = record[state_column].trim().to_owned();
        let suppress_concept = matches!(state.to_ascii_uppercase().as_str(), "E" | "A");
        let concept = if include_concept && !suppress_concept {
            record[concept_column].trim().to_owned()
        } else {
            String::new()
        };
        cheques.push(Cheque {
            source_row,
            bank: bank.code.clone(),
            bank_description: bank.description.clone(),
            date,
            number: record[number_column].trim().to_owned(),
            payee: record[payee_column].trim().to_owned(),
            subjournal: record[subjournal_column].trim().to_owned(),
            voucher: record[voucher_column].trim().to_owned(),
            bank_currency: bank.currency.clone(),
            source_currency: record[source_currency_column].trim().to_owned(),
            amount,
            state,
            concept,
        });
    }
    cheques.sort_by(|left, right| {
        left.bank
            .cmp(&right.bank)
            .then_with(|| left.date.cmp(&right.date))
            .then_with(|| left.source_row.cmp(&right.source_row))
    });

    let mut bank_totals: BTreeMap<String, i128> =
        banks.keys().map(|code| (code.clone(), 0)).collect();
    let mut grand_totals: BTreeMap<String, i128> = banks
        .values()
        .map(|bank| (bank.currency.clone(), 0))
        .collect();
    for cheque in &cheques {
        add_total(
            bank_totals.get_mut(&cheque.bank).unwrap(),
            cheque.amount,
            "bank total",
        )?;
        add_total(
            grand_totals.get_mut(&cheque.bank_currency).unwrap(),
            cheque.amount,
            "grand total",
        )?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[14] = date_start.to_owned();
    criteria[15] = date_end.to_owned();
    criteria[16] = bank_start.to_owned();
    criteria[17] = bank_end.to_owned();
    criteria[18] = include_concept_setting.to_owned();
    writer.write_record(criteria)?;
    for cheque in &cheques {
        write_cheque(&mut writer, cheque)?;
    }
    for (code, amount) in &bank_totals {
        write_total(&mut writer, "bank_total", &banks[code], *amount)?;
    }
    for (currency, amount) in &grand_totals {
        write_total(
            &mut writer,
            "grand_total",
            &Bank {
                code: String::new(),
                description: String::new(),
                currency: currency.clone(),
            },
            *amount,
        )?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

impl Bank {
    fn from_detail(detail: BankAccountDetails) -> Result<Self, Box<dyn Error>> {
        if !matches!(detail.currency.as_str(), "MN" | "US") {
            return Err(format!(
                "bank account {} has unsupported currency {}",
                detail.code, detail.currency
            )
            .into());
        }
        Ok(Self {
            code: detail.code,
            description: detail.description,
            currency: detail.currency,
        })
    }
}

fn normalize_date(value: &str, row: usize) -> Result<String, Box<dyn Error>> {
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

fn validate_bank_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("bank codes must contain one to eight letters or digits".into());
    }
    Ok(())
}

fn add_total(total: &mut i128, amount: i128, label: &str) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| format!("{label} overflow"))?;
    Ok(())
}

fn write_cheque(writer: &mut csv::Writer<Vec<u8>>, cheque: &Cheque) -> Result<(), Box<dyn Error>> {
    let amount = money(cheque.amount);
    let zero = money(0);
    let (amount_us, amount_mn) = if cheque.bank_currency == "US" {
        (amount.as_str(), zero.as_str())
    } else {
        (zero.as_str(), amount.as_str())
    };
    writer.write_record([
        "cheque",
        &cheque.bank,
        &cheque.bank_description,
        &cheque.date,
        &cheque.number,
        &cheque.payee,
        &cheque.subjournal,
        &cheque.voucher,
        &cheque.bank_currency,
        &cheque.source_currency,
        amount_us,
        amount_mn,
        &cheque.state,
        &cheque.concept,
        "",
        "",
        "",
        "",
        "",
    ])?;
    Ok(())
}

fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    bank: &Bank,
    amount: i128,
) -> Result<(), Box<dyn Error>> {
    let amount = money(amount);
    let zero = money(0);
    let (amount_us, amount_mn) = if bank.currency == "US" {
        (amount.as_str(), zero.as_str())
    } else {
        (zero.as_str(), amount.as_str())
    };
    writer.write_record([
        record_type,
        &bank.code,
        &bank.description,
        "",
        "",
        "",
        "",
        "",
        &bank.currency,
        "",
        amount_us,
        amount_mn,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    Ok(())
}
