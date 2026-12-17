use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::sql_compat,
    vouchers::{column, deleted},
};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 35] = [
    "record_type",
    "parity",
    "subjournal",
    "voucher",
    "sequence",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "cost_center",
    "cost_center_label",
    "payment_method",
    "payment_method_label",
    "side",
    "us_amount",
    "mn_amount",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "glosa",
    "area",
    "area_label",
    "reference_annex_type",
    "reference_annex",
    "reference_annex_name",
    "reference_document_type",
    "reference_document_number",
    "reference_document_date",
    "exchange_rate_type",
    "exchange_rate_type_name",
    "rate_amount",
    "base_us_amount",
    "base_mn_amount",
];

struct Line {
    sequence: String,
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    cost_center: String,
    cost_center_label: String,
    payment_method: String,
    payment_method_label: String,
    side: String,
    us_amount: String,
    mn_amount: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    glosa: String,
    area: String,
    area_label: String,
    reference_annex_type: String,
    reference_annex: String,
    reference_annex_name: String,
    reference_document_type: String,
    reference_document_number: String,
    reference_document_date: String,
    exchange_rate_type: String,
    exchange_rate_type_name: String,
    rate_amount: String,
    base_us_amount: String,
    base_mn_amount: String,
}

pub fn emitir_detalle(
    details: &Path,
    accounts: Option<&Path>,
    annexes: Option<&Path>,
    tables: Option<&Path>,
    subjournal: &str,
    voucher: &str,
    sequence: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let subjournal = subjournal.trim();
    let voucher = voucher.trim();
    let sequence = sequence.trim();
    if subjournal.is_empty() || voucher.is_empty() || sequence.is_empty() {
        return Err("subjournal, voucher, and sequence must be nonempty".into());
    }

    let account_catalog = load_accounts(accounts)?;
    let annex_catalog = load_annexes(annexes)?;
    let table_catalog = load_tables(tables)?;
    let line = load_line(
        details,
        subjournal,
        voucher,
        sequence,
        &account_catalog,
        &annex_catalog,
        &table_catalog,
    )?;
    write_workpaper(out, subjournal, voucher, &line)
}

struct Account {
    name: String,
    tax_rate_type: String,
}

fn load_accounts(path: Option<&Path>) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(BTreeMap::new());
    };
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = ["PCUENTA", "PDESCRI", "PTASA"]
        .map(|name| column(&headers, name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let [code, name, tax_rate_type]: [usize; 3] = fields
        .try_into()
        .map_err(|_| "CTPLAN field list has an invalid length")?;
    let deleted_column = optional_deleted_column(&headers);
    let mut accounts = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, headers.len(), "CTPLAN", row_number)?;
        if catalog_row_is_deleted(&row, deleted_column, "CTPLAN", row_number)? {
            continue;
        }
        let key = sql_text(&row, code);
        if key.is_empty() {
            continue;
        }
        if accounts
            .insert(
                key.clone(),
                Account {
                    name: sql_text(&row, name),
                    tax_rate_type: sql_text(&row, tax_rate_type),
                },
            )
            .is_some()
        {
            return Err(format!("CTPLAN repeats account {key}").into());
        }
    }
    Ok(accounts)
}

fn load_annexes(path: Option<&Path>) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(BTreeMap::new());
    };
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = ["AVANEXO", "ACODANE", "ADESANE"]
        .map(|name| column(&headers, name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let [kind, code, name]: [usize; 3] = fields
        .try_into()
        .map_err(|_| "CTANEX field list has an invalid length")?;
    let deleted_column = optional_deleted_column(&headers);
    let mut annexes = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, headers.len(), "CTANEX", row_number)?;
        if catalog_row_is_deleted(&row, deleted_column, "CTANEX", row_number)? {
            continue;
        }
        let key = (sql_text(&row, kind), sql_text(&row, code));
        if annexes.insert(key.clone(), sql_text(&row, name)).is_some() {
            return Err(format!("CTANEX repeats annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(annexes)
}

fn load_tables(path: Option<&Path>) -> Result<BTreeMap<(String, String), String>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(BTreeMap::new());
    };
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = ["TCOD", "TCLAVE", "TDESCRI"]
        .map(|name| column(&headers, name))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let [table, code, name]: [usize; 3] = fields
        .try_into()
        .map_err(|_| "CTTABL field list has an invalid length")?;
    let deleted_column = optional_deleted_column(&headers);
    let mut tables = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        validate_width(&row, headers.len(), "CTTABL", row_number)?;
        if catalog_row_is_deleted(&row, deleted_column, "CTTABL", row_number)? {
            continue;
        }
        let key = (sql_text(&row, table), sql_text(&row, code));
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        if tables.insert(key.clone(), sql_text(&row, name)).is_some() {
            return Err(format!("CTTABL repeats Table {} code {}", key.0, key.1).into());
        }
    }
    Ok(tables)
}

