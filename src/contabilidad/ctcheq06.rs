use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, cuentas_bancos::BankAccountDetails},
    vouchers::{column, deleted},
};
use csv::{StringRecord, Writer};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 38] = [
    "record_type",
    "parity",
    "bank_account",
    "bank_description",
    "bank_name",
    "bank_account_number",
    "bank_currency",
    "ledger_account",
    "cheque_date",
    "cheque_number",
    "cheque_amount",
    "cheque_currency",
    "payee_name",
    "annex_type",
    "annex_code",
    "annex_name",
    "cheque_state",
    "cheque_situation",
    "subjournal",
    "voucher",
    "voucher_date",
    "line_sequence",
    "line_account",
    "line_annex",
    "line_cost_center",
    "line_area",
    "document_type",
    "document_number",
    "reference_type",
    "reference_number",
    "line_memo",
    "currency",
    "side",
    "amount",
    "total_debit",
    "total_credit",
    "filter_cheque_start",
    "filter_cheque_end",
];

const PARITY: &str = "partial";

struct Cheque {
    source_row: usize,
    year: String,
    date: String,
    number: String,
    amount: i128,
    currency: String,
    payee: String,
    annex_type: String,
    annex_code: String,
    annex_name: String,
    state: String,
    situation: String,
    subjournal: String,
    voucher: String,
}

struct JournalLine {
    source_row: usize,
    sequence: String,
    date: String,
    account: String,
    annex: String,
    cost_center: String,
    area: String,
    document_type: String,
    document_number: String,
    reference_type: String,
    reference_number: String,
    memo: String,
    currency: String,
    side: String,
    amount: i128,
}

fn validate_headers(headers: &StringRecord, label: &str) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{label} has empty or duplicate columns").into());
    }
    Ok(())
}

fn optional_column(headers: &StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn cell<'a>(row: &'a StringRecord, column: Option<usize>) -> &'a str {
    column.and_then(|index| row.get(index)).unwrap_or("")
}

fn normalize_date(value: &str, row: usize) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    let date = if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        value.to_owned()
    };
    if !comprobantes::valid_date(&date) {
        return Err(format!("row {row}: invalid date {value}").into());
    }
    Ok(date)
}

fn read_cheques(
    path: &Path,
    account: &BankAccountDetails,
    start: &str,
    end: &str,
    annexes: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<Vec<Cheque>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers, "cheque CSV")?;
    let deleted_column = column(&headers, "_deleted")?;
    let bank_column = column(&headers, "CH_CNUMCTA")?;
    let date_column = column(&headers, "CH_DFECCHE")?;
    let number_column = column(&headers, "CH_CNUMCHE")?;
    let amount_column = column(&headers, "CH_NIMPOCH")?;
    let currency_column = column(&headers, "CH_CCODMON")?;
    let payee_column = column(&headers, "CH_CNOMCHE")?;
    let annex_type_column = column(&headers, "CH_CVANEXO")?;
    let annex_code_column = column(&headers, "CH_CCODIGO")?;
    let state_column = column(&headers, "CH_CESTADO")?;
    let situation_column = column(&headers, "CH_CSITUAC")?;
    let subjournal_column = column(&headers, "CH_CSUBDIA")?;
    let voucher_column = column(&headers, "CH_CNUMCOM")?;
    let mut account_cheques = Vec::new();
    let mut has_start = false;
    let mut has_end = false;

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of cheque fields").into());
        }
        if deleted(&row[deleted_column])? || row[bank_column].trim() != account.code {
            continue;
        }
        let number = row[number_column].trim().to_owned();
        has_start |= number == start;
        has_end |= number == end;
        let raw_annex_type = row[annex_type_column].trim().to_owned();
        let raw_annex_code = row[annex_code_column].trim().to_owned();
        let annex_name = if raw_annex_type.is_empty() && raw_annex_code.is_empty() {
            String::new()
        } else {
            annexes
                .get(&(raw_annex_type.clone(), raw_annex_code.clone()))
                .ok_or_else(|| {
                    format!(
                        "row {row_number}: unknown cheque annex {raw_annex_type}/{raw_annex_code}"
                    )
                })?
                .name
                .clone()
        };
        let date = normalize_date(&row[date_column], row_number)?;
        let amount =
            cents(&row[amount_column]).map_err(|error| format!("row {row_number}: {error}"))?;
        let year = date.get(..4).unwrap_or("").to_owned();
        account_cheques.push(Cheque {
            source_row: row_number,
            year,
            date,
            number,
            amount,
            currency: row[currency_column].trim().to_owned(),
            payee: row[payee_column].trim_end().to_owned(),
            annex_type: raw_annex_type,
            annex_code: raw_annex_code,
            annex_name,
            state: row[state_column].trim().to_owned(),
            situation: row[situation_column].trim().to_owned(),
            subjournal: row[subjournal_column].trim().to_owned(),
            voucher: row[voucher_column].trim().to_owned(),
        });
    }

    if !has_start {
        return Err(format!(
            "starting cheque {start} does not exist for bank account {}",
            account.code
        )
        .into());
    }
    if !has_end {
        return Err(format!(
            "ending cheque {end} does not exist for bank account {}",
            account.code
        )
        .into());
    }
    let mut selected: Vec<_> = account_cheques
        .into_iter()
        .filter(|cheque| cheque.number.as_str() >= start && cheque.number.as_str() <= end)
        .collect();
    selected.sort_by(|left, right| {
        left.year
            .cmp(&right.year)
            .then_with(|| left.number.cmp(&right.number))
            .then_with(|| left.source_row.cmp(&right.source_row))
    });
    Ok(selected)
}

