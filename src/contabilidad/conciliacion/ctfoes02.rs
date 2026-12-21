use super::estados_cuenta::{self, ImportedMovement, StatementInput};
use crate::{
    contabilidad::{
        comprobantes::valid_date,
        cuentas_bancos,
        importes::{cents, money},
        tipos_documento,
    },
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::{Cursor, Read, Write},
    path::Path,
};

mod fuente;
mod modelo;

use fuente::Worksheet;

const SOURCE_HEADERS: [&str; 6] = [
    "date",
    "reference",
    "document_type",
    "document_number",
    "charge",
    "credit",
];
const ISSUE_HEADERS: [&str; 4] = ["code", "source_column", "source_row", "description"];
const SOURCE_COORDINATE_FIELDS: [(&str, &str); 6] = [
    ("date", "date"),
    ("document_type", "document_type"),
    ("document_number", "document_number"),
    ("charge", "charge"),
    ("credit", "credit"),
    ("running_balance", "running_balance"),
];

type SourceCoordinateColumns = BTreeMap<&'static str, (usize, usize)>;

fn source_coordinate_columns(headers: &csv::StringRecord) -> SourceCoordinateColumns {
    SOURCE_COORDINATE_FIELDS
        .iter()
        .filter_map(|(field, suffix)| {
            let column = headers
                .iter()
                .position(|name| name == format!("source_{suffix}_column"))?;
            let row = headers
                .iter()
                .position(|name| name == format!("source_{suffix}_row"))?;
            Some((*field, (column, row)))
        })
        .collect()
}

fn source_coordinate(
    columns: &SourceCoordinateColumns,
    record: &csv::StringRecord,
    field: &str,
    fallback_column: &str,
    fallback_row: &str,
) -> (String, String) {
    let Some((column_index, row_index)) = columns.get(field) else {
        return (fallback_column.to_owned(), fallback_row.to_owned());
    };
    let column = record.get(*column_index).unwrap_or("").trim();
    let row = record.get(*row_index).unwrap_or("").trim();
    if column.is_empty() || row.is_empty() {
        (fallback_column.to_owned(), fallback_row.to_owned())
    } else {
        (column.to_owned(), row.to_owned())
    }
}
const COLUMN_MAP_HEADERS: [&str; 2] = ["field", "source_column"];
const COLUMN_MAP_SLICE_HEADERS: [&str; 4] =
    ["field", "source_column", "start_position", "end_position"];
const COLUMN_MAP_TRANSFORM_HEADERS: [&str; 5] = [
    "field",
    "source_column",
    "start_position",
    "end_position",
    "transform",
];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum ColumnTransform {
    Identity,
    LegacyText,
    ExtractNumber,
    ExtractText,
    AbsoluteAmount,
    AbsoluteAmountLegacy,
    SignedCharge,
    SignedCredit,
}

struct SourceColumn {
    index: usize,
    name: String,
    start_position: Option<usize>,
    end_position: Option<usize>,
    transform: ColumnTransform,
}

impl SourceColumn {
    fn value(&self, record: &csv::StringRecord) -> String {
        let source = field(record, self.index).trim();
        let value = match self.transform {
            ColumnTransform::Identity => source.to_owned(),
            ColumnTransform::LegacyText
            | ColumnTransform::ExtractNumber
            | ColumnTransform::ExtractText
            | ColumnTransform::AbsoluteAmount
            | ColumnTransform::AbsoluteAmountLegacy
            | ColumnTransform::SignedCharge
            | ColumnTransform::SignedCredit => legacy_text(source),
        };
        let selected = match (self.start_position, self.end_position) {
            (None, None) => value,
            (start_position, end_position) => {
                let characters: Vec<_> = value.chars().collect();
                let start = start_position.unwrap_or(1);
                if start > characters.len() {
                    return String::new();
                }
                let end = end_position
                    .unwrap_or(characters.len())
                    .min(characters.len());
                if end < start {
                    return String::new();
                }
                characters[start - 1..end].iter().collect()
            }
        };
        self.transform.apply(&selected)
    }
}

impl ColumnTransform {
    fn parse(value: &str, row: usize) -> Result<Self, Box<dyn Error>> {
        match value.trim() {
            "" | "identity" => Ok(Self::Identity),
            "legacy_text" => Ok(Self::LegacyText),
            "extract_number" => Ok(Self::ExtractNumber),
            "extract_text" => Ok(Self::ExtractText),
            "absolute_amount" => Ok(Self::AbsoluteAmount),
            "absolute_amount_legacy" => Ok(Self::AbsoluteAmountLegacy),
            "signed_charge" => Ok(Self::SignedCharge),
            "signed_credit" => Ok(Self::SignedCredit),
            value => Err(format!("column map row {row} has unknown transform {value}").into()),
        }
    }

    fn apply(self, value: &str) -> String {
        match self {
            Self::Identity => value.trim().to_owned(),
            Self::LegacyText => value.trim().to_owned(),
            Self::ExtractNumber => legacy_number_parts(value).1.trim().to_owned(),
            Self::ExtractText => legacy_number_parts(value).0.trim().to_owned(),
            Self::AbsoluteAmount => {
                let value = value.trim();
                if value.is_empty() {
                    return String::new();
                }
                cents(value)
                    .ok()
                    .and_then(i128::checked_abs)
                    .map(money)
                    .unwrap_or_else(|| value.to_owned())
            }
            Self::AbsoluteAmountLegacy => {
                let value = value.trim().replace(',', "");
                if value.is_empty() {
                    return String::new();
                }
                cents(&value)
                    .ok()
                    .and_then(i128::checked_abs)
                    .map(money)
                    .unwrap_or(value)
            }
            Self::SignedCharge => signed_amount(value, true),
            Self::SignedCredit => signed_amount(value, false),
        }
    }
}