fn load_line(
    path: &Path,
    selected_subjournal: &str,
    selected_voucher: &str,
    selected_sequence: &str,
    accounts: &BTreeMap<String, Account>,
    annexes: &BTreeMap<(String, String), String>,
    tables: &BTreeMap<(String, String), String>,
) -> Result<Line, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let fields = [
        "DSECUE", "DSUBDIA", "DCOMPRO", "DCUENTA", "DVANEXO", "DCODANE", "DCENCOS", "DMEDPAG",
        "DDH", "DUSIMPOR", "DMNIMPOR", "DTIPDOC", "DNUMDOC", "DFECDOC2", "DFECVEN2", "DXGLOSA",
        "DAREA", "DVANEXO2", "DCODANE2", "DTIPDOR", "DNUMDOR", "DFECDO2", "DTIPTAS", "DIMPTAS",
        "DIMPBUS", "DIMPBMN",
    ]
    .map(|name| column(&headers, name))
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let [
        sequence,
        subjournal,
        voucher,
        account,
        annex_type,
        annex,
        cost_center,
        payment_method,
        side,
        us_amount,
        mn_amount,
        document_type,
        document_number,
        document_date,
        due_date,
        glosa,
        area,
        reference_annex_type,
        reference_annex,
        reference_document_type,
        reference_document_number,
        reference_document_date,
        exchange_rate_type,
        rate_amount,
        base_us_amount,
        base_mn_amount,
    ]: [usize; 26] = fields
        .try_into()
        .map_err(|_| "CTCOMD field list has an invalid length")?;

    let mut selected = None;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        validate_width(&row, headers.len(), "CTCOMD", index + 2)?;
        if sql_text(&row, sequence) != selected_sequence
            || sql_text(&row, subjournal) != selected_subjournal
            || sql_text(&row, voucher) != selected_voucher
        {
            continue;
        }
        if selected.is_some() {
            return Err(format!(
                "CTCOMD repeats detail {selected_subjournal}/{selected_voucher}/{selected_sequence}"
            )
            .into());
        }

        let account_code = sql_text(&row, account);
        let account_record = accounts.get(&account_code);
        let annex_code = sql_text(&row, annex);
        let annex_kind = sql_text(&row, annex_type);
        let reference_code = sql_text(&row, reference_annex);
        let reference_kind = sql_text(&row, reference_annex_type);
        let cost_center_code = sql_text(&row, cost_center);
        let payment_code = sql_text(&row, payment_method);
        let area_code = sql_text(&row, area);
        let rate_code = sql_text(&row, exchange_rate_type);
        let rate_table = account_record.and_then(|account| match account.tax_rate_type.as_str() {
            "1" => Some("28"),
            "2" => Some("29"),
            _ => None,
        });

        selected = Some(Line {
            sequence: sql_text(&row, sequence),
            account: account_code.clone(),
            account_name: account_record
                .map(|account| account.name.clone())
                .unwrap_or_default(),
            annex_type: annex_kind.clone(),
            annex: annex_code.clone(),
            annex_name: annexes
                .get(&(annex_kind, annex_code))
                .cloned()
                .unwrap_or_default(),
            cost_center: cost_center_code.clone(),
            cost_center_label: ftexto_label("05", &cost_center_code, tables),
            payment_method: payment_code.clone(),
            payment_method_label: ftexto_label("S1", &payment_code, tables),
            side: sql_text(&row, side),
            us_amount: sql_amount(&row, us_amount)?,
            mn_amount: sql_amount(&row, mn_amount)?,
            document_type: sql_text(&row, document_type),
            document_number: sql_text(&row, document_number),
            document_date: sql_text(&row, document_date),
            due_date: sql_text(&row, due_date),
            glosa: sql_text(&row, glosa),
            area: area_code.clone(),
            area_label: ftexto_label("26", &area_code, tables),
            reference_annex_type: reference_kind.clone(),
            reference_annex: reference_code.clone(),
            reference_annex_name: annexes
                .get(&(reference_kind, reference_code))
                .cloned()
                .unwrap_or_default(),
            reference_document_type: sql_text(&row, reference_document_type),
            reference_document_number: sql_text(&row, reference_document_number),
            reference_document_date: sql_text(&row, reference_document_date),
            exchange_rate_type: rate_code.clone(),
            exchange_rate_type_name: rate_table
                .and_then(|table| tables.get(&(table.to_owned(), rate_code)))
                .map(|name| name.chars().take(55).collect())
                .unwrap_or_default(),
            rate_amount: sql_amount(&row, rate_amount)?,
            base_us_amount: sql_amount(&row, base_us_amount)?,
            base_mn_amount: sql_amount(&row, base_mn_amount)?,
        });
    }
    selected.ok_or_else(|| {
        format!("CTCOMD has no detail {selected_subjournal}/{selected_voucher}/{selected_sequence}")
            .into()
    })
}

