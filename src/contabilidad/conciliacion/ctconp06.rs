use super::{
    ctconp04,
    proceso::{MANUAL_PAIR_HEADERS, REPORT_HEADERS},
};
use std::{collections::HashSet, error::Error, io::Write, path::Path};

#[derive(Clone)]
struct Pair {
    bank: String,
    statement: String,
    statement_item: String,
    accounting_subjournal: String,
    accounting_voucher: String,
    accounting_sequence: String,
}

impl Pair {
    fn from_record(record: &csv::StringRecord, row_number: usize) -> Result<Self, Box<dyn Error>> {
        let pair = Self {
            bank: record[0].to_owned(),
            statement: record[1].to_owned(),
            statement_item: record[2].to_owned(),
            accounting_subjournal: record[3].to_owned(),
            accounting_voucher: record[4].to_owned(),
            accounting_sequence: record[5].to_owned(),
        };
        pair.validate(row_number)?;
        Ok(pair)
    }

    fn validate(&self, row_number: usize) -> Result<(), Box<dyn Error>> {
        for (name, value) in [
            ("bank", self.bank.as_str()),
            ("statement", self.statement.as_str()),
            ("statement_item", self.statement_item.as_str()),
            ("accounting_subjournal", self.accounting_subjournal.as_str()),
            ("accounting_voucher", self.accounting_voucher.as_str()),
            ("accounting_sequence", self.accounting_sequence.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(format!("row {row_number}: {name} is required").into());
            }
        }
        Ok(())
    }

    fn write(&self, writer: &mut csv::Writer<impl Write>) -> Result<(), csv::Error> {
        writer.write_record([
            self.bank.as_str(),
            self.statement.as_str(),
            self.statement_item.as_str(),
            self.accounting_subjournal.as_str(),
            self.accounting_voucher.as_str(),
            self.accounting_sequence.as_str(),
        ])
    }
}

fn read(path: Option<&Path>) -> Result<Vec<Pair>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(MANUAL_PAIR_HEADERS) {
        return Err("invalid manual reconciliation pair columns".into());
    }
    let mut pairs = Vec::new();
    for (index, record) in reader.records().enumerate() {
        pairs.push(Pair::from_record(&record?, index + 2)?);
    }
    validate_pairs(&pairs)?;
    Ok(pairs)
}

fn validate_pairs(pairs: &[Pair]) -> Result<(), Box<dyn Error>> {
    let mut statement_items = HashSet::new();
    let mut accounting_movements = HashSet::new();
    let mut scope = None;
    for (index, pair) in pairs.iter().enumerate() {
        let row_number = index + 2;
        let pair_scope = (&pair.bank, &pair.statement);
        if scope.is_some_and(|scope| scope != pair_scope) {
            return Err(format!(
                "row {row_number}: a manual-pairs CSV can contain only one bank statement"
            )
            .into());
        }
        scope = Some(pair_scope);
        if !statement_items.insert(pair.statement_item.as_str()) {
            return Err(format!(
                "row {row_number}: statement item {} is selected more than once",
                pair.statement_item
            )
            .into());
        }
        let accounting_key = (
            pair.accounting_subjournal.as_str(),
            pair.accounting_voucher.as_str(),
            pair.accounting_sequence.as_str(),
        );
        if !accounting_movements.insert(accounting_key) {
            return Err(format!(
                "row {row_number}: accounting movement {}/{}/{} is selected more than once",
                pair.accounting_subjournal, pair.accounting_voucher, pair.accounting_sequence
            )
            .into());
        }
    }
    Ok(())
}

fn write(pairs: &[Pair], mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(MANUAL_PAIR_HEADERS)?;
    for pair in pairs {
        pair.write(&mut writer)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_scope(pairs: &[Pair], bank: &str, statement: &str) -> Result<(), Box<dyn Error>> {
    if let Some(pair) = pairs.first() {
        if pair.bank != bank || pair.statement != statement {
            return Err(format!(
                "manual-pairs CSV is for {}/{}, not {bank}/{statement}",
                pair.bank, pair.statement
            )
            .into());
        }
    }
    Ok(())
}

pub fn seleccionar(
    path: Option<&Path>,
    bank: &str,
    statement: &str,
    statement_item: &str,
    accounting_subjournal: &str,
    accounting_voucher: &str,
    accounting_sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut pairs = read(path)?;
    validate_scope(&pairs, bank, statement)?;
    let pair = Pair {
        bank: bank.to_owned(),
        statement: statement.to_owned(),
        statement_item: statement_item.to_owned(),
        accounting_subjournal: accounting_subjournal.to_owned(),
        accounting_voucher: accounting_voucher.to_owned(),
        accounting_sequence: accounting_sequence.to_owned(),
    };
    pair.validate(pairs.len() + 2)?;
    pairs.push(pair);
    validate_pairs(&pairs)?;
    write(&pairs, out)
}

pub fn deseleccionar(
    path: &Path,
    bank: &str,
    statement: &str,
    statement_item: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut pairs = read(Some(path))?;
    validate_scope(&pairs, bank, statement)?;
    let original_len = pairs.len();
    pairs.retain(|pair| pair.statement_item != statement_item);
    if pairs.len() == original_len {
        return Err(format!(
            "statement item {statement_item} has no manual selection in {bank}/{statement}"
        )
        .into());
    }
    write(&pairs, out)
}

pub fn listar(
    path: &Path,
    bank: &str,
    statement: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let pairs = read(Some(path))?;
    validate_scope(&pairs, bank, statement)?;
    write(&pairs, out)
}

pub fn buscar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("search text cannot be empty".into());
    }
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(REPORT_HEADERS) {
        return Err("invalid reconciliation comparison columns".into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    for record in reader.records() {
        let record = record?;
        if record
            .iter()
            .any(|field| field.to_lowercase().contains(&needle))
        {
            writer.write_record(&record)?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn comparar(
    bank_accounts: &Path,
    document_types: &Path,
    statements: &Path,
    statement_movements: &Path,
    accounting_movements: &Path,
    bank: &str,
    statement: &str,
    manual_pairs: &Path,
    history: Option<&Path>,
    initial_entries: Option<&Path>,
    date_mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctconp04::comparar(
        bank_accounts,
        document_types,
        statements,
        statement_movements,
        accounting_movements,
        bank,
        statement,
        Some(manual_pairs),
        history,
        initial_entries,
        date_mode,
        out,
    )
}
