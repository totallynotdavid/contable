use super::estados_cuenta::{self, ImportedMovement, StatementInput};
use crate::{
    contabilidad::{comprobantes::valid_date, cuentas_bancos, tipos_documento},
    vouchers::{cents, money},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    path::Path,
};

const SOURCE_HEADERS: [&str; 6] = [
    "date",
    "reference",
    "document_type",
    "document_number",
    "charge",
    "credit",
];

struct SourceMovement {
    row_number: usize,
    order: usize,
    date: String,
    reference: String,
    document_type: String,
    document_number: String,
    charge: i128,
    credit: i128,
    itf_key: String,
    consolidate: bool,
}

impl SourceMovement {
    fn imported(&self) -> ImportedMovement {
        ImportedMovement {
            row_number: self.row_number,
            date: self.date.clone(),
            reference: self.reference.clone(),
            document_type: self.document_type.clone(),
            document_number: self.document_number.clone(),
            amount: money(if self.credit > 0 {
                self.credit
            } else {
                self.charge
            }),
        }
    }
}

pub fn importar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    source_account_number: &str,
    opening_balance: &str,
    source_path: &Path,
    statements_out: &Path,
    movements_out: &Path,
    consolidate_itf: bool,
) -> Result<(), Box<dyn Error>> {
    let accounts = cuentas_bancos::load_report_accounts(bank_accounts_path)?;
    let account = accounts
        .iter()
        .find(|account| account.code == bank)
        .ok_or_else(|| format!("unknown bank account {bank}"))?;
    if account.account_number.trim().is_empty()
        || source_account_number.trim().is_empty()
        || account.account_number.trim() != source_account_number.trim()
    {
        return Err(format!("source account number does not match bank account {bank}").into());
    }

    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let movements = read_source(source_path, &document_sides, consolidate_itf)?;
    let consolidated = consolidate(movements, consolidate_itf)?;
    let start_date = consolidated
        .iter()
        .map(|movement| movement.date.as_str())
        .min()
        .ok_or("statement import has no movements")?;
    let end_date = consolidated
        .iter()
        .map(|movement| movement.date.as_str())
        .max()
        .ok_or("statement import has no movements")?;
    let mut charges = 0i128;
    let mut credits = 0i128;
    for movement in &consolidated {
        if movement.reference.is_empty() {
            continue;
        }
        charges = charges
            .checked_add(movement.charge)
            .ok_or("statement charge total overflow")?;
        credits = credits
            .checked_add(movement.credit)
            .ok_or("statement credit total overflow")?;
    }
    let statement_input = StatementInput {
        bank: bank.to_owned(),
        number: statement.to_owned(),
        start_date: start_date.to_owned(),
        end_date: end_date.to_owned(),
        balance_date: end_date.to_owned(),
        charges: Some(money(charges)),
        credits: Some(money(credits)),
        opening_balance: Some(opening_balance.to_owned()),
    };
    let imported: Vec<_> = consolidated.iter().map(SourceMovement::imported).collect();
    estados_cuenta::registrar_importacion_sql(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        &statement_input,
        &imported,
        statements_out,
        movements_out,
    )
}