fn signed_amount(value: &str, charge: bool) -> String {
    let value = value.trim().replace(',', "");
    if value.is_empty() {
        return String::new();
    }
    let Ok(amount) = cents(&value) else {
        return value;
    };
    let amount = if charge {
        if amount < 0 {
            let Some(amount) = amount.checked_neg() else {
                return value;
            };
            amount
        } else {
            0
        }
    } else if amount < 0 {
        0
    } else {
        amount
    };
    money(amount)
}

struct ColumnMapping {
    source_name: String,
    start_position: Option<usize>,
    end_position: Option<usize>,
    transform: ColumnTransform,
}

struct SourceColumns {
    date: SourceColumn,
    reference: SourceColumn,
    document_type: SourceColumn,
    document_number: SourceColumn,
    charge: SourceColumn,
    credit: SourceColumn,
    itf_key: Option<SourceColumn>,
    consolidate_itf: Option<SourceColumn>,
    running_balance: Option<SourceColumn>,
}

struct ValidationIssue {
    code: &'static str,
    column: String,
    row: String,
    description: String,
}

#[derive(Clone, Copy)]
pub enum ConsolidationMode {
    Consolidate,
    KeepSeparate,
}

struct SourceMovement {
    row_number: usize,
    order: usize,
    date: String,
    reference: String,
    document_type: String,
    document_number: String,
    source_document_number: String,
    source_running_balance: String,
    charge: i128,
    credit: i128,
    itf_key: String,
    consolidate: bool,
}

pub(super) struct PreviewMovement {
    pub(super) row_number: usize,
    pub(super) date: String,
    pub(super) reference: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) source_running_balance: String,
    pub(super) charge: i128,
    pub(super) credit: i128,
}

impl SourceMovement {
    fn imported(&self) -> ImportedMovement {
        ImportedMovement {
            row_number: self.row_number,
            date: self.date.clone(),
            reference: self.reference.clone(),
            document_type: self.document_type.clone(),
            document_number: self.document_number.clone(),
            source_document_number: if self.source_document_number != self.document_number {
                self.source_document_number.clone()
            } else {
                String::new()
            },
            source_running_balance: self.source_running_balance.clone(),
            amount: money(if self.credit > 0 {
                self.credit
            } else {
                self.charge
            }),
        }
    }
}

pub fn validar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    bank: &str,
    source_account_number: &str,
    source_path: &Path,
    column_map_path: Option<&Path>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_desde_lector(
        bank_accounts_path,
        document_types_path,
        bank,
        source_account_number,
        std::fs::File::open(source_path)?,
        None,
        column_map_path,
        consolidate_itf,
        out,
    )
}

pub fn validar_workbook(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    bank: &str,
    workbook_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let parameters = read_template_parameters(workbook_path, format_path, format, selected_sheet)?;
    let mut source_csv = Vec::new();
    extraer_movimientos_for_validation(
        workbook_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        consolidate_itf,
        &mut source_csv,
    )?;
    let account_source_cell = (!parameters.source_account_column.is_empty()
        && !parameters.source_account_row.is_empty())
    .then_some((
        parameters.source_account_column.as_str(),
        parameters.source_account_row.as_str(),
    ));
    validar_desde_lector(
        bank_accounts_path,
        document_types_path,
        bank,
        &parameters.source_account_number,
        Cursor::new(source_csv),
        account_source_cell,
        None,
        consolidate_itf,
        out,
    )
}