fn ftexto_label(table: &str, code: &str, tables: &BTreeMap<(String, String), String>) -> String {
    if code.is_empty() {
        return String::new();
    }
    match tables.get(&(table.to_owned(), code.to_owned())) {
        Some(name) => format!("{code:<12} {}", name.chars().take(40).collect::<String>()),
        None => code.to_owned(),
    }
}

fn write_workpaper(
    out: impl Write,
    subjournal: &str,
    voucher: &str,
    line: &Line,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "detail",
        "partial",
        subjournal,
        voucher,
        &line.sequence,
        &line.account,
        &line.account_name,
        &line.annex_type,
        &line.annex,
        &line.annex_name,
        &line.cost_center,
        &line.cost_center_label,
        &line.payment_method,
        &line.payment_method_label,
        &line.side,
        &line.us_amount,
        &line.mn_amount,
        &line.document_type,
        &line.document_number,
        &line.document_date,
        &line.due_date,
        &line.glosa,
        &line.area,
        &line.area_label,
        &line.reference_annex_type,
        &line.reference_annex,
        &line.reference_annex_name,
        &line.reference_document_type,
        &line.reference_document_number,
        &line.reference_document_date,
        &line.exchange_rate_type,
        &line.exchange_rate_type_name,
        &line.rate_amount,
        &line.base_us_amount,
        &line.base_mn_amount,
    ])?;
    writer.flush()?;
    Ok(())
}

fn sql_text(row: &StringRecord, index: usize) -> String {
    sql_compat::decode_sql_text(&row[index])
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn sql_amount(row: &StringRecord, index: usize) -> Result<String, Box<dyn Error>> {
    let value = sql_text(row, index);
    if value.is_empty() {
        return Ok("0.00".to_owned());
    }
    Ok(money(cents(&value)?))
}

fn validate_width(
    row: &StringRecord,
    expected: usize,
    table: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if row.len() != expected {
        return Err(format!("{table} row {row_number} has the wrong number of columns").into());
    }
    Ok(())
}

fn optional_deleted_column(headers: &StringRecord) -> Option<usize> {
    headers
        .iter()
        .position(|header| header.trim() == "_deleted")
}

fn catalog_row_is_deleted(
    row: &StringRecord,
    deleted_column: Option<usize>,
    catalog: &str,
    row_number: usize,
) -> Result<bool, Box<dyn Error>> {
    let Some(index) = deleted_column else {
        return Ok(false);
    };
    deleted(&row[index]).map_err(|error| format!("{catalog} row {row_number}: {error}").into())
}
