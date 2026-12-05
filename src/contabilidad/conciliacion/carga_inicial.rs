use crate::{
    contabilidad::{comprobantes::valid_date, cuentas_bancos, tipos_documento},
    vouchers::{cents, money},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 14] = [
    "bank",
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
    "description",
    "amount",
    "status",
];
const SUBJOURNAL: &str = "90";
const PENDING: &str = "P";

type Key = (String, String, String);

pub struct EntryInput {
    pub bank: String,
    pub date: String,
    pub voucher: String,
    pub sequence: String,
    pub document_type: String,
    pub document_number: String,
    pub document_date: String,
    pub description: String,
    pub amount: String,
}

struct Entry {
    date: String,
    account: String,
    currency: String,
    side: String,
    document_type: String,
    document_number: String,
    document_date: String,
    description: String,
    amount: i128,
}

pub(super) struct ComparisonMovement {
    pub(super) date: String,
    pub(super) voucher: String,
    pub(super) sequence: String,
    pub(super) account: String,
    pub(super) currency: String,
    pub(super) side: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) document_date: String,
    pub(super) amount: i128,
}

fn digits(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn validate_date(date: &str) -> Result<(), Box<dyn Error>> {
    if !valid_date(date) {
        return Err(format!("invalid accounting date {date:?}").into());
    }
    let next_day = date[8..].parse::<u32>()? + 1;
    if valid_date(&format!("{}{next_day:02}", &date[..8])) {
        return Err(format!("accounting date {date} is not a month end").into());
    }
    Ok(())
}

fn validate_key(date: &str, voucher: &str, sequence: &str) -> Result<(), Box<dyn Error>> {
    validate_date(date)?;
    if !digits(voucher, 6) || &voucher[2..] == "0000" {
        return Err(format!(
            "voucher {voucher:?} must be the two-digit month and a counter from 0001 to 9999"
        )
        .into());
    }
    if voucher[..2] != date[5..7] {
        return Err(format!(
            "voucher {voucher} must start with accounting month {}",
            &date[5..7]
        )
        .into());
    }
    if !digits(sequence, 4) || sequence == "0000" {
        return Err(format!("sequence {sequence:?} must be four digits from 0001 to 9999").into());
    }
    Ok(())
}

fn validate_document(
    date: &str,
    document_type: &str,
    document_number: &str,
    document_date: &str,
    amount: &str,
) -> Result<i128, Box<dyn Error>> {
    if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type) {
        return Err(format!("unsupported bank document type {document_type:?}").into());
    }
    if document_number.trim().is_empty() {
        return Err("document number is required".into());
    }
    if !valid_date(document_date) {
        return Err(format!("invalid document date {document_date:?}").into());
    }
    if document_date > date {
        return Err(
            format!("document date {document_date} is after accounting date {date}").into(),
        );
    }
    let amount = cents(amount).map_err(|error| format!("amount {amount:?}: {error}"))?;
    if amount <= 0 {
        return Err("amount must be greater than zero".into());
    }
    Ok(amount)
}

fn parse_row(record: &csv::StringRecord) -> Result<(Key, Entry), Box<dyn Error>> {
    let field = |index: usize| record[index].to_owned();
    validate_key(&record[1], &record[3], &record[4])?;
    if &record[2] != SUBJOURNAL {
        return Err(format!("subjournal must be {SUBJOURNAL}").into());
    }
    if record[0].is_empty() || record[5].is_empty() {
        return Err("bank and account are required".into());
    }
    if !matches!(&record[6], "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(&record[7], "D" | "H") {
        return Err("side must be D or H".into());
    }
    let amount = validate_document(&record[1], &record[8], &record[9], &record[10], &record[12])?;
    if &record[13] != PENDING {
        return Err(format!("status must be {PENDING}").into());
    }
    Ok((
        (field(0), field(3), field(4)),
        Entry {
            date: field(1),
            account: field(5),
            currency: field(6),
            side: field(7),
            document_type: field(8),
            document_number: field(9),
            document_date: field(10),
            description: field(11),
            amount,
        },
    ))
}

fn read(path: &Path) -> Result<BTreeMap<Key, Entry>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!(
            "initial reconciliation columns must be {}",
            HEADERS.join(",")
        )
        .into());
    }
    let mut entries = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let (key, entry) =
            parse_row(&record?).map_err(|error| format!("row {row_number}: {error}"))?;
        insert(&mut entries, key, entry).map_err(|error| format!("row {row_number}: {error}"))?;
    }
    Ok(entries)
}

pub(super) fn para_comparar(
    path: &Path,
    bank: &str,
) -> Result<Vec<ComparisonMovement>, Box<dyn Error>> {
    Ok(read(path)?
        .into_iter()
        .filter_map(|((entry_bank, voucher, sequence), entry)| {
            (entry_bank == bank).then_some(ComparisonMovement {
                date: entry.date,
                voucher,
                sequence,
                account: entry.account,
                currency: entry.currency,
                side: entry.side,
                document_type: entry.document_type,
                document_number: entry.document_number,
                document_date: entry.document_date,
                amount: entry.amount,
            })
        })
        .collect())
}

