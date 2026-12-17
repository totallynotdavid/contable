use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        comprobantes::{
            self,
            conversion::{SeleccionTasa, TipoConversion, TipoConversionDiaria},
        },
        cuentas_bancos, plan_de_cuentas, subdiarios, tipos_documento,
    },
    vouchers::column,
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const RECEIPT_HEADERS: [&str; 20] = [
    "date",
    "subjournal",
    "voucher",
    "bank_account",
    "cheque_number",
    "bank_document_type",
    "currency",
    "area",
    "cost_center",
    "payment_method",
    "reference_annex",
    "payee_annex_type",
    "payee_annex",
    "payee_name",
    "concept",
    "amount",
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];
const RESERVED_FIELDS: [&str; 10] = [
    "date",
    "subjournal",
    "voucher",
    "currency",
    "account",
    "side",
    "amount",
    "mn_amount",
    "us_amount",
    "sequence",
];

fn read_records(
    path: &Path,
    label: &str,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    read_records_bytes(&fs::read(path)?, label)
}

fn read_records_bytes(
    data: &[u8],
    label: &str,
) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{label} has empty or duplicate columns").into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.iter().any(|row| row.len() != headers.len()) {
        return Err(format!("{label} has a row with the wrong number of fields").into());
    }
    Ok((headers, rows))
}

fn values(headers: &csv::StringRecord, row: &csv::StringRecord) -> BTreeMap<String, String> {
    headers
        .iter()
        .zip(row.iter())
        .map(|(header, value)| {
            (
                header.to_owned(),
                if value == "-" {
                    String::new()
                } else {
                    value.to_owned()
                },
            )
        })
        .collect()
}

fn check_headers(
    headers: &csv::StringRecord,
    required: &[&str],
    journal_columns: &HashSet<String>,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    for field in required {
        if !headers.iter().any(|header| header == *field) {
            return Err(format!("{label} is missing {field}").into());
        }
    }
    for header in headers {
        if required.contains(&header)
            || (journal_columns.contains(header)
                && !RESERVED_FIELDS.contains(&header)
                && header != "sequence")
        {
            continue;
        }
        return Err(format!("{label} has unsupported column {header}").into());
    }
    Ok(())
}

fn conversion<'a>(
    receipt: &'a BTreeMap<String, String>,
    rates: &'a Path,
) -> Result<TipoConversion<'a>, Box<dyn Error>> {
    match receipt["conversion_type"].as_str() {
        "M" | "V" => {
            if ["rate_date", "rate_selection", "custom_rate"]
                .iter()
                .any(|field| !receipt[*field].is_empty())
            {
                return Err("M/V conversion uses the cheque date only".into());
            }
            Ok(TipoConversion::Diaria {
                tasas: rates,
                tipo: TipoConversionDiaria::from_code(&receipt["conversion_type"])
                    .ok_or("conversion_type must be M, V, F, or C")?,
            })
        }
        "F" => {
            if !comprobantes::valid_date(&receipt["rate_date"])
                || !matches!(receipt["rate_selection"].as_str(), "buy" | "sell")
                || !receipt["custom_rate"].is_empty()
            {
                return Err("F conversion needs a rate date and buy or sell selection".into());
            }
            Ok(TipoConversion::Fecha {
                tasas: rates,
                fecha: &receipt["rate_date"],
                seleccion: SeleccionTasa::from_code(&receipt["rate_selection"])
                    .ok_or("F conversion needs a rate date and buy or sell selection")?,
            })
        }
        "C" => {
            if !receipt["rate_date"].is_empty()
                || !receipt["rate_selection"].is_empty()
                || receipt["custom_rate"].is_empty()
            {
                return Err("C conversion needs a custom rate only".into());
            }
            Ok(TipoConversion::Especial {
                tasa: &receipt["custom_rate"],
            })
        }
        _ => Err("conversion_type must be M, V, F, or C".into()),
    }
}

pub fn generar(
    receipt_path: &Path,
    details_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    bank_accounts_path: &Path,
    subjournals_path: &Path,
    document_types_path: &Path,
    rates_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let details = fs::read(details_path)?;
    generar_desde_datos(
        receipt_path,
        &details,
        journal_path,
        accounts_path,
        bank_accounts_path,
        subjournals_path,
        document_types_path,
        rates_path,
        out,
    )
}