fn validar_desde_lector(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    bank: &str,
    source_account_number: &str,
    source: impl Read,
    account_source_cell: Option<(&str, &str)>,
    column_map_path: Option<&Path>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts = cuentas_bancos::load_report_accounts(bank_accounts_path)?;
    let account = accounts
        .iter()
        .find(|account| account.code == bank)
        .ok_or_else(|| format!("unknown bank account {bank}"))?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let mut reader = csv::Reader::from_reader(source);
    let headers = reader.headers()?.clone();
    let columns = resolve_source_columns(&headers, column_map_path)?;
    let source_coordinates = source_coordinate_columns(&headers);
    let mut issues = Vec::new();

    if account.account_number.trim().is_empty()
        || source_account_number.trim().is_empty()
        || account.account_number.trim() != source_account_number.trim()
    {
        let fallback_cell = ("source_account_number".to_owned(), "1".to_owned());
        let account_cell = account_source_cell
            .map(|(column, row)| (column.to_owned(), row.to_owned()))
            .unwrap_or(fallback_cell);
        issues.push(ValidationIssue {
            code: "V002",
            column: account_cell.0,
            row: account_cell.1,
            description: format!(
                "El numero de cuenta a cargar ('{}') debe de ser igual al numero de cuenta de la cuenta de banco ('{}')",
                source_account_number.trim(),
                account.account_number.trim()
            ),
        });
    }

    let mut rows = 0usize;
    let mut itf_groups = BTreeMap::<(String, String), (i128, i128, usize)>::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2;
        rows += 1;
        if record.len() != headers.len() {
            issues.push(ValidationIssue {
                code: "V001",
                column: String::new(),
                row: row.to_string(),
                description: "row has a different number of values than the source header".into(),
            });
            continue;
        }

        let date = columns.date.value(&record);
        if !valid_date(&date) {
            let (column, source_row) = source_coordinate(
                &source_coordinates,
                &record,
                "date",
                &columns.date.name,
                &row.to_string(),
            );
            issues.push(ValidationIssue {
                code: "V003",
                column,
                row: source_row,
                description: format!(
                    "La fecha a cargar ('{date}') no corresponde a formato de fecha"
                ),
            });
        }

        let document_type = columns.document_type.value(&record);
        let (document_type_column, document_type_row) = source_coordinate(
            &source_coordinates,
            &record,
            "document_type",
            &columns.document_type.name,
            &row.to_string(),
        );
        if document_type.is_empty() {
            issues.push(ValidationIssue {
                code: "V004",
                column: document_type_column.clone(),
                row: document_type_row.clone(),
                description: "El tipo de documento es OBLIGATORIO".into(),
            });
        }
        let side = document_sides.get(&document_type);
        if side.is_none() {
            issues.push(ValidationIssue {
                code: "V005",
                column: document_type_column.clone(),
                row: document_type_row.clone(),
                description: format!("El tipo de documento a cargar ('{document_type}') no se encuentra registrado en la tabla general 15 del CONCAR"),
            });
        } else if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type.as_str())
        {
            issues.push(ValidationIssue {
                code: "V007",
                column: document_type_column.clone(),
                row: document_type_row.clone(),
                description: format!(
                    "document type '{document_type}' is not supported by bank reconciliation"
                ),
            });
        }

        let document_number = columns.document_number.value(&record);
        if document_type == "CH" && document_number.is_empty() {
            issues.push(ValidationIssue {
                code: "V006",
                column: document_type_column,
                row: document_type_row,
                description: "El número de documento es OBLIGATORIO para el tipo de documento CH"
                    .into(),
            });
        }

        let charge_value = columns.charge.value(&record);
        let credit_value = columns.credit.value(&record);
        let charge = parse_amount(&charge_value, row, "charge");
        let credit = parse_amount(&credit_value, row, "credit");
        for (column, result) in [
            (&columns.charge.name, &charge),
            (&columns.credit.name, &credit),
        ] {
            if let Err(error) = result {
                issues.push(ValidationIssue {
                    code: "V008",
                    column: column.clone(),
                    row: row.to_string(),
                    description: error.to_string(),
                });
            }
        }
        let amounts = charge.ok().zip(credit.ok());
        let valid_amount_sides = amounts.is_some_and(|(charge, credit)| {
            let valid = (charge == 0) != (credit == 0);
            if !valid {
                issues.push(ValidationIssue {
                    code: "V008",
                    column: format!("{},{}", columns.charge.name, columns.credit.name),
                    row: row.to_string(),
                    description: "exactly one of charge or credit must be greater than zero".into(),
                });
            } else if let Some(side) = side {
                let expected = if charge > 0 { "H" } else { "D" };
                if side != expected {
                    issues.push(ValidationIssue {
                        code: "V009",
                        column: if charge > 0 {
                            columns.charge.name.clone()
                        } else {
                            columns.credit.name.clone()
                        },
                        row: row.to_string(),
                        description: format!(
                            "Table 15 side {side} does not match the {expected} side of this movement"
                        ),
                    });
                }
            }
            valid
        });

        let consolidate = columns
            .consolidate_itf
            .as_ref()
            .map(|column| column.value(&record))
            .unwrap_or_default();
        let consolidate = match consolidate.as_str() {
            "" | "N" => false,
            "S" => true,
            _ => {
                issues.push(ValidationIssue {
                    code: "V010",
                    column: columns
                        .consolidate_itf
                        .as_ref()
                        .map(|column| column.name.clone())
                        .unwrap_or_else(|| "consolidate_itf".into()),
                    row: row.to_string(),
                    description: "consolidate_itf must be blank, S, or N".into(),
                });
                false
            }
        };
        if consolidate && consolidate_itf {
            let key = columns
                .itf_key
                .as_ref()
                .map(|column| column.value(&record))
                .unwrap_or_default();
            if key.is_empty() {
                issues.push(ValidationIssue {
                    code: "V011",
                    column: columns
                        .itf_key
                        .as_ref()
                        .map(|column| column.name.clone())
                        .unwrap_or_else(|| "itf_key".into()),
                    row: row.to_string(),
                    description: "a nonempty ITF key is required for consolidation".into(),
                });
            }
            if document_type == "CH" {
                issues.push(ValidationIssue {
                    code: "V013",
                    column: columns
                        .consolidate_itf
                        .as_ref()
                        .map(|column| column.name.clone())
                        .unwrap_or_else(|| "consolidate_itf".into()),
                    row: row.to_string(),
                    description: "ITF cheque consolidation is not supported by reconciliation"
                        .into(),
                });
            }
            if !key.is_empty() && valid_amount_sides {
                let (charge, credit) = amounts.expect("valid sides require parsed amounts");
                let group = itf_groups
                    .entry((key.to_owned(), document_type.to_owned()))
                    .or_insert((0, 0, row));
                match (group.0.checked_add(charge), group.1.checked_add(credit)) {
                    (Some(group_charges), Some(group_credits)) => {
                        group.0 = group_charges;
                        group.1 = group_credits;
                        group.2 = row;
                    }
                    _ => issues.push(ValidationIssue {
                        code: "V014",
                        column: format!("{},{}", columns.charge.name, columns.credit.name),
                        row: row.to_string(),
                        description: "consolidated ITF amount overflow".into(),
                    }),
                }
            }
        }
    }
    for ((key, document_type), (charges, credits, row)) in itf_groups {
        if charges > 0 && credits > 0 {
            issues.push(ValidationIssue {
                code: "V014",
                column: columns
                    .itf_key
                    .as_ref()
                    .map(|column| column.name.clone())
                    .unwrap_or_else(|| "itf_key".into()),
                row: row.to_string(),
                description: format!(
                    "ITF group {key} / {document_type} combines charges and credits"
                ),
            });
        }
    }
    if rows == 0 {
        issues.push(ValidationIssue {
            code: "V001",
            column: String::new(),
            row: String::new(),
            description: "source CSV contains no movements".into(),
        });
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ISSUE_HEADERS)?;
    for issue in issues {
        writer.write_record([issue.code, &issue.column, &issue.row, &issue.description])?;
    }
    writer.flush()?;
    Ok(())
}

