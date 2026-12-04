use crate::{
    contabilidad::{comprobantes, cuentas_bancos, plan_de_cuentas, tipos_documento},
    vouchers::{cents, column, money},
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
        if settings.bank_reconciliation != "S" {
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
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let document_type = headers.iter().position(|name| name == "document_type");
    let document_number = headers.iter().position(|name| name == "document_number");
    let sequence = headers.iter().position(|name| name == "sequence");
    let document_date = headers.iter().position(|name| name == "document_date");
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
        if settings.bank_reconciliation != "S" {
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
        if row[currency] != *bank_currency {
            return Err(format!(
                "row {row_number}: journal currency {} differs from bank account {bank} currency {bank_currency}; conversion is unavailable",
                &row[currency]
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
        let amount = cents(&row[amount])
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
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