fn insert(
    entries: &mut BTreeMap<Key, Entry>,
    key: Key,
    entry: Entry,
) -> Result<(), Box<dyn Error>> {
    if entries.contains_key(&key) {
        return Err(format!(
            "duplicate initial reconciliation entry {}/{}/{}",
            key.0, key.1, key.2
        )
        .into());
    }
    if let Some((_, other)) = entries
        .iter()
        .find(|((bank, _, _), other)| *bank == key.0 && other.date != entry.date)
    {
        return Err(format!(
            "bank {} already has initial entries dated {}",
            key.0, other.date
        )
        .into());
    }
    entries.insert(key, entry);
    Ok(())
}

fn derive(
    input: &EntryInput,
    bank_accounts_path: &Path,
    document_types_path: &Path,
) -> Result<(Key, Entry), Box<dyn Error>> {
    validate_key(&input.date, &input.voucher, &input.sequence)?;
    let amount = validate_document(
        &input.date,
        &input.document_type,
        &input.document_number,
        &input.document_date,
        &input.amount,
    )?;
    let (account, currency) = cuentas_bancos::ledger_account(bank_accounts_path, &input.bank)?
        .ok_or_else(|| format!("unknown bank account {}", input.bank))?;
    if account.is_empty() {
        return Err(format!("bank account {} has no ledger account", input.bank).into());
    }
    if !matches!(currency.as_str(), "MN" | "US") {
        return Err(format!(
            "bank account {} has invalid currency {currency:?}",
            input.bank
        )
        .into());
    }
    let side = tipos_documento::load_bank_sides(document_types_path)?
        .remove(&input.document_type)
        .ok_or_else(|| format!("missing Table 15 document type {}", input.document_type))?;
    Ok((
        (
            input.bank.clone(),
            input.voucher.clone(),
            input.sequence.clone(),
        ),
        Entry {
            date: input.date.clone(),
            account,
            currency,
            side,
            document_type: input.document_type.clone(),
            document_number: input.document_number.clone(),
            document_date: input.document_date.clone(),
            description: input.description.clone(),
            amount,
        },
    ))
}

fn row((bank, voucher, sequence): &Key, entry: &Entry) -> [String; 14] {
    [
        bank.as_str(),
        &entry.date,
        SUBJOURNAL,
        voucher,
        sequence,
        &entry.account,
        &entry.currency,
        &entry.side,
        &entry.document_type,
        &entry.document_number,
        &entry.document_date,
        &entry.description,
        &money(entry.amount),
        PENDING,
    ]
    .map(str::to_owned)
}

fn write(
    rows: impl IntoIterator<Item = [String; 14]>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_all(entries: &BTreeMap<Key, Entry>, out: impl Write) -> Result<(), Box<dyn Error>> {
    write(entries.iter().map(|(key, entry)| row(key, entry)), out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.to_lowercase();
    write(
        read(path)?
            .iter()
            .map(|(key, entry)| row(key, entry))
            .filter(|row| {
                row.iter()
                    .any(|value| value.to_lowercase().contains(&query))
            }),
        out,
    )
}

pub fn reportar(
    path: &Path,
    bank_start: &str,
    bank_end: &str,
    date_start: &str,
    date_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }
    if !valid_date(date_start) || !valid_date(date_end) || date_start > date_end {
        return Err("date range must contain ordered valid dates".into());
    }

    let entries = read(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (key, entry) in entries {
        if key.0.as_str() < bank_start
            || key.0.as_str() > bank_end
            || entry.date.as_str() < date_start
            || entry.date.as_str() > date_end
        {
            continue;
        }
        writer.write_record(row(&key, &entry))?;
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    bank_accounts_path: &Path,
    document_types_path: &Path,
    input: &EntryInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = read(path)?;
    let (key, entry) = derive(input, bank_accounts_path, document_types_path)?;
    insert(&mut entries, key, entry)?;
    write_all(&entries, out)
}

pub fn modificar(
    path: &Path,
    bank_accounts_path: &Path,
    document_types_path: &Path,
    input: &EntryInput,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = read(path)?;
    let (key, entry) = derive(input, bank_accounts_path, document_types_path)?;
    if entries.remove(&key).is_none() {
        return Err(format!(
            "initial reconciliation entry {}/{}/{} not found",
            key.0, key.1, key.2
        )
        .into());
    }
    insert(&mut entries, key, entry)?;
    write_all(&entries, out)
}

pub fn eliminar(
    path: &Path,
    bank: &str,
    voucher: &str,
    sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = read(path)?;
    let key = (bank.to_owned(), voucher.to_owned(), sequence.to_owned());
    if entries.remove(&key).is_none() {
        return Err(
            format!("initial reconciliation entry {bank}/{voucher}/{sequence} not found").into(),
        );
    }
    write_all(&entries, out)
}