fn resolve_source_columns(
    headers: &csv::StringRecord,
    column_map_path: Option<&Path>,
) -> Result<SourceColumns, Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.trim().is_empty() || !seen.insert(header.trim().to_owned()))
    {
        return Err("bank import CSV has empty or duplicate columns".into());
    }

    let mut mapping = BTreeMap::<&'static str, ColumnMapping>::new();
    if let Some(path) = column_map_path {
        let mut reader = csv::Reader::from_path(path)?;
        let map_headers = reader.headers()?.clone();
        let (has_positions, has_transform) = if map_headers.iter().eq(COLUMN_MAP_HEADERS) {
            (false, false)
        } else if map_headers.iter().eq(COLUMN_MAP_SLICE_HEADERS) {
            (true, false)
        } else if map_headers.iter().eq(COLUMN_MAP_TRANSFORM_HEADERS) {
            (true, true)
        } else {
            return Err(format!(
                "column map must use {}, {}, or {}",
                COLUMN_MAP_HEADERS.join(","),
                COLUMN_MAP_SLICE_HEADERS.join(","),
                COLUMN_MAP_TRANSFORM_HEADERS.join(",")
            )
            .into());
        };
        for (index, record) in reader.records().enumerate() {
            let record = record?;
            let row = index + 2;
            let expected_fields = map_headers.len();
            if record.len() != expected_fields {
                return Err(
                    format!("column map row {row} must contain {expected_fields} values").into(),
                );
            }
            let field_name = field(&record, 0).trim();
            let source_name = field(&record, 1).trim();
            let field_name = match field_name {
                "date" => "date",
                "reference" => "reference",
                "document_type" => "document_type",
                "document_number" => "document_number",
                "charge" => "charge",
                "credit" => "credit",
                "itf_key" => "itf_key",
                "consolidate_itf" => "consolidate_itf",
                "running_balance" => "running_balance",
                _ => {
                    return Err(
                        format!("column map row {row} has unsupported field {field_name}").into(),
                    );
                }
            };
            if source_name.is_empty() {
                return Err(format!("column map row {row} has a blank source column").into());
            }
            let start_position = if has_positions {
                map_position(field(&record, 2), row, "start_position")?
            } else {
                None
            };
            let end_position = if has_positions {
                map_position(field(&record, 3), row, "end_position")?
            } else {
                None
            };
            let transform = if has_transform {
                ColumnTransform::parse(field(&record, 4), row)?
            } else {
                ColumnTransform::Identity
            };
            if start_position
                .zip(end_position)
                .is_some_and(|(start, end)| end < start)
            {
                return Err(format!(
                    "column map row {row} end_position must be at least start_position"
                )
                .into());
            }
            if mapping
                .insert(
                    field_name,
                    ColumnMapping {
                        source_name: source_name.to_owned(),
                        start_position,
                        end_position,
                        transform,
                    },
                )
                .is_some()
            {
                return Err(format!("column map repeats field {field_name}").into());
            }
        }
    } else {
        if headers.iter().take(SOURCE_HEADERS.len()).ne(SOURCE_HEADERS) {
            return Err(format!(
                "bank import CSV must start with {}",
                SOURCE_HEADERS.join(",")
            )
            .into());
        }
        if headers.iter().skip(SOURCE_HEADERS.len()).any(|header| {
            !matches!(
                header,
                "itf_key" | "consolidate_itf" | "running_balance" | "workbook_row"
            ) && !is_source_coordinate_header(header)
        }) {
            return Err("bank import CSV has an unsupported column".into());
        }
        for name in SOURCE_HEADERS {
            mapping.insert(
                name,
                ColumnMapping {
                    source_name: name.to_owned(),
                    start_position: None,
                    end_position: None,
                    transform: ColumnTransform::Identity,
                },
            );
        }
        for name in [
            "itf_key",
            "consolidate_itf",
            "running_balance",
            "workbook_row",
        ] {
            if headers.iter().any(|header| header == name) {
                mapping.insert(
                    name,
                    ColumnMapping {
                        source_name: name.to_owned(),
                        start_position: None,
                        end_position: None,
                        transform: ColumnTransform::Identity,
                    },
                );
            }
        }
    }

    for name in SOURCE_HEADERS {
        if !mapping.contains_key(name) {
            return Err(format!("column map is missing required field {name}").into());
        }
    }

    let mut used = HashSet::new();
    let mut resolve = |name: &'static str| -> Result<Option<SourceColumn>, Box<dyn Error>> {
        let Some(mapping) = mapping.get(name) else {
            return Ok(None);
        };
        if !used.insert((
            mapping.source_name.clone(),
            mapping.start_position,
            mapping.end_position,
            mapping.transform,
        )) {
            return Err(format!(
                "column map repeats source column {} with the same position range",
                mapping.source_name
            )
            .into());
        }
        let index = headers
            .iter()
            .position(|header| header.trim() == mapping.source_name)
            .ok_or_else(|| format!("source CSV has no column named {}", mapping.source_name))?;
        Ok(Some(SourceColumn {
            index,
            name: mapping.source_name.clone(),
            start_position: mapping.start_position,
            end_position: mapping.end_position,
            transform: mapping.transform,
        }))
    };
    let required = |name: &'static str, column: Option<SourceColumn>| {
        column.ok_or_else(|| format!("column map is missing required field {name}"))
    };
    Ok(SourceColumns {
        date: required("date", resolve("date")?)?,
        reference: required("reference", resolve("reference")?)?,
        document_type: required("document_type", resolve("document_type")?)?,
        document_number: required("document_number", resolve("document_number")?)?,
        charge: required("charge", resolve("charge")?)?,
        credit: required("credit", resolve("credit")?)?,
        itf_key: resolve("itf_key")?,
        consolidate_itf: resolve("consolidate_itf")?,
        running_balance: resolve("running_balance")?,
    })
}

