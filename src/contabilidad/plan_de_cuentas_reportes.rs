use crate::vouchers::column;
use csv::Writer;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub fn automaticas(
    accounts_path: &Path,
    start: &str,
    end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let start = bound(start);
    let end = bound(end);
    if !start.is_empty() && !end.is_empty() && start > end {
        return Err("account start must not be after account end".into());
    }

    let data = fs::read(accounts_path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let registration_mode = headers
        .iter()
        .position(|header| header == "registration_mode");
    let mut seen_accounts = HashSet::new();
    let mut accounts = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        let account = row[code].to_owned();
        if account.is_empty() || row[name].trim().is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if !seen_accounts.insert(account.clone()) {
            return Err(format!("row {row_number}: duplicate account {account}").into());
        }
        let mode = registration_mode
            .map(|column| row[column].trim())
            .unwrap_or("");
        if !matches!(mode, "" | "M" | "A") {
            return Err(format!(
                "row {row_number}: invalid registration mode for account {account}"
            )
            .into());
        }
        if mode == "A"
            && (start.is_empty() || account.as_str() >= start)
            && (end.is_empty() || account.as_str() <= end)
        {
            if !matches!(row[kind].as_ref(), "A" | "P" | "G" | "V" | "O" | "M") {
                return Err(format!(
                    "row {row_number}: invalid type for automatic account {account}"
                )
                .into());
            }
            accounts.push((account, row[name].to_owned(), row[kind].to_owned()));
        }
    }
    accounts.sort_by(|left, right| left.0.cmp(&right.0));

    let mut writer = Writer::from_writer(out);
    writer.write_record(["code", "name", "type"])?;
    for (code, name, kind) in accounts {
        writer.write_record([code, name, kind])?;
    }
    writer.flush()?;
    Ok(())
}

fn bound(value: &str) -> &str {
    if value == "-" { "" } else { value }
}

pub fn emitir_cuentas(
    accounts_path: &Path,
    start: &str,
    end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let start = bound(start);
    let end = bound(end);
    for (label, value) in [("account start", start), ("account end", end)] {
        if !value.is_empty()
            && (value.len() > 8 || !value.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(format!("{label} must be - or one to eight digits").into());
        }
    }
    if !start.is_empty() && !end.is_empty() && start > end {
        return Err("account start must not be after account end".into());
    }

    let data = fs::read(accounts_path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut seen_accounts = HashSet::new();
    let mut accounts = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        let active = match deleted.map(|column| row[column].as_ref()) {
            Some("true") => false,
            Some("false") => true,
            Some(_) => return Err(format!("row {row_number}: invalid _deleted value").into()),
            None => true,
        };
        if !active {
            continue;
        }
        let account = row[code].to_owned();
        if account.is_empty() || account.len() > 8 || !account.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("row {row_number}: invalid account code {account}").into());
        }
        if row[name].trim().is_empty() {
            return Err(format!("row {row_number}: account {account} has no name").into());
        }
        if (!start.is_empty() && account.as_str() < start)
            || (!end.is_empty() && account.as_str() > end)
        {
            continue;
        }
        if !seen_accounts.insert(account.clone()) {
            return Err(format!("row {row_number}: duplicate account {account}").into());
        }
        accounts.push((account, row));
    }
    accounts.sort_by(|left, right| left.0.cmp(&right.0));

    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    for (_, row) in accounts {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn por_formato(
    accounts_path: &Path,
    formats_path: &Path,
    table: &str,
    detail: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let format_column = match table {
        "10" => "balance_sheet_format",
        "11" => "income_function_format",
        "12" => "cost_format",
        "13" => "income_nature_format",
        "20" => "alternate_balance_sheet_format",
        "21" => "alternate_income_function_format",
        "23" => "alternate_income_nature_format",
        "71" => "alternate_income_expenses_format",
        "72" => "alternate_costs_format",
        _ => return Err("format table must be 10, 11, 12, 13, 20, 21, 23, 71, or 72".into()),
    };
    if !matches!(detail, "resumidos" | "completos") {
        return Err("detail must be resumidos or completos".into());
    }

    let format_data = fs::read(formats_path)?;
    super::formatos_cuenta::keys(&format_data)?;
    let format_names = read_format_names(&format_data, table)?;
    let account_data = fs::read(accounts_path)?;
    let mut reader = csv::Reader::from_reader(account_data.as_slice());
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let assigned_format = headers.iter().position(|header| header == format_column);
    let detail_columns: &[&str] = if detail == "resumidos" {
        &["annex_type", "requires_cost_center"]
    } else {
        &[
            "balance_level",
            "annex_type",
            "reference_annex_type",
            "requires_cost_center",
            "requires_document_reference",
            "requires_due_date",
            "requires_area",
            "reference_currency",
            "requires_document_reference_2",
            "bank_reconciliation",
            "inflation_adjustment",
            "requires_payment_method",
            "tax_rate_type",
            "registration_mode",
            "debit_destination",
            "credit_destination",
        ]
    };
    let mut output_headers = vec![
        "code".to_owned(),
        "name".to_owned(),
        "type".to_owned(),
        "format_code".to_owned(),
        "format_name".to_owned(),
    ];
    output_headers.extend(detail_columns.iter().map(|column| (*column).to_owned()));

    let mut seen_accounts = HashSet::new();
    let mut accounts = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {row_number}: account row has the wrong number of columns").into(),
            );
        }
        let account = row[code].to_owned();
        if account.is_empty() || row[name].trim().is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        if !seen_accounts.insert(account.clone()) {
            return Err(format!("row {row_number}: duplicate account {account}").into());
        }
        let format_code = assigned_format
            .map(|column| row[column].trim())
            .unwrap_or_default();
        if format_code.is_empty() {
            continue;
        }
        let mut fields = vec![
            account.clone(),
            row[name].to_owned(),
            row[kind].to_owned(),
            format_code.to_owned(),
            format_names.get(format_code).cloned().unwrap_or_default(),
        ];
        fields.extend(detail_columns.iter().map(|field| {
            headers
                .iter()
                .position(|header| header == *field)
                .map(|column| row[column].to_owned())
                .unwrap_or_default()
        }));
        accounts.push((format_code.to_owned(), account, fields));
    }
    accounts.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));

    let mut writer = Writer::from_writer(out);
    writer.write_record(&output_headers)?;
    for (_, _, fields) in accounts {
        writer.write_record(fields)?;
    }
    writer.flush()?;
    Ok(())
}

fn read_format_names(
    data: &[u8],
    selected_table: &str,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if &row[table] == selected_table {
            names.insert(row[code].to_owned(), row[name].to_owned());
        }
    }
    Ok(names)
}
