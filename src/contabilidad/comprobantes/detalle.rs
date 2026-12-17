use crate::{
    contabilidad::{anexos, plan_de_cuentas, tipos_documento},
    vouchers::{self, column},
};
use std::{collections::HashSet, error::Error};

#[derive(Clone, Copy)]
enum FieldSetting {
    Enabled,
    Disabled,
}

struct DocumentFields<'a> {
    table: &'a str,
    type_field: &'a str,
    number_field: &'a str,
    date_field: &'a str,
}

pub(super) fn validar(
    accounts: &[u8],
    journal: &[u8],
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validar_detalles(accounts, journal, annex_data, document_type_data, false)
}

pub(super) fn validar_nuevo_comprobante(
    accounts: &[u8],
    journal: &[u8],
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validar_detalles(accounts, journal, annex_data, document_type_data, true)
}

fn validar_detalles(
    accounts: &[u8],
    journal: &[u8],
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
    require_balance_level_annex: bool,
) -> Result<(), Box<dyn Error>> {
    let accounts = plan_de_cuentas::load_account_settings(accounts)?;
    let annexes = annex_data.map(anexos::load_keys).transpose()?;
    let document_types = document_type_data
        .map(tipos_documento::load_keys)
        .transpose()?;
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let account_column = column(&headers, "account")?;
    let is_deleted = headers.iter().position(|name| name == "_deleted");

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("row {row_number}: {error}"))?
            {
                continue;
            }
        }
        let account_code = &row[account_column];
        let settings = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;

        validate_annex(
            &row,
            &headers,
            row_number,
            account_code,
            "annex",
            &settings.annex_type,
            require_balance_level_annex && settings.requires_annex(),
            annexes.as_ref(),
        )?;
        validate_annex(
            &row,
            &headers,
            row_number,
            account_code,
            "reference_annex",
            &settings.reference_annex_type,
            false,
            annexes.as_ref(),
        )?;

        let document_table = if settings.bank_reconciliation == "S" {
            "15"
        } else {
            "06"
        };
        validate_document_reference(
            &row,
            &headers,
            row_number,
            account_code,
            DocumentFields {
                table: document_table,
                type_field: "document_type",
                number_field: "document_number",
                date_field: "document_date",
            },
            if settings.requires_document_reference == "S"
                || settings.balance_level.includes_document()
            {
                FieldSetting::Enabled
            } else {
                FieldSetting::Disabled
            },
            document_types.as_ref(),
        )?;
        validate_date_field(
            &row,
            &headers,
            row_number,
            account_code,
            "due_date",
            if settings.requires_due_date == "S" {
                FieldSetting::Enabled
            } else {
                FieldSetting::Disabled
            },
        )?;
        validate_document_reference(
            &row,
            &headers,
            row_number,
            account_code,
            DocumentFields {
                table: document_table,
                type_field: "document_reference_2_type",
                number_field: "document_reference_2_number",
                date_field: "document_reference_2_date",
            },
            if settings.requires_document_reference_2 == "S" {
                FieldSetting::Enabled
            } else {
                FieldSetting::Disabled
            },
            document_types.as_ref(),
        )?;
        validate_payment_method(
            &row,
            &headers,
            row_number,
            account_code,
            if settings.requires_payment_method == "S" {
                FieldSetting::Enabled
            } else {
                FieldSetting::Disabled
            },
        )?;
    }
    Ok(())
}

fn value<'a>(
    row: &'a csv::StringRecord,
    headers: &csv::StringRecord,
    field: &str,
) -> Option<&'a str> {
    headers
        .iter()
        .position(|header| header == field)
        .map(|index| &row[index])
}