fn is_source_coordinate_header(header: &str) -> bool {
    SOURCE_COORDINATE_FIELDS.iter().any(|(_, suffix)| {
        header == format!("source_{suffix}_column") || header == format!("source_{suffix}_row")
    })
}

fn map_position(value: &str, row: usize, name: &str) -> Result<Option<usize>, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let position = value
        .parse::<usize>()
        .map_err(|_| format!("column map row {row} has invalid {name} {value}"))?;
    if position == 0 {
        return Ok(None);
    }
    Ok(Some(position))
}

fn legacy_text(value: &str) -> String {
    value
        .chars()
        .filter(|character| {
            let code = *character as u32;
            code >= 32 && !matches!(code, 39 | 127 | 129 | 160 | 173)
        })
        .collect()
}

fn legacy_number_parts(value: &str) -> (String, String) {
    let characters: Vec<_> = value.chars().collect();
    let mut text = String::new();
    let mut number = String::new();
    let mut index = 0;

    while index < characters.len().saturating_sub(1) {
        if characters[index].is_ascii_digit() {
            let mut token_index = index;
            while token_index < characters.len()
                && !matches!(characters[token_index], ' ' | '\u{00a0}')
            {
                number.push(characters[token_index]);
                index = token_index;
                if token_index == characters.len() - 1 {
                    break;
                }
                token_index += 1;
            }
        } else {
            text.push(characters[index]);
        }
        index += 1;
    }
    (text, number)
}

pub struct CsvImportInput<'a> {
    pub bank_accounts: &'a Path,
    pub document_types: &'a Path,
    pub statements: &'a Path,
    pub movements: &'a Path,
    pub bank: &'a str,
    pub statement: &'a str,
    pub source_account_number: &'a str,
    pub opening_balance: &'a str,
    pub source: &'a Path,
    pub column_map: Option<&'a Path>,
    pub statements_out: &'a Path,
    pub movements_out: &'a Path,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CsvItfMode {
    Consolidate,
    KeepSeparate,
}

pub fn importar_csv(input: CsvImportInput<'_>, itf_mode: CsvItfMode) -> Result<(), Box<dyn Error>> {
    importar(
        input.bank_accounts,
        input.document_types,
        input.statements,
        input.movements,
        input.bank,
        input.statement,
        input.source_account_number,
        input.opening_balance,
        input.source,
        input.column_map,
        input.statements_out,
        input.movements_out,
        itf_mode == CsvItfMode::Consolidate,
    )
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
    column_map_path: Option<&Path>,
    statements_out: &Path,
    movements_out: &Path,
    consolidate_itf: bool,
) -> Result<(), Box<dyn Error>> {
    validar_cuenta_origen(bank_accounts_path, bank, source_account_number)?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let movements = read_source(
        std::fs::File::open(source_path)?,
        column_map_path,
        &document_sides,
        consolidate_itf,
    )?;
    registrar_importacion(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        bank,
        statement,
        opening_balance,
        movements,
        statements_out,
        movements_out,
        consolidate_itf,
    )
}

pub(super) fn movimientos_preliminares(
    source_path: &Path,
    document_types_path: &Path,
    mode: ConsolidationMode,
) -> Result<Vec<PreviewMovement>, Box<dyn Error>> {
    movimientos_preliminares_desde_lector(
        std::fs::File::open(source_path)?,
        document_types_path,
        mode,
    )
}

pub(super) fn movimientos_preliminares_desde_lector(
    source: impl Read,
    document_types_path: &Path,
    mode: ConsolidationMode,
) -> Result<Vec<PreviewMovement>, Box<dyn Error>> {
    Ok(movimientos_preliminares_con_primero(source, document_types_path, mode)?.0)
}

pub(super) fn movimientos_preliminares_con_primero(
    source: impl Read,
    document_types_path: &Path,
    mode: ConsolidationMode,
) -> Result<(Vec<PreviewMovement>, PreviewMovement), Box<dyn Error>> {
    let consolidate_itf = matches!(mode, ConsolidationMode::Consolidate);
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let movements = read_source(source, None, &document_sides, consolidate_itf)?;
    let first = movements
        .first()
        .map(preview_movement)
        .ok_or("bank import CSV has no movements")?;
    let movements = consolidate(movements, consolidate_itf)?;
    Ok((movements.iter().map(preview_movement).collect(), first))
}

fn preview_movement(movement: &SourceMovement) -> PreviewMovement {
    PreviewMovement {
        row_number: movement.row_number,
        date: movement.date.clone(),
        reference: movement.reference.clone(),
        document_type: movement.document_type.clone(),
        document_number: movement.document_number.clone(),
        source_running_balance: movement.source_running_balance.clone(),
        charge: movement.charge,
        credit: movement.credit,
    }
}

pub fn importar_workbook(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    workbook_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    statements_out: &Path,
    movements_out: &Path,
    consolidate_itf: bool,
) -> Result<(), Box<dyn Error>> {
    let parameters = read_template_parameters(workbook_path, format_path, format, selected_sheet)?;
    if parameters.source_account_number.trim().is_empty() {
        return Err("CTFESC C block did not provide a bank account number".into());
    }
    if parameters.opening_balance.trim().is_empty() {
        return Err("CTFESC C block did not provide an opening balance".into());
    }
    validar_cuenta_origen(bank_accounts_path, bank, &parameters.source_account_number)?;

    let mut source_csv = Vec::new();
    extraer_movimientos(
        workbook_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        consolidate_itf,
        &mut source_csv,
    )?;
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let movements = read_source(
        Cursor::new(source_csv),
        None,
        &document_sides,
        consolidate_itf,
    )?;
    registrar_importacion(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        bank,
        statement,
        &parameters.opening_balance,
        movements,
        statements_out,
        movements_out,
        consolidate_itf,
    )
}