pub(crate) fn generar_desde_datos(
    receipt_path: &Path,
    details_data: &[u8],
    journal_path: &Path,
    accounts_path: &Path,
    bank_accounts_path: &Path,
    subjournals_path: &Path,
    document_types_path: &Path,
    rates_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (receipt_headers, receipt_rows) = read_records(receipt_path, "cheque receipt")?;
    if receipt_headers.iter().ne(RECEIPT_HEADERS) || receipt_rows.len() != 1 {
        return Err(format!(
            "cheque receipt must contain the columns {} and exactly one row",
            RECEIPT_HEADERS.join(",")
        )
        .into());
    }
    let receipt = values(&receipt_headers, &receipt_rows[0]);
    let date = &receipt["date"];
    let bank_code = &receipt["bank_account"];
    let cheque_number = &receipt["cheque_number"];
    if !comprobantes::valid_date(date)
        || receipt["subjournal"].is_empty()
        || receipt["voucher"].is_empty()
        || bank_code.is_empty()
        || cheque_number.is_empty()
        || receipt["concept"].is_empty()
        || !matches!(receipt["currency"].as_str(), "MN" | "US")
    {
        return Err(
            "cheque receipt needs its date, voucher, bank, cheque number, concept, and currency"
                .into(),
        );
    }
    let payee_type = &receipt["payee_annex_type"];
    let payee_annex = &receipt["payee_annex"];
    if payee_type.is_empty() != payee_annex.is_empty() {
        return Err("payee annex type and code must be supplied together".into());
    }

    let subjournals = subdiarios::load_names(subjournals_path)?;
    if !subjournals.contains_key(&receipt["subjournal"]) {
        return Err(format!("unknown subjournal {}", receipt["subjournal"]).into());
    }
    let bank = cuentas_bancos::load_report_accounts(bank_accounts_path)?
        .into_iter()
        .find(|bank| bank.code == *bank_code)
        .ok_or_else(|| format!("unknown bank account {bank_code}"))?;
    if bank.currency != receipt["currency"] || bank.ledger_account.is_empty() {
        return Err(format!(
            "bank account {bank_code} currency or ledger account does not match the receipt"
        )
        .into());
    }

    let accounts = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let bank_settings = accounts
        .get(&bank.ledger_account)
        .ok_or_else(|| format!("unknown bank ledger account {}", bank.ledger_account))?;
    if bank_settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        || bank_settings.bank_reconciliation != "S"
    {
        return Err(format!(
            "bank ledger account {} must be a posting account configured for Table 15",
            bank.ledger_account
        )
        .into());
    }

    let table15 = tipos_documento::load_names(document_types_path, "15")?;
    let bank_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let bank_document_type = &receipt["bank_document_type"];
    if !table15.contains_key(bank_document_type)
        || bank_sides.get(bank_document_type).map(String::as_str) != Some("H")
    {
        return Err(format!(
            "bank document type {bank_document_type} must be an active Table 15 credit type"
        )
        .into());
    }

    let (detail_headers, detail_rows) = read_records_bytes(details_data, "cheque details")?;
    if detail_rows.is_empty() {
        return Err("cheque details have no rows".into());
    }
    if detail_rows.len() > 9_998 {
        return Err("cheque voucher exceeds the 9,999-line sequence limit".into());
    }
    let (journal_headers, journal_rows) = read_records(journal_path, "journal")?;
    let mut journal_columns = HashSet::new();
    journal_columns.extend(journal_headers.iter().map(str::to_owned));
    for field in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "sequence",
        "account",
        "side",
        "amount",
        "annex",
        "document_type",
        "document_number",
        "document_date",
    ] {
        if !journal_columns.contains(field) {
            return Err(format!("journal is missing {field} column").into());
        }
    }
    if journal_columns.contains("mn_amount") || journal_columns.contains("us_amount") {
        return Err("journal cannot use reserved bimonetary amount columns".into());
    }
    check_headers(
        &detail_headers,
        &["account", "side", "amount"],
        &journal_columns,
        "cheque details",
    )?;
    if !receipt["payee_name"].is_empty() && !journal_columns.contains("payee_name") {
        return Err("journal is missing payee_name needed to preserve the cheque payee".into());
    }
    for field in ["area", "cost_center", "payment_method", "reference_annex"] {
        if !receipt[field].is_empty() && !journal_columns.contains(field) {
            return Err(format!("journal is missing {field} needed by the cheque receipt").into());
        }
    }
    let bank_account_column = column(&journal_headers, "account")?;
    let bank_annex_column = column(&journal_headers, "annex")?;
    let currency_column = column(&journal_headers, "currency")?;
    let document_type_column = column(&journal_headers, "document_type")?;
    let document_number_column = column(&journal_headers, "document_number")?;
    if journal_rows.iter().any(|row| {
        row[bank_account_column] == bank.ledger_account
            && row[bank_annex_column] == bank.code
            && row[currency_column] == bank.currency
            && row[document_type_column] == *bank_document_type
            && row[document_number_column] == *cheque_number
    }) {
        return Err(format!("cheque {cheque_number} already exists for bank {bank_code}").into());
    }

    let table06 = tipos_documento::load_names(document_types_path, "06")?;
    let mut input_headers = csv::StringRecord::new();
    for header in &journal_headers {
        if header != "currency" {
            input_headers.push_field(header);
        }
    }
    let has_payment_method_column = input_headers
        .iter()
        .any(|header| header == "payment_method");
    if bank_settings.requires_payment_method == "S" && !has_payment_method_column {
        return Err(format!(
            "journal is missing payment_method column for account {}",
            bank.ledger_account
        )
        .into());
    }
    comprobantes::validate_payment_method_value(
        &bank.ledger_account,
        bank_settings.requires_payment_method == "S",
        Some(&receipt["payment_method"]),
    )
    .map_err(|error| format!("cheque receipt: {error}"))?;

    let amount_column = column(&input_headers, "amount")?;
    let mut detail_input_rows = Vec::new();
    let mut has_payee_account = false;
    for (index, record) in detail_rows.iter().enumerate() {
        let detail = values(&detail_headers, record);
        let account_code = &detail["account"];
        let settings = accounts.get(account_code).ok_or_else(|| {
            format!(
                "cheque detail row {} has unknown account {account_code}",
                index + 2
            )
        })?;
        if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!("title account {account_code} cannot receive entries").into());
        }
        if settings.requires_payment_method == "S" && !has_payment_method_column {
            return Err(format!(
                "cheque detail row {}: journal is missing payment_method column for account {account_code}",
                index + 2
            )
            .into());
        }
        comprobantes::validate_payment_method_value(
            account_code,
            settings.requires_payment_method == "S",
            detail.get("payment_method").map(String::as_str),
        )
        .map_err(|error| format!("cheque detail row {}: {error}", index + 2))?;
        if !matches!(detail["side"].as_str(), "D" | "H") {
            return Err(format!("cheque detail row {} side must be D or H", index + 2).into());
        }
        let document_table = if settings.bank_reconciliation == "S" {
            "15"
        } else {
            "06"
        };
        let allowed_document_types = if document_table == "15" {
            &table15
        } else {
            &table06
        };
        if !detail
            .get("document_type")
            .is_none_or(|kind| kind.is_empty() || allowed_document_types.contains_key(kind))
        {
            return Err(format!(
                "cheque detail row {} has an unknown Table {document_table} document type",
                index + 2
            )
            .into());
        }
        let amount = cents(&detail["amount"])?;
        if amount <= 0 {
            return Err(format!("cheque detail row {} amount must be positive", index + 2).into());
        }
        for field in ["document_date", "due_date", "document_reference_2_date"] {
            if let Some(value) = detail.get(field)
                && !value.is_empty()
                && !comprobantes::valid_date(value)
            {
                return Err(format!("cheque detail row {} has invalid {field}", index + 2).into());
            }
        }

        let annex = match detail.get("annex").filter(|value| !value.is_empty()) {
            Some(annex) => annex.to_owned(),
            None if !payee_annex.is_empty() && settings.annex_type == *payee_type => {
                has_payee_account = true;
                payee_annex.clone()
            }
            None => String::new(),
        };
        if !payee_annex.is_empty() && settings.annex_type == *payee_type {
            has_payee_account = true;
        }
        let mut row = vec![String::new(); input_headers.len()];
        for (column, header) in input_headers.iter().enumerate() {
            row[column] = match header {
                "date" => date.clone(),
                "subjournal" => receipt["subjournal"].clone(),
                "voucher" => receipt["voucher"].clone(),
                "account" => account_code.clone(),
                "side" => detail["side"].clone(),
                "amount" => money(amount),
                "sequence" => format!("{:04}", index + 2),
                "annex" => annex.clone(),
                "area" | "cost_center" => detail
                    .get(header)
                    .filter(|value| !value.is_empty())
                    .cloned()
                    .unwrap_or_else(|| receipt.get(header).cloned().unwrap_or_default()),
                "payment_method" => detail.get(header).cloned().unwrap_or_default(),
                "memo" => detail
                    .get(header)
                    .filter(|value| !value.is_empty())
                    .cloned()
                    .unwrap_or_else(|| receipt["concept"].clone()),
                field => detail.get(field).cloned().unwrap_or_default(),
            };
        }
        if row[amount_column].is_empty() {
            return Err("cheque detail amount was not written".into());
        }
        detail_input_rows.push(row);
    }
    if !payee_annex.is_empty() && !has_payee_account {
        return Err(format!("no cheque detail account uses payee annex type {payee_type}").into());
    }

    let cheque_amount = cents(&receipt["amount"])?;
    if cheque_amount <= 0 {
        return Err("cheque amount must be positive".into());
    }
    let mut bank_row = vec![String::new(); input_headers.len()];
    for (index, header) in input_headers.iter().enumerate() {
        bank_row[index] = match header {
            "date" => date.clone(),
            "subjournal" => receipt["subjournal"].clone(),
            "voucher" => receipt["voucher"].clone(),
            "account" => bank.ledger_account.clone(),
            "side" => "H".to_owned(),
            "amount" => money(cheque_amount),
            "sequence" => "0001".to_owned(),
            "annex" => bank.code.clone(),
            "document_type" => bank_document_type.clone(),
            "document_number" => cheque_number.clone(),
            "document_date" => date.clone(),
            "reference_annex" | "cost_center" | "area" | "payment_method" => {
                receipt.get(header).cloned().unwrap_or_default()
            }
            "memo" => receipt["concept"].clone(),
            "payee_name" => receipt["payee_name"].clone(),
            field => receipt.get(field).cloned().unwrap_or_default(),
        };
    }
    let mut input_writer = csv::Writer::from_writer(Vec::new());
    input_writer.write_record(&input_headers)?;
    input_writer.write_record(bank_row)?;
    for row in detail_input_rows {
        input_writer.write_record(row)?;
    }

    let input = input_writer.into_inner()?;
    let converted = comprobantes::conversion::convertir_bytes(
        &input,
        &receipt["currency"],
        conversion(&receipt, rates_path)?,
    )?;
    let mut converted_reader = csv::Reader::from_reader(converted.as_slice());
    let converted_headers = converted_reader.headers()?.clone();
    let side_column = column(&converted_headers, "side")?;
    let mn_column = column(&converted_headers, "mn_amount")?;
    let us_column = column(&converted_headers, "us_amount")?;
    let mut debit_mn = 0_i128;
    let mut credit_mn = 0_i128;
    let mut debit_us = 0_i128;
    let mut credit_us = 0_i128;
    let mut rows = Vec::new();
    for record in converted_reader.records() {
        let row = record?;
        let mn = cents(&row[mn_column])?;
        let us = cents(&row[us_column])?;
        if row.get(side_column) == Some("D") {
            debit_mn = debit_mn.checked_add(mn).ok_or("cheque MN total overflow")?;
            debit_us = debit_us.checked_add(us).ok_or("cheque US total overflow")?;
        } else {
            credit_mn = credit_mn
                .checked_add(mn)
                .ok_or("cheque MN total overflow")?;
            credit_us = credit_us
                .checked_add(us)
                .ok_or("cheque US total overflow")?;
        }
        rows.push(row);
    }
    if debit_mn != credit_mn || debit_us != credit_us {
        return Err("cheque lines do not balance in both currencies".into());
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&converted_headers)?;
    for row in &rows {
        writer.write_record(row)?;
    }
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
