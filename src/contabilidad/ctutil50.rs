use super::{ctutil22, plan_de_cuentas};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const REFERENCE_HEADERS: [&str; 4] = [
    "parameter_group",
    "record_key",
    "parameter_field",
    "source_account",
];
const REPORT_HEADERS: [&str; 7] = [
    "record_type",
    "parity",
    "parameter_group",
    "record_key",
    "parameter_field",
    "source_account",
    "source_name",
];
const UPDATE_HEADERS: [&str; 5] = [
    "parameter_group",
    "record_key",
    "parameter_field",
    "source_account",
    "target_account",
];
const PARAMETER_GROUPS: [&str; 13] = [
    "purchases_53",
    "sales_56",
    "honorarios_54",
    "fasb52_58",
    "exchange_regularization_55",
    "bank_accounts",
    "transfers",
    "retentions_57",
    "cash_purchases_59",
    "automatic_cheques_60",
    "bank_movements",
    "perceptions",
    "non_domiciled_purchases_n3",
];

struct Reference {
    group: String,
    record_key: String,
    field: String,
    account: String,
}

pub(crate) struct AccountUpdate {
    pub line: usize,
    pub record_key: String,
    pub field: String,
    pub source_account: String,
    pub target_account: String,
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(REFERENCE_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn extraer_csv(
    parameter_path: &Path,
    group: &str,
    key_column: &str,
    account_fields: &[String],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !PARAMETER_GROUPS.contains(&group) {
        return Err(format!("unknown CTUTIL50 parameter group {group}").into());
    }
    if account_fields.is_empty() || account_fields.iter().any(String::is_empty) {
        return Err("at least one account field is required".into());
    }
    let mut seen_fields = HashSet::new();
    if account_fields
        .iter()
        .any(|field| !seen_fields.insert(field.as_str()))
    {
        return Err("duplicate CTUTIL50 account field".into());
    }

    let (headers, rows) = read_parameter_csv(parameter_path)?;
    let field_indexes = account_fields
        .iter()
        .map(|field| unique_column_index(&headers, field))
        .collect::<Result<Vec<_>, _>>()?;
    let key_index = if key_column == "-" {
        None
    } else {
        Some(unique_column_index(&headers, key_column)?)
    };
    if key_index.is_none() && rows.len() != 1 {
        return Err("key column - requires a one-row settings CSV".into());
    }

    if let Some(index) = key_index {
        let mut seen_keys = HashSet::new();
        for (row_number, row) in rows.iter().enumerate() {
            let key = row[index].trim();
            if key.is_empty() {
                return Err(
                    format!("parameter CSV row {} has an empty key", row_number + 2).into(),
                );
            }
            if !seen_keys.insert(key.to_owned()) {
                return Err(format!(
                    "parameter CSV row {} has a duplicate key in {key_column}",
                    row_number + 2
                )
                .into());
            }
        }
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(REFERENCE_HEADERS)?;
    for row in &rows {
        let record_key = key_index.map_or("settings", |index| row[index].trim());
        for (field, index) in account_fields.iter().zip(&field_indexes) {
            let account = row[*index].trim();
            if !account.is_empty() {
                writer.write_record([group, record_key, field, account])?;
            }
        }
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn revisar(
    references_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_data = fs::read(source_accounts_path)?;
    let target_data = fs::read(target_accounts_path)?;
    let source_accounts = plan_de_cuentas::load_account_settings(&source_data)?;
    let target_accounts = plan_de_cuentas::load_account_settings(&target_data)?;
    let source_names = plan_de_cuentas::load_active_account_names(&source_data)?;
    let equivalences =
        ctutil22::load_equivalences(equivalences_path, &source_accounts, &target_accounts)?;
    let references = read_references(references_path)?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    writer.write_record(["criteria", "partial", "", "", "", "", ""])?;
    for (index, reference) in references.iter().enumerate() {
        let source_name = source_names.get(&reference.account).ok_or_else(|| {
            format!(
                "reference row {}: source account {} is not active in the source chart",
                index + 2,
                reference.account
            )
        })?;
        if equivalences.contains_key(&reference.account) {
            continue;
        }
        writer.write_record([
            "detail",
            "partial",
            reference.group.as_str(),
            reference.record_key.as_str(),
            reference.field.as_str(),
            reference.account.as_str(),
            source_name.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn actualizar(
    references_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_data = fs::read(source_accounts_path)?;
    let target_data = fs::read(target_accounts_path)?;
    let source_accounts = plan_de_cuentas::load_account_settings(&source_data)?;
    let target_accounts = plan_de_cuentas::load_account_settings(&target_data)?;
    let source_names = plan_de_cuentas::load_active_account_names(&source_data)?;
    let equivalences =
        ctutil22::load_equivalences(equivalences_path, &source_accounts, &target_accounts)?;
    let references = read_references(references_path)?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(UPDATE_HEADERS)?;
    for (index, reference) in references.iter().enumerate() {
        if !source_names.contains_key(&reference.account) {
            return Err(format!(
                "reference row {}: source account {} is not active in the source chart",
                index + 2,
                reference.account
            )
            .into());
        }
        let target = equivalences.get(&reference.account).ok_or_else(|| {
            format!(
                "reference row {}: source account {} has no equivalence",
                index + 2,
                reference.account
            )
        })?;
        writer.write_record([
            reference.group.as_str(),
            reference.record_key.as_str(),
            reference.field.as_str(),
            reference.account.as_str(),
            target.as_str(),
        ])?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn aplicar_csv(
    parameter_path: &Path,
    updates_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    group: &str,
    key_column: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !PARAMETER_GROUPS.contains(&group) {
        return Err(format!("unknown CTUTIL50 parameter group {group}").into());
    }

    let updates = load_validated_updates(
        updates_path,
        equivalences_path,
        source_accounts_path,
        target_accounts_path,
        &[group],
    )?;
    if updates.is_empty() {
        return Err(format!("CTUTIL50 update plan has no rows for {group}").into());
    }

    let (headers, mut rows) = read_parameter_csv(parameter_path)?;
    let key_index = if key_column == "-" {
        None
    } else {
        Some(unique_column_index(&headers, key_column)?)
    };
    if key_index.is_none() && rows.len() != 1 {
        return Err("key column - requires a one-row settings CSV".into());
    }

    let row_indexes = updates
        .iter()
        .map(|update| update_row_index(&rows, key_index, key_column, update))
        .collect::<Result<Vec<_>, _>>()?;
    for (update, row_index) in updates.into_iter().zip(row_indexes) {
        let field_index = unique_column_index(&headers, &update.field).map_err(|_| {
            format!(
                "CTUTIL50 update row {}: parameter field {} is not a unique CSV column",
                update.line, update.field
            )
        })?;
        if rows[row_index][field_index].trim() != update.source_account {
            return Err(format!(
                "CTUTIL50 update row {}: {} currently contains {}, expected {}",
                update.line,
                update.field,
                rows[row_index][field_index].trim(),
                update.source_account
            )
            .into());
        }
        rows[row_index][field_index] = update.target_account;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub(crate) fn load_validated_updates(
    updates_path: &Path,
    equivalences_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    groups: &[&str],
) -> Result<Vec<AccountUpdate>, Box<dyn Error>> {
    let source_accounts = plan_de_cuentas::load_account_settings(&fs::read(source_accounts_path)?)?;
    let target_accounts = plan_de_cuentas::load_account_settings(&fs::read(target_accounts_path)?)?;
    let equivalences =
        ctutil22::load_equivalences(equivalences_path, &source_accounts, &target_accounts)?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(updates_path)?;
    if reader.headers()?.iter().ne(UPDATE_HEADERS) {
        return Err(format!(
            "CTUTIL50 update columns must be {}",
            UPDATE_HEADERS.join(",")
        )
        .into());
    }

    let mut keys = HashSet::new();
    let mut updates = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != UPDATE_HEADERS.len() || row.iter().any(str::is_empty) {
            return Err(format!("row {line}: all CTUTIL50 update fields are required").into());
        }
        let group = row.get(0).unwrap_or_default();
        if !PARAMETER_GROUPS.contains(&group) {
            return Err(format!("row {line}: unknown CTUTIL50 parameter group {group}").into());
        }
        if !keys.insert((group.to_owned(), row[1].to_owned(), row[2].to_owned())) {
            return Err(format!("row {line}: duplicate CTUTIL50 update key").into());
        }
        let mapped_target = equivalences
            .get(&row[3])
            .ok_or_else(|| format!("row {line}: source account {} has no equivalence", &row[3]))?;
        if mapped_target != &row[4] {
            return Err(format!(
                "row {line}: target_account {} does not match CTUTIL22 equivalence {}",
                &row[4], mapped_target
            )
            .into());
        }
        if groups.contains(&group) {
            updates.push(AccountUpdate {
                line,
                record_key: row[1].to_owned(),
                field: row[2].to_owned(),
                source_account: row[3].to_owned(),
                target_account: row[4].to_owned(),
            });
        }
    }
    Ok(updates)
}

fn read_references(path: &Path) -> Result<Vec<Reference>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(REFERENCE_HEADERS) {
        return Err(format!(
            "CTUTIL50 reference columns must be {}",
            REFERENCE_HEADERS.join(",")
        )
        .into());
    }

    let mut references = Vec::new();
    let mut keys = HashSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != REFERENCE_HEADERS.len() || row.iter().any(str::is_empty) {
            return Err(format!("row {line}: all CTUTIL50 reference fields are required").into());
        }
        if !PARAMETER_GROUPS.contains(&&row[0]) {
            return Err(format!(
                "row {line}: unknown parameter group {}; expected one of {}",
                &row[0],
                PARAMETER_GROUPS.join(", ")
            )
            .into());
        }
        let key = (row[0].to_owned(), row[1].to_owned(), row[2].to_owned());
        if !keys.insert(key) {
            return Err(
                format!("row {line}: duplicate parameter group, record key, and field").into(),
            );
        }
        references.push(Reference {
            group: row[0].to_owned(),
            record_key: row[1].to_owned(),
            field: row[2].to_owned(),
            account: row[3].to_owned(),
        });
    }
    Ok(references)
}

fn unique_column_index(headers: &csv::StringRecord, column: &str) -> Result<usize, Box<dyn Error>> {
    let matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == column)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(format!("parameter CSV has no {column} column").into()),
        _ => Err(format!("parameter CSV has duplicate {column} columns").into()),
    }
}

fn read_parameter_csv(
    path: &Path,
) -> Result<(csv::StringRecord, Vec<Vec<String>>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers.is_empty()
        || headers
            .iter()
            .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("parameter CSV has empty or duplicate columns".into());
    }

    let mut rows = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(
                format!("parameter CSV row {} has the wrong field count", index + 2).into(),
            );
        }
        rows.push(row.iter().map(str::to_owned).collect::<Vec<_>>());
    }
    if rows.is_empty() {
        return Err("parameter CSV has no data rows".into());
    }
    Ok((headers, rows))
}

fn update_row_index(
    rows: &[Vec<String>],
    key_index: Option<usize>,
    key_column: &str,
    update: &AccountUpdate,
) -> Result<usize, Box<dyn Error>> {
    match key_index {
        Some(index) => {
            let matches = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row[index].trim() == update.record_key)
                .map(|(row_index, _)| row_index)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [row_index] => Ok(*row_index),
                [] => Err(format!(
                    "CTUTIL50 update row {}: record key {} was not found in {}",
                    update.line, update.record_key, key_column
                )
                .into()),
                _ => Err(format!(
                    "CTUTIL50 update row {}: record key {} is not unique in {}",
                    update.line, update.record_key, key_column
                )
                .into()),
            }
        }
        None if update.record_key == "settings" => Ok(0),
        None => Err(format!(
            "CTUTIL50 update row {}: one-row settings CSV requires record key settings",
            update.line
        )
        .into()),
    }
}