pub(super) fn validar_cuenta_origen(
    bank_accounts_path: &Path,
    bank: &str,
    source_account_number: &str,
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
    Ok(())
}

pub(super) fn saldo_inicial_preliminar(
    parameters: &TemplateParameters,
    workbook_path: &Path,
    format: &str,
    selected_sheet: Option<&str>,
    first_movement: &PreviewMovement,
) -> Result<i128, Box<dyn Error>> {
    if !parameters.opening_balance.trim().is_empty() {
        return cents(&parameters.opening_balance)
            .map_err(|error| format!("invalid opening balance: {error}").into());
    }
    if matches!(format, "M03" | "M04") {
        let workbook = Worksheet::open(workbook_path, selected_sheet)?;
        let value = legacy_text(workbook.cell(26, 8).unwrap_or(""));
        let value = value.replace(',', "");
        if value.trim().is_empty() {
            return Ok(0);
        }
        return cents(&value)
            .map_err(|error| format!("invalid M03/M04 opening balance in I26: {error}").into());
    }

    let source_balance = if first_movement.source_running_balance.trim().is_empty() {
        0
    } else {
        cents(&first_movement.source_running_balance)
            .map_err(|error| format!("invalid source running balance: {error}"))?
    };
    source_balance
        .checked_add(first_movement.charge)
        .and_then(|balance| balance.checked_sub(first_movement.credit))
        .ok_or_else(|| "derived opening balance overflow".into())
}

