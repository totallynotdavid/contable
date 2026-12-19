use crate::{
    contabilidad::{
        comprobantes::{self, JournalAmounts},
        cuentas_bancos,
        importes::money,
        plan_de_cuentas, tipos_documento,
    },
    vouchers::{self, column},
};
use std::{
    collections::HashMap,
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) const HEADERS: [&str; 13] = [
    "bank",
    "month",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "currency",
    "side",
    "document_type",
    "document_number",
    "document_date",
    "amount",
];

pub struct Correction {
    pub bank: String,
    pub month: String,
    pub date: String,
    pub subjournal: String,
    pub voucher: String,
    pub sequence: String,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<String>,
}

struct Movement {
    bank: String,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    account: String,
    currency: String,
    side: String,
    document_type: String,
    document_number: String,
    document_date: String,
    amount: i128,
}

impl Movement {
    fn sort_key(&self) -> (&str, &str, &str, &str, &str, &str) {
        (
            &self.bank,
            &self.date,
            &self.subjournal,
            &self.voucher,
            &self.sequence,
            &self.account,
        )
    }

    fn write(&self, month: &str, writer: &mut csv::Writer<impl Write>) -> Result<(), csv::Error> {
        writer.write_record([
            self.bank.as_str(),
            month,
            self.date.as_str(),
            self.subjournal.as_str(),
            self.voucher.as_str(),
            self.sequence.as_str(),
            self.account.as_str(),
            self.currency.as_str(),
            self.side.as_str(),
            self.document_type.as_str(),
            self.document_number.as_str(),
            self.document_date.as_str(),
            &money(self.amount),
        ])
    }
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !crate::contabilidad::comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}