fn read_journal(
    path: &Path,
    selected: &HashSet<(String, String)>,
) -> Result<BTreeMap<(String, String), Vec<JournalLine>>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new().flexible(true).from_path(path)?;
    let headers = reader.headers()?.clone();
    validate_headers(&headers, "journal CSV")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let date_column = column(&headers, "date")?;
    let sequence_column = optional_column(&headers, "sequence");
    let account_column = column(&headers, "account")?;
    let annex_column = optional_column(&headers, "annex");
    let cost_center_column = optional_column(&headers, "cost_center");
    let area_column = optional_column(&headers, "area");
    let document_type_column = optional_column(&headers, "document_type");
    let document_number_column = optional_column(&headers, "document_number");
    let reference_type_column = optional_column(&headers, "document_reference_2_type");
    let reference_number_column = optional_column(&headers, "document_reference_2_number");
    let memo_column = optional_column(&headers, "memo");
    let currency_column = column(&headers, "currency")?;
    let side_column = column(&headers, "side")?;
    let amount_column = column(&headers, "amount")?;
    let mut vouchers: BTreeMap<(String, String), Vec<JournalLine>> = BTreeMap::new();

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of journal fields").into());
        }
        let key = (
            row[subjournal_column].trim().to_owned(),
            row[voucher_column].trim().to_owned(),
        );
        if !selected.contains(&key) {
            continue;
        }
        let date = row[date_column].trim().to_owned();
        if !comprobantes::valid_date(&date) {
            return Err(format!("row {row_number}: invalid voucher date {date}").into());
        }
        let side = match row[side_column].trim() {
            "D" | "+" => "D",
            "H" | "-" => "H",
            value => {
                return Err(format!("row {row_number}: invalid debit/credit side {value}").into());
            }
        };
        let currency = row[currency_column].trim();
        if currency.is_empty() {
            return Err(format!("row {row_number}: missing voucher currency").into());
        }
        let amount =
            cents(&row[amount_column]).map_err(|error| format!("row {row_number}: {error}"))?;
        vouchers.entry(key).or_default().push(JournalLine {
            source_row: row_number,
            sequence: cell(&row, sequence_column).trim().to_owned(),
            date,
            account: row[account_column].trim().to_owned(),
            annex: cell(&row, annex_column).trim().to_owned(),
            cost_center: cell(&row, cost_center_column).trim().to_owned(),
            area: cell(&row, area_column).trim().to_owned(),
            document_type: cell(&row, document_type_column).trim().to_owned(),
            document_number: cell(&row, document_number_column).trim().to_owned(),
            reference_type: cell(&row, reference_type_column).trim().to_owned(),
            reference_number: cell(&row, reference_number_column).trim().to_owned(),
            memo: cell(&row, memo_column).trim_end().to_owned(),
            currency: currency.to_owned(),
            side: side.to_owned(),
            amount,
        });
    }
    for lines in vouchers.values_mut() {
        lines.sort_by_key(|line| line.source_row);
    }
    Ok(vouchers)
}

fn add_total(total: &mut i128, amount: i128, row: usize) -> Result<(), Box<dyn Error>> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| format!("row {row}: voucher total overflow"))?;
    Ok(())
}

fn output_row(kind: &str, bank: &BankAccountDetails, cheque: Option<&Cheque>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    set(&mut row, "record_type", kind);
    set(&mut row, "parity", PARITY);
    set(&mut row, "bank_account", &bank.code);
    set(&mut row, "bank_description", &bank.description);
    set(&mut row, "bank_name", &bank.bank_name);
    set(&mut row, "bank_account_number", &bank.account_number);
    set(&mut row, "bank_currency", &bank.currency);
    set(&mut row, "ledger_account", &bank.ledger_account);
    if let Some(cheque) = cheque {
        set(&mut row, "cheque_date", &cheque.date);
        set(&mut row, "cheque_number", &cheque.number);
        set(&mut row, "cheque_amount", &money(cheque.amount));
        set(&mut row, "cheque_currency", &cheque.currency);
        set(&mut row, "payee_name", &cheque.payee);
        set(&mut row, "annex_type", &cheque.annex_type);
        set(&mut row, "annex_code", &cheque.annex_code);
        set(&mut row, "annex_name", &cheque.annex_name);
        set(&mut row, "cheque_state", &cheque.state);
        set(&mut row, "cheque_situation", &cheque.situation);
        set(&mut row, "subjournal", &cheque.subjournal);
        set(&mut row, "voucher", &cheque.voucher);
    }
    row
}