fn registrar_importacion(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    opening_balance: &str,
    movements: Vec<SourceMovement>,
    statements_out: &Path,
    movements_out: &Path,
    consolidate_itf: bool,
) -> Result<(), Box<dyn Error>> {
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

pub fn extraer_parametros(
    source_path: &Path,
    format_path: &Path,
    format: &str,
    selected_sheet: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let parameters = read_template_parameters(source_path, format_path, format, selected_sheet)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record([
        "format",
        "source_account_number",
        "opening_balance",
        "parity",
    ])?;
    writer.write_record([
        format,
        &parameters.source_account_number,
        &parameters.opening_balance,
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

pub(super) struct TemplateParameters {
    pub(super) source_account_number: String,
    pub(super) opening_balance: String,
    source_account_column: String,
    source_account_row: String,
}

pub(super) fn read_template_parameters(
    source_path: &Path,
    format_path: &Path,
    format: &str,
    selected_sheet: Option<&str>,
) -> Result<TemplateParameters, Box<dyn Error>> {
    let source = Worksheet::open(source_path, selected_sheet)?;
    if source.is_csv() && source.header_row().is_empty() {
        return Err("workbook CSV has no columns".into());
    }
    if source.width() == 0 {
        return Err("workbook has no cells".into());
    }

    let mut format_reader = csv::Reader::from_path(format_path)?;
    let format_headers = format_reader.headers()?.clone();
    let code = column(&format_headers, "FC_CCODIGO")?;
    let block = column(&format_headers, "FC_CBLOQUE")?;
    let sequence = column(&format_headers, "FC_CSECUEN")?;
    let row_number = column(&format_headers, "FC_CNROFIL")?;
    let column_name = column(&format_headers, "FC_CNROCOL")?;
    let start_position = column(&format_headers, "FC_CPOSINI")?;
    let end_position = column(&format_headers, "FC_CPOSFIN")?;
    let mut account_number = String::new();
    let mut opening_balance = String::new();
    let mut source_account_column = String::new();
    let mut source_account_row = String::new();
    let mut matching_rows = 0usize;

    for (index, record) in format_reader.records().enumerate() {
        let record = record?;
        let format_row = index + 2;
        if record[code].trim() != format.trim() || record[block].trim() != "C" {
            continue;
        }
        matching_rows += 1;
        let excel_row = parse_template_number(&record[row_number], format_row, "FC_CNROFIL")?;
        let excel_column = record[column_name].trim();
        if excel_row == 0 || excel_column.is_empty() {
            continue;
        }
        let column_index = excel_column_index(excel_column)
            .map_err(|error| format!("CTFESC row {format_row}: {error}"))?;
        let value = workbook_cell(&source, excel_row, column_index)?;
        let value = legacy_text(value);
        let sequence = record[sequence].trim();
        let start = parse_template_number(&record[start_position], format_row, "FC_CPOSINI")?;
        let end = parse_template_number(&record[end_position], format_row, "FC_CPOSFIN")?;

        if sequence == "01" && start == 0 && end == 0 {
            account_number = legacy_number_parts(&value).1.trim().to_owned();
            source_account_column = excel_column.to_owned();
            source_account_row = excel_row.to_string();
        } else if sequence == "02" {
            opening_balance = legacy_slice(&value, start, end)?;
        } else {
            account_number = legacy_slice(&value, start, end)?;
            source_account_column = excel_column.to_owned();
            source_account_row = excel_row.to_string();
        }
    }

    if matching_rows == 0 {
        return Err(format!("CTFESC has no C block for format {format}").into());
    }
    Ok(TemplateParameters {
        source_account_number: account_number,
        opening_balance,
        source_account_column,
        source_account_row,
    })
}

pub fn extraer_mapeo(
    source_path: &Path,
    format_path: &Path,
    format: &str,
    selected_sheet: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source = Worksheet::open(source_path, selected_sheet)?;
    let source_headers = source.header_row();
    if source_headers.is_empty() {
        return Err("worksheet has no row-1 columns".into());
    }
    let mut unique_headers = HashSet::new();
    if source_headers
        .iter()
        .any(|header| !unique_headers.insert(header.trim()))
    {
        return Err("workbook CSV has duplicate column headers".into());
    }

    let mut format_reader = csv::Reader::from_path(format_path)?;
    let format_headers = format_reader.headers()?.clone();
    let code = column(&format_headers, "FC_CCODIGO")?;
    let block = column(&format_headers, "FC_CBLOQUE")?;
    let sequence = column(&format_headers, "FC_CSECUEN")?;
    let concept = column(&format_headers, "FC_CCONCEP")?;
    let column_name = column(&format_headers, "FC_CNROCOL")?;
    let start_position = column(&format_headers, "FC_CPOSINI")?;
    let end_position = column(&format_headers, "FC_CPOSFIN")?;
    let condition = column(&format_headers, "FC_CCONDIC")?;
    let consolidate = column(&format_headers, "FC_CCONSOL")?;
    let mut rows = Vec::new();
    let mut fields = HashSet::new();
    let mut amount_columns = BTreeMap::new();
    let mut matching_rows = 0usize;

    for (index, record) in format_reader.records().enumerate() {
        let record = record?;
        let format_row = index + 2;
        if record[code].trim() != format.trim() || record[block].trim() != "D" {
            continue;
        }
        matching_rows += 1;
        if record[condition].trim() == "S" || record[consolidate].trim() == "S" {
            return Err(format!(
                "CTFESC row {format_row} uses a conditional or consolidation rule; this map covers fixed D-block entries"
            )
            .into());
        }

        let sequence = record[sequence].trim().to_owned();
        let field_name = match record[concept].trim().to_ascii_lowercase().as_str() {
            "fecha" => "date",
            "referencia" => "reference",
            "tipo documento" => "document_type",
            "numero documento" => "document_number",
            "monto cargo (-)" => "charge",
            "monto abono (+)" => "credit",
            "saldo" => "running_balance",
            value => {
                return Err(format!(
                    "CTFESC row {format_row} has unsupported D-block concept {value:?}"
                )
                .into());
            }
        };
        let expected_field = match sequence.as_str() {
            "01" => Some("date"),
            "04" => Some("document_number"),
            "05" => Some("charge"),
            "06" => Some("credit"),
            _ => None,
        };
        if expected_field.is_some_and(|expected| field_name != expected) {
            return Err(format!(
                "CTFESC row {format_row} maps sequence {sequence} to unexpected field {field_name}"
            )
            .into());
        }
        if !fields.insert(field_name) {
            return Err(format!("CTFESC repeats D-block field {field_name}").into());
        }

        let excel_column = record[column_name].trim();
        let column_index = excel_column_index(excel_column)
            .map_err(|error| format!("CTFESC row {format_row}: {error}"))?;
        let source_name = source_headers
            .get(column_index)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                format!(
                    "worksheet has no heading for CTFESC row {format_row} column {excel_column}"
                )
            })?;
        let start = parse_template_number(&record[start_position], format_row, "FC_CPOSINI")?;
        let end = parse_template_number(&record[end_position], format_row, "FC_CPOSFIN")?;
        if start > 0 && end > 0 && end < start {
            return Err(format!("CTFESC row {format_row}: FC_CPOSFIN precedes FC_CPOSINI").into());
        }

        let transform = match sequence.as_str() {
            "04" if start == 0 && end == 0 => "extract_number",
            "05" | "06" => {
                amount_columns.insert(sequence.clone(), column_index);
                "absolute_amount_legacy"
            }
            "07" => "absolute_amount",
            _ => "legacy_text",
        };
        rows.push((
            sequence,
            field_name,
            source_name.to_owned(),
            start,
            end,
            transform,
        ));
    }

    if matching_rows == 0 {
        return Err(format!("CTFESC has no D block for format {format}").into());
    }
    match (amount_columns.get("05"), amount_columns.get("06")) {
        (Some(charge), Some(credit)) if charge != credit => {}
        (Some(_), Some(_)) => {}
        (Some(_), None) | (None, Some(_)) => {
            return Err("CTFESC must configure both amount sequences 05 and 06".into());
        }
        (None, None) => {}
    }

    for required in [
        "date",
        "reference",
        "document_type",
        "document_number",
        "charge",
        "credit",
    ] {
        if !fields.contains(required) {
            return Err(format!("CTFESC D block is missing field {required}").into());
        }
    }
    rows.sort_by(|left, right| left.0.cmp(&right.0));
    let shared_amount_column = amount_columns.get("05") == amount_columns.get("06");

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(COLUMN_MAP_TRANSFORM_HEADERS)?;
    for (sequence, field_name, source_name, start, end, transform) in rows {
        let transform = match (shared_amount_column, sequence.as_str()) {
            (true, "05") => "signed_charge",
            (true, "06") => "signed_credit",
            _ => transform,
        };
        writer.write_record([
            field_name.to_owned(),
            source_name,
            if start == 0 {
                String::new()
            } else {
                start.to_string()
            },
            if end == 0 {
                String::new()
            } else {
                end.to_string()
            },
            transform.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn extraer_movimientos(
    source_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    modelo::extraer_movimientos(
        source_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        false,
        false,
        consolidate_itf,
        out,
    )
}

pub(super) fn extraer_movimientos_para_previsualizar(
    source_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    modelo::extraer_movimientos(
        source_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        false,
        true,
        consolidate_itf,
        out,
    )
}

fn extraer_movimientos_for_validation(
    source_path: &Path,
    format_path: &Path,
    conditions_path: &Path,
    format: &str,
    max_invalid_date_rows: Option<usize>,
    table_general_path: Option<&Path>,
    selected_sheet: Option<&str>,
    consolidate_itf: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    modelo::extraer_movimientos(
        source_path,
        format_path,
        conditions_path,
        format,
        max_invalid_date_rows,
        table_general_path,
        selected_sheet,
        true,
        false,
        consolidate_itf,
        out,
    )
}

fn parse_template_number(value: &str, row: usize, field: &str) -> Result<usize, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(0);
    }
    value
        .parse::<usize>()
        .map_err(|_| format!("CTFESC row {row}: invalid {field} {value:?}").into())
}

fn excel_column_index(value: &str) -> Result<usize, Box<dyn Error>> {
    if let Ok(number) = value.parse::<usize>() {
        return number
            .checked_sub(1)
            .ok_or_else(|| "column number must be positive".into());
    }
    let mut number = 0usize;
    for byte in value.bytes() {
        if !byte.is_ascii_alphabetic() {
            return Err(format!("invalid Excel column {value:?}").into());
        }
        number = number
            .checked_mul(26)
            .and_then(|number| {
                number.checked_add(byte.to_ascii_uppercase() as usize - b'A' as usize + 1)
            })
            .ok_or("Excel column index overflow")?;
    }
    number
        .checked_sub(1)
        .ok_or_else(|| "Excel column must not be empty".into())
}

fn workbook_cell(
    worksheet: &Worksheet,
    excel_row: usize,
    column: usize,
) -> Result<&str, Box<dyn Error>> {
    if worksheet.is_csv() && column >= worksheet.header_row().len() {
        return Err(format!("workbook CSV has no Excel column {}", column + 1).into());
    }
    match worksheet.cell(excel_row, column) {
        Some(value) => Ok(value),
        None if !worksheet.is_csv() => Ok(""),
        None => Err(format!("workbook CSV has no Excel row {excel_row}").into()),
    }
}

fn legacy_slice(value: &str, start: usize, end: usize) -> Result<String, Box<dyn Error>> {
    let characters = value.chars().collect::<Vec<_>>();
    let start = start.max(1);
    let end = if end == 0 {
        characters.len().max(1)
    } else {
        end
    };
    if start > characters.len() {
        return Ok(String::new());
    }
    if end < start {
        return Err("legacy substring end precedes its start".into());
    }
    Ok(characters[start - 1..end.min(characters.len())]
        .iter()
        .collect())
}

pub fn proyectar_tablas_sql(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    bank: &str,
    statement: &str,
    user: &str,
    created_date: &str,
    allow_duplicate_period: bool,
    ctestc_out: &Path,
    ctestd_out: &Path,
) -> Result<(), Box<dyn Error>> {
    estados_cuenta::proyectar_tablas_sql(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
        bank,
        statement,
        user,
        created_date,
        allow_duplicate_period,
        ctestc_out,
        ctestd_out,
    )
}

fn read_source(
    source: impl Read,
    column_map_path: Option<&Path>,
    document_sides: &BTreeMap<String, String>,
    consolidate_itf: bool,
) -> Result<Vec<SourceMovement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(source);
    let headers = reader.headers()?.clone();
    let columns = resolve_source_columns(&headers, column_map_path)?;
    let workbook_row_column = headers.iter().position(|header| header == "workbook_row");

    let mut movements = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let csv_row = index + 2;
        let row_number = workbook_row_column
            .map(|column| {
                record[column]
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|row| *row > 0)
                    .ok_or_else(|| {
                        format!("row {csv_row}: workbook_row must be a positive integer")
                    })
            })
            .transpose()?
            .unwrap_or(csv_row);
        let date_value = columns.date.value(&record);
        if !valid_date(&date_value) {
            return Err(format!("row {row_number}: invalid movement date").into());
        }
        let document_type_value = columns.document_type.value(&record);
        if document_type_value.is_empty() {
            return Err(format!("row {row_number}: document type is required").into());
        }
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type_value.as_str()) {
            return Err(format!(
                "row {row_number}: unsupported bank document type {document_type_value}"
            )
            .into());
        }
        let side = document_sides.get(&document_type_value).ok_or_else(|| {
            format!("row {row_number}: document type {document_type_value} is not in Table 15")
        })?;
        let source_document_number = first_20_chars(&columns.document_number.value(&record));
        let document_number_value =
            normalize_document_number(&source_document_number, &document_type_value, row_number)?;
        let charge_source = columns.charge.value(&record);
        let credit_source = columns.credit.value(&record);
        let charge_value = parse_amount(&charge_source, row_number, "charge")?;
        let credit_value = parse_amount(&credit_source, row_number, "credit")?;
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
        let consolidate_value = columns
            .consolidate_itf
            .as_ref()
            .map(|column| column.value(&record))
            .unwrap_or_default();
        let consolidate_value = match consolidate_value.as_str() {
            "" | "N" => false,
            "S" => true,
            _ => {
                return Err(
                    format!("row {row_number}: consolidate_itf must be blank, S, or N").into(),
                );
            }
        };
        let itf_key_value = columns
            .itf_key
            .as_ref()
            .map(|column| column.value(&record))
            .unwrap_or_default();
        if consolidate_itf && consolidate_value && columns.itf_key.is_none() {
            return Err("bank import CSV needs an itf_key column to consolidate ITF rows".into());
        }
        // The recovered M03/M04 loader tags generated ND/0909 rows even with a blank keyword.
        let generated_model_itf = document_type_value == "ND" && document_number_value == "0909";
        if consolidate_itf && consolidate_value && itf_key_value.is_empty() && !generated_model_itf
        {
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
            date: date_value,
            reference: first_20_chars(&columns.reference.value(&record)),
            document_type: document_type_value,
            document_number: document_number_value,
            source_document_number,
            source_running_balance: columns
                .running_balance
                .as_ref()
                .map(|column| column.value(&record))
                .unwrap_or_default(),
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
            if movement.date >= grouped.date {
                grouped.date = movement.date;
                grouped.source_running_balance = movement.source_running_balance;
            }
            grouped.order = movement.order;
            grouped.row_number = movement.row_number;
            grouped.reference = "CONSOLIDADO ITF".to_owned();
        } else {
            let position = output.len();
            groups.insert(key, position);
            let mut movement = movement;
            movement.reference = "CONSOLIDADO ITF".to_owned();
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