fn read_source(
    source_path: &Path,
    document_sides: &BTreeMap<String, String>,
    consolidate_itf: bool,
) -> Result<Vec<SourceMovement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(source_path)?;
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("bank import CSV has empty or duplicate columns".into());
    }
    if headers.iter().take(SOURCE_HEADERS.len()).ne(SOURCE_HEADERS) {
        return Err(format!(
            "bank import CSV must start with {}",
            SOURCE_HEADERS.join(",")
        )
        .into());
    }
    if headers
        .iter()
        .skip(SOURCE_HEADERS.len())
        .any(|header| !matches!(header, "itf_key" | "consolidate_itf"))
    {
        return Err("bank import CSV has an unsupported column".into());
    }
    let index = |name: &str| headers.iter().position(|header| header == name);
    let date = index("date").expect("required source header checked");
    let reference = index("reference").expect("required source header checked");
    let document_type = index("document_type").expect("required source header checked");
    let document_number = index("document_number").expect("required source header checked");
    let charge = index("charge").expect("required source header checked");
    let credit = index("credit").expect("required source header checked");
    let itf_key = index("itf_key");
    let consolidate = index("consolidate_itf");

    let mut movements = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        let date_value = field(&record, date).trim();
        if !valid_date(date_value) {
            return Err(format!("row {row_number}: invalid movement date").into());
        }
        let document_type_value = field(&record, document_type).trim();
        if document_type_value.is_empty() {
            return Err(format!("row {row_number}: document type is required").into());
        }
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type_value) {
            return Err(format!(
                "row {row_number}: unsupported bank document type {document_type_value}"
            )
            .into());
        }
        let side = document_sides.get(document_type_value).ok_or_else(|| {
            format!("row {row_number}: document type {document_type_value} is not in Table 15")
        })?;
        let document_number_value = normalize_document_number(
            field(&record, document_number).trim(),
            document_type_value,
            row_number,
        )?;
        let charge_value = parse_amount(field(&record, charge), row_number, "charge")?;
        let credit_value = parse_amount(field(&record, credit), row_number, "credit")?;
        if (charge_value == 0) == (credit_value == 0) {
            return Err(format!(
                "row {row_number}: exactly one of charge or credit must be greater than zero"
            )
            .into());
        }
        let expected_side = if charge_value > 0 { "H" } else { "D" };
        if side != expected_side {
            return Err(format!(
                "row {row_number}: document type {document_type_value} has side {side}, expected {expected_side} for this movement"
            )
            .into());
        }
        let consolidate_value = consolidate.map_or("", |column| field(&record, column).trim());
        let consolidate_value = match consolidate_value {
            "" | "N" => false,
            "S" => true,
            _ => {
                return Err(
                    format!("row {row_number}: consolidate_itf must be blank, S, or N").into(),
                );
            }
        };
        let itf_key_value = itf_key.map_or("", |column| field(&record, column).trim());
        if consolidate_itf && consolidate_value && itf_key.is_none() {
            return Err("bank import CSV needs an itf_key column to consolidate ITF rows".into());
        }
        if consolidate_itf && consolidate_value && itf_key_value.is_empty() {
            return Err(format!(
                "row {row_number}: itf_key cannot be empty when consolidating ITF rows"
            )
            .into());
        }
        if consolidate_itf && consolidate_value && document_type_value == "CH" {
            return Err(format!(
                "row {row_number}: ITF consolidation of cheque rows is not supported"
            )
            .into());
        }
        movements.push(SourceMovement {
            row_number,
            order: index,
            date: date_value.to_owned(),
            reference: first_20_chars(field(&record, reference).trim()),
            document_type: document_type_value.to_owned(),
            document_number: document_number_value,
            charge: charge_value,
            credit: credit_value,
            itf_key: itf_key_value.to_owned(),
            consolidate: consolidate_value,
        });
    }
    if movements.is_empty() {
        return Err("bank import CSV has no movements".into());
    }
    Ok(movements)
}

fn field(record: &csv::StringRecord, index: usize) -> &str {
    record.get(index).unwrap_or_default()
}

fn first_20_chars(value: &str) -> String {
    value.chars().take(20).collect()
}

fn normalize_document_number(
    value: &str,
    document_type: &str,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    let value = first_20_chars(value);
    if value.is_empty() {
        return Err(format!("row {row_number}: document number is required").into());
    }
    if document_type != "CH" {
        return Ok(value);
    }
    if value.len() < 4 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "row {row_number}: cheque document number must contain at least four digits"
        )
        .into());
    }
    Ok(value[value.len() - 4..].to_owned())
}

fn parse_amount(value: &str, row: usize, name: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    let amount =
        cents(value.trim()).map_err(|error| format!("row {row}: invalid {name}: {error}"))?;
    if amount < 0 {
        return Err(format!("row {row}: {name} cannot be negative").into());
    }
    Ok(amount)
}

fn consolidate(
    movements: Vec<SourceMovement>,
    enabled: bool,
) -> Result<Vec<SourceMovement>, Box<dyn Error>> {
    let mut output = Vec::<SourceMovement>::new();
    let mut groups = BTreeMap::<(String, String), usize>::new();
    for movement in movements {
        if !enabled || !movement.consolidate {
            output.push(movement);
            continue;
        }
        let key = (movement.itf_key.clone(), movement.document_type.clone());
        if let Some(&position) = groups.get(&key) {
            let grouped = &mut output[position];
            grouped.charge = grouped
                .charge
                .checked_add(movement.charge)
                .ok_or("consolidated charge total overflow")?;
            grouped.credit = grouped
                .credit
                .checked_add(movement.credit)
                .ok_or("consolidated credit total overflow")?;
            if movement.date > grouped.date {
                grouped.date = movement.date;
            }
            grouped.order = movement.order;
            grouped.row_number = movement.row_number;
            grouped.reference = "CONSOLIDADO ITF".to_owned();
            grouped.document_number = "0".to_owned();
        } else {
            let position = output.len();
            groups.insert(key, position);
            let mut movement = movement;
            movement.reference = "CONSOLIDADO ITF".to_owned();
            movement.document_number = "0".to_owned();
            output.push(movement);
        }
    }
    output.sort_by_key(|movement| movement.order);
    if let Some(movement) = output
        .iter()
        .find(|movement| movement.charge > 0 && movement.credit > 0)
    {
        return Err(format!(
            "ITF group {} / {} combines charges and credits and cannot be represented by one statement movement",
            movement.itf_key, movement.document_type
        )
        .into());
    }
    Ok(output)
}