fn validate_annex(
    row: &csv::StringRecord,
    headers: &csv::StringRecord,
    row_number: usize,
    account: &str,
    field: &str,
    annex_type: &str,
    required: bool,
    annexes: Option<&HashSet<(String, String)>>,
) -> Result<(), Box<dyn Error>> {
    let code = value(row, headers, field);
    if required && annex_type.is_empty() {
        return Err(format!(
            "row {row_number}: account {account} requires an annex type for balance level 2 or 3"
        )
        .into());
    }
    if annex_type.is_empty() {
        if code.is_some_and(|code| !code.is_empty()) {
            return Err(format!(
                "row {row_number}: account {account} is not configured for {field}"
            )
            .into());
        }
        return Ok(());
    }

    let Some(code) = code else {
        if required {
            return Err(format!(
                "row {row_number}: journal is missing {field} column for account {account}"
            )
            .into());
        }
        return Ok(());
    };
    if code.is_empty() {
        if required {
            return Err(format!("row {row_number}: account {account} requires {field}").into());
        }
        return Ok(());
    }
    let annexes = annexes.ok_or_else(|| format!("{field} requires an annex CSV"))?;
    if !annexes.contains(&(annex_type.to_owned(), code.to_owned())) {
        return Err(format!("row {row_number}: unknown {field} {annex_type}/{code}").into());
    }
    Ok(())
}

fn validate_document_reference(
    row: &csv::StringRecord,
    headers: &csv::StringRecord,
    row_number: usize,
    account: &str,
    fields: DocumentFields<'_>,
    setting: FieldSetting,
    document_types: Option<&HashSet<(String, String)>>,
) -> Result<(), Box<dyn Error>> {
    let DocumentFields {
        table,
        type_field,
        number_field,
        date_field,
    } = fields;
    let field_names = [type_field, number_field, date_field];
    let values: Vec<_> = field_names
        .iter()
        .map(|field| value(row, headers, field))
        .collect();
    let required = matches!(setting, FieldSetting::Enabled);
    let has_value = values
        .iter()
        .any(|value| value.is_some_and(|value| !value.is_empty()));
    if !required && !has_value {
        return Ok(());
    }

    for (field, field_value) in field_names.iter().zip(&values) {
        if field_value.is_none() {
            return Err(format!(
                "row {row_number}: journal is missing {field} column for account {account}"
            )
            .into());
        }
        if field_value.unwrap().is_empty() {
            let message = if required {
                format!("account {account} requires {field}")
            } else {
                format!("incomplete {type_field} fields: missing {field}")
            };
            return Err(format!("row {row_number}: {message}").into());
        }
    }

    let document_type = values[0].unwrap();
    if !document_types
        .ok_or_else(|| format!("{type_field} requires a document types CSV"))?
        .contains(&(table.to_owned(), document_type.to_owned()))
    {
        return Err(
            format!("row {row_number}: unknown document type {table}/{document_type}").into(),
        );
    }
    let date = values[2].unwrap();
    if !super::valid_date(date) {
        return Err(format!("row {row_number}: invalid {date_field}").into());
    }
    Ok(())
}

fn validate_date_field(
    row: &csv::StringRecord,
    headers: &csv::StringRecord,
    row_number: usize,
    account: &str,
    field: &str,
    setting: FieldSetting,
) -> Result<(), Box<dyn Error>> {
    let date = value(row, headers, field);
    let required = matches!(setting, FieldSetting::Enabled);
    let Some(date) = date else {
        if required {
            return Err(format!(
                "row {row_number}: journal is missing {field} column for account {account}"
            )
            .into());
        }
        return Ok(());
    };
    if date.is_empty() {
        if required {
            return Err(format!("row {row_number}: account {account} requires {field}").into());
        }
        return Ok(());
    }
    if !super::valid_date(date) {
        return Err(format!("row {row_number}: invalid {field}").into());
    }
    Ok(())
}

fn validate_payment_method(
    row: &csv::StringRecord,
    headers: &csv::StringRecord,
    row_number: usize,
    account: &str,
    setting: FieldSetting,
) -> Result<(), Box<dyn Error>> {
    let payment_method = value(row, headers, "payment_method");
    if matches!(setting, FieldSetting::Enabled) && payment_method.is_none() {
        return Err(format!(
            "row {row_number}: journal is missing payment_method column for account {account}"
        )
        .into());
    }
    super::validate_payment_method_value(
        account,
        matches!(setting, FieldSetting::Enabled),
        payment_method,
    )
    .map_err(|error| format!("row {row_number}: {error}"))?;
    Ok(())
}