fn bank_accounts_by_ledger(
    bank_accounts_path: &Path,
    chart: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<HashMap<String, Vec<(String, String)>>, Box<dyn Error>> {
    let mut by_ledger = HashMap::new();
    for (ledger_account, references) in cuentas_bancos::load_by_ledger_account(bank_accounts_path)?
    {
        let Some(settings) = chart.get(&ledger_account) else {
            continue;
        };
        if !settings.bank_reconciliation {
            continue;
        }
        by_ledger.insert(ledger_account, references);
    }
    Ok(by_ledger)
}

pub fn acumular(
    journal_path: &Path,
    accounts_path: &Path,
    bank_accounts_path: &Path,
    document_types_path: &Path,
    month: &str,
    cost_centers_path: Option<&Path>,
    annexes_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    if !comprobantes::run(
        journal_path,
        accounts_path,
        false,
        cost_centers_path,
        annexes_path,
        Some(document_types_path),
        None,
        io::sink(),
    )? {
        return Err("journal contains an unbalanced voucher".into());
    }

    let chart_data = fs::read(accounts_path)?;
    let chart = plan_de_cuentas::load_account_settings(&chart_data)?;
    let banks_by_ledger = bank_accounts_by_ledger(bank_accounts_path, &chart)?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = headers.iter().position(|name| name == "currency");
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let document_type = headers.iter().position(|name| name == "document_type");
    let document_number = headers.iter().position(|name| name == "document_number");
    let sequence = headers.iter().position(|name| name == "sequence");
    let document_date = headers.iter().position(|name| name == "document_date");
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut movements = Vec::new();
    let mut line_sequences: HashMap<(String, String, String), usize> = HashMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let voucher_key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        );
        let line_sequence = line_sequences.entry(voucher_key).or_default();
        *line_sequence += 1;
        let fallback_sequence = *line_sequence;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let voucher_date = &row[date];
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if &voucher_date[..7] != month {
            continue;
        }
        let account_code = &row[account];
        let settings = chart
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !settings.bank_reconciliation {
            continue;
        }
        let references = banks_by_ledger.get(account_code).ok_or_else(|| {
            format!("row {row_number}: bank account mapping is missing for ledger account {account_code}")
        })?;
        let [(bank, bank_currency)] = references.as_slice() else {
            return Err(format!(
                "row {row_number}: ledger account {account_code} maps to multiple bank accounts"
            )
            .into());
        };
        if !matches!(bank_currency.as_str(), "MN" | "US") {
            return Err(format!(
                "row {row_number}: bank account {bank} has invalid currency {bank_currency:?}"
            )
            .into());
        }
        if !amounts.has_amount_for_currency(&row, bank_currency) {
            let other_currency = if bank_currency == "MN" { "US" } else { "MN" };
            let journal_currency = if amounts.has_amount_for_currency(&row, other_currency) {
                other_currency.to_owned()
            } else {
                currency
                    .map(|column| row[column].to_owned())
                    .unwrap_or_default()
            };
            if journal_currency.is_empty() {
                return Err(format!(
                    "row {row_number}: journal has no amount for bank account {bank} currency {bank_currency}"
                )
                .into());
            }
            return Err(format!(
                "row {row_number}: journal currency {} differs from bank account {bank} currency {bank_currency}; conversion is unavailable",
                journal_currency
            )
            .into());
        }

        let document_type = document_type
            .ok_or_else(|| format!("row {row_number}: journal is missing document_type column"))?;
        let document_number = document_number.ok_or_else(|| {
            format!("row {row_number}: journal is missing document_number column")
        })?;
        let document_code = &row[document_type];
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_code) {
            return Err(format!(
                "row {row_number}: unsupported bank document type {document_code}"
            )
            .into());
        }
        let document_side = document_sides.get(document_code).ok_or_else(|| {
            format!("row {row_number}: missing Table 15 document type {document_code}")
        })?;
        let normalized_side = match &row[side] {
            "D" | "+" => "D",
            "H" | "-" => "H",
            _ => return Err(format!("row {row_number}: invalid journal side").into()),
        };
        if normalized_side != document_side {
            return Err(format!(
                "row {row_number}: journal side differs from Table 15 side for {document_code}"
            )
            .into());
        }
        if row[document_number].is_empty() {
            return Err(format!("row {row_number}: document number is required").into());
        }
        let date_of_document = document_date
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !date_of_document.is_empty() && !comprobantes::valid_date(&date_of_document) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        let amount = amounts
            .amount_for_currency_if_present(&row, bank_currency, row_number)?
            .ok_or_else(|| format!("row {row_number}: journal amount is missing"))?;
        if amount <= 0 {
            return Err(format!("row {row_number}: amount must be greater than zero").into());
        }

        movements.push(Movement {
            bank: bank.clone(),
            date: voucher_date.to_owned(),
            subjournal: row[subjournal].to_owned(),
            voucher: row[voucher].to_owned(),
            sequence: sequence
                .map(|index| row[index].to_owned())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| format!("{fallback_sequence:04}")),
            account: account_code.to_owned(),
            currency: bank_currency.clone(),
            side: normalized_side.to_owned(),
            document_type: document_code.to_owned(),
            document_number: row[document_number].to_owned(),
            document_date: date_of_document,
            amount,
        });
    }

    movements.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for movement in movements {
        movement.write(month, &mut writer)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn corregir(
    path: &Path,
    document_types_path: &Path,
    correction: &Correction,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(&correction.month)?;
    if !comprobantes::valid_date(&correction.date)
        || correction.date.get(..7) != Some(correction.month.as_str())
    {
        return Err("voucher date must be a valid date in the selected month".into());
    }
    if [
        correction.bank.as_str(),
        correction.subjournal.as_str(),
        correction.voucher.as_str(),
        correction.sequence.as_str(),
    ]
    .iter()
    .any(|value| value.is_empty())
    {
        return Err("accounting movement key fields cannot be empty".into());
    }
    if correction.document_type.is_none()
        && correction.document_number.is_none()
        && correction.document_date.is_none()
    {
        return Err("at least one document field must change".into());
    }
    if correction
        .document_number
        .as_deref()
        .is_some_and(str::is_empty)
    {
        return Err("document number cannot be empty".into());
    }
    if correction
        .document_date
        .as_deref()
        .is_some_and(|date| !date.is_empty() && !comprobantes::valid_date(date))
    {
        return Err("document date must be empty or a valid YYYY-MM-DD date".into());
    }
    if correction
        .document_type
        .as_deref()
        .is_some_and(|document_type| {
            !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type)
        })
    {
        return Err("unsupported bank document type".into());
    }

    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("invalid accounting bank movement columns".into());
    }
    let mut entries = Vec::new();
    let mut found = false;
    for record in reader.records() {
        let mut row: Vec<String> = record?.iter().map(str::to_owned).collect();
        if row[0] == correction.bank
            && row[1] == correction.month
            && row[2] == correction.date
            && row[3] == correction.subjournal
            && row[4] == correction.voucher
            && row[5] == correction.sequence
        {
            if found {
                return Err("accounting movement key is not unique".into());
            }
            let mut changed = false;
            if let Some(document_type) = &correction.document_type {
                let side = document_sides
                    .get(document_type)
                    .ok_or_else(|| format!("unknown Table 15 document type {document_type}"))?;
                if row[8] != *side {
                    return Err(format!(
                        "document type {document_type} side {side} differs from accounting side {}",
                        row[8]
                    )
                    .into());
                }
                changed |= row[9] != *document_type;
                row[9] = document_type.clone();
            }
            if let Some(document_number) = &correction.document_number {
                changed |= row[10] != *document_number;
                row[10] = document_number.clone();
            }
            if let Some(document_date) = &correction.document_date {
                changed |= row[11] != *document_date;
                row[11] = document_date.clone();
            }
            if !changed {
                return Err("at least one document field must change".into());
            }
            found = true;
        }
        entries.push(row);
    }
    if !found {
        return Err("accounting bank movement was not found".into());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in entries {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn eliminar(path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;

    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("invalid accounting bank movement columns".into());
    }

    let mut remaining = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        let row_month = &row[1];
        validate_month(row_month)
            .map_err(|_| format!("row {row_number}: invalid accounting movement month"))?;
        if !comprobantes::valid_date(&row[2]) || row[2].get(..7) != Some(row_month) {
            return Err(
                format!("row {row_number}: voucher date does not match accounting month").into(),
            );
        }
        if row_month != month {
            remaining.push(row.iter().map(str::to_owned).collect::<Vec<_>>());
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in remaining {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}