fn set(row: &mut [String], name: &str, value: &str) {
    let index = HEADERS
        .iter()
        .position(|header| *header == name)
        .expect("output field is declared in HEADERS");
    row[index] = value.to_owned();
}

fn write_journal_lines(
    writer: &mut Writer<Vec<u8>>,
    bank: &BankAccountDetails,
    cheque: &Cheque,
    lines: &[JournalLine],
) -> Result<(), Box<dyn Error>> {
    let voucher_date = lines.first().map(|line| line.date.as_str()).unwrap_or("");
    if lines.iter().any(|line| line.date != voucher_date) {
        return Err(format!(
            "cheque {} links to voucher {}/{} with inconsistent dates",
            cheque.number, cheque.subjournal, cheque.voucher
        )
        .into());
    }
    let mut totals: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    for line in lines {
        let mut row = output_row("detail", bank, Some(cheque));
        set(&mut row, "voucher_date", voucher_date);
        set(&mut row, "line_sequence", &line.sequence);
        set(&mut row, "line_account", &line.account);
        set(&mut row, "line_annex", &line.annex);
        set(&mut row, "line_cost_center", &line.cost_center);
        set(&mut row, "line_area", &line.area);
        set(&mut row, "document_type", &line.document_type);
        set(&mut row, "document_number", &line.document_number);
        set(&mut row, "reference_type", &line.reference_type);
        set(&mut row, "reference_number", &line.reference_number);
        set(&mut row, "line_memo", &line.memo);
        set(&mut row, "currency", &line.currency);
        set(&mut row, "side", &line.side);
        set(&mut row, "amount", &money(line.amount));
        writer.write_record(row)?;
        let total = totals.entry(line.currency.clone()).or_default();
        let side_total = if line.side == "D" {
            &mut total.0
        } else {
            &mut total.1
        };
        add_total(side_total, line.amount, line.source_row)?;
    }
    for (currency, (debit, credit)) in totals {
        let mut row = output_row("total", bank, Some(cheque));
        set(&mut row, "voucher_date", voucher_date);
        set(&mut row, "currency", &currency);
        set(&mut row, "total_debit", &money(debit));
        set(&mut row, "total_credit", &money(credit));
        writer.write_record(row)?;
    }
    Ok(())
}

pub fn emit(
    cheques_path: &Path,
    bank_accounts_path: &Path,
    journal_path: &Path,
    annexes_path: &Path,
    account_code: &str,
    cheque_start: &str,
    cheque_end: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_code = account_code.trim();
    let cheque_start = cheque_start.trim();
    let cheque_end = cheque_end.trim();
    if account_code.is_empty() || account_code.len() > 8 {
        return Err("bank account code must contain one to eight characters".into());
    }
    for (label, number) in [("starting", cheque_start), ("ending", cheque_end)] {
        if number.is_empty() || number.len() > 10 {
            return Err(format!("{label} cheque number must contain one to ten characters").into());
        }
    }
    if cheque_start > cheque_end {
        return Err("starting cheque number must not be after ending cheque number".into());
    }
    let account = crate::contabilidad::cuentas_bancos::load_report_accounts(bank_accounts_path)?
        .into_iter()
        .find(|account| account.code == account_code)
        .ok_or_else(|| format!("bank account {account_code} does not exist"))?;
    let annexes = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let cheques = read_cheques(cheques_path, &account, cheque_start, cheque_end, &annexes)?;
    let voucher_keys: HashSet<_> = cheques
        .iter()
        .map(|cheque| (cheque.subjournal.clone(), cheque.voucher.clone()))
        .collect();
    let journal = read_journal(journal_path, &voucher_keys)?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = output_row("criteria", &account, None);
    set(&mut criteria, "filter_cheque_start", cheque_start);
    set(&mut criteria, "filter_cheque_end", cheque_end);
    writer.write_record(criteria)?;
    for cheque in &cheques {
        let lines = journal
            .get(&(cheque.subjournal.clone(), cheque.voucher.clone()))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut row = output_row("cheque", &account, Some(cheque));
        if let Some(line) = lines.first() {
            set(&mut row, "voucher_date", &line.date);
        }
        writer.write_record(row)?;
        write_journal_lines(&mut writer, &account, cheque, lines)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
