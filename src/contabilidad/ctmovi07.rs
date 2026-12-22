use super::ctmovi09::{self, Row};
use crate::contabilidad::comprobantes;
use crate::vouchers;
use csv::{Reader, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const ORDER_HEADERS: [&str; 6] = [
    "company", "number", "type", "status", "currency", "provider",
];
const RECEIPT_HEADERS: [&str; 7] = [
    "warehouse",
    "receipt_type",
    "receipt_number",
    "order_company",
    "order_number",
    "receipt_date",
    "currency",
];
const LINE_SOURCE_HEADERS: [&str; 9] = [
    "warehouse",
    "receipt_type",
    "receipt_number",
    "item",
    "inventory_code",
    "description",
    "quantity",
    "unit_price",
    "currency",
];
const SELECTION_HEADERS: [&str; 3] = ["warehouse", "receipt_type", "receipt_number"];
const SOURCE_FIELDS: [&str; 12] = [
    "source_order_company",
    "source_order_number",
    "source_receipt_warehouse",
    "source_receipt_type",
    "source_receipt_number",
    "source_receipt_item",
    "source_inventory_code",
    "source_item_description",
    "source_item_quantity",
    "source_item_unit_price",
    "source_item_amount",
    "source_item_currency",
];

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ReceiptKey {
    warehouse: String,
    receipt_type: String,
    receipt_number: String,
}

#[derive(Clone)]
struct ReceiptLine {
    key: ReceiptKey,
    item: String,
    inventory_code: String,
    description: String,
    quantity: String,
    unit_price: String,
    amount: String,
    currency: String,
    detail: Row,
}

pub fn preparar_journal(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    preparar_journal_para_modulo(path, "CTMOVI07", out)
}

pub(crate) fn preparar_journal_para_modulo(
    path: &Path,
    module_name: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut prepared = Vec::new();
    ctmovi09::preparar_journal(path, &mut prepared)?;
    let mut reader = Reader::from_reader(prepared.as_slice());
    let mut headers = reader.headers()?.clone();
    let existing: HashSet<_> = headers.iter().collect();
    if SOURCE_FIELDS.iter().any(|field| existing.contains(field)) {
        return Err(format!("journal already has {module_name} source-order columns").into());
    }
    let original_len = headers.len();
    for field in SOURCE_FIELDS {
        headers.push_field(field);
    }
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(&headers)?;
    for record in reader.records() {
        let record = record?;
        if record.len() != original_len {
            return Err("journal row has a different number of columns than its header".into());
        }
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        row.resize(headers.len(), String::new());
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    orders_path: &Path,
    receipts_path: &Path,
    receipt_lines_path: &Path,
    selected_receipts_path: &Path,
    company: &str,
    order_number: &str,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    generar_para_modulo(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header_path,
        orders_path,
        receipts_path,
        receipt_lines_path,
        selected_receipts_path,
        company,
        order_number,
        rates_path,
        general_tables_path,
        general_settings_path,
        "ctmovi07",
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn generar_para_modulo(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    orders_path: &Path,
    receipts_path: &Path,
    receipt_lines_path: &Path,
    selected_receipts_path: &Path,
    company: &str,
    order_number: &str,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    module_name: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let company = company.trim();
    let order_number = order_number.trim();
    if company.is_empty() || order_number.is_empty() {
        return Err("order company and number are required".into());
    }

    let header = ctmovi09::read_purchase_header(header_path)?;
    let order = read_order(orders_path, company, order_number)?;
    if order["status"] == "7" {
        return Err("purchase order is cancelled".into());
    }
    let purchase_currency =
        ctmovi09::configured_purchase_currency(purchase_accounts_path, &header["payable_account"])?;
    if order["currency"] != purchase_currency {
        return Err("purchase document currency differs from the order currency".into());
    }
    if order["provider"] != header["provider"] {
        return Err("purchase document provider differs from the order provider".into());
    }

    let selected = read_selection(selected_receipts_path)?;
    let receipts = read_receipts(receipts_path)?;
    validate_selected_receipts(
        &receipts,
        &selected,
        company,
        order_number,
        &order["currency"],
    )?;
    let lines = read_receipt_lines(receipt_lines_path, &selected, &order["currency"])?;
    reject_posted_lines(journal_path, company, order_number, &lines, module_name)?;

    let conversion = comprobantes::conversion::seleccionar(
        &header["conversion_type"],
        &header["rate_date"],
        &header["rate_selection"],
        &header["custom_rate"],
        rates_path,
    )?;
    let conversion_rate = conversion
        .as_ref()
        .map(|kind| comprobantes::conversion::resolved_rate_units(&header["date"], kind))
        .transpose()?;
    let details = lines.iter().map(|line| line.detail.clone()).collect();
    let mut generated = Vec::new();
    ctmovi09::generar_desde_datos(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header.clone(),
        details,
        module_name,
        general_tables_path,
        general_settings_path,
        conversion_rate,
        &mut generated,
    )?;
    let mut referenced = Vec::new();
    add_source_references(&generated, company, order_number, &lines, &mut referenced)?;
    if let Some(conversion) = conversion {
        let converted = comprobantes::conversion::convertir_journal_bytes(&referenced, conversion)?;
        out.write_all(&converted)?;
    } else {
        out.write_all(&referenced)?;
    }
    Ok(())
}

fn read_order(path: &Path, company: &str, number: &str) -> Result<Row, Box<dyn Error>> {
    let rows = read_records(path, &ORDER_HEADERS, "purchase orders")?;
    let mut matches = rows
        .into_iter()
        .filter(|row| row[0] == company && row[1] == number);
    let order = matches
        .next()
        .ok_or_else(|| format!("purchase order {company}/{number} was not found"))?;
    if matches.next().is_some() {
        return Err(format!("purchase order {company}/{number} is duplicated").into());
    }
    if order[0].is_empty()
        || order[1].is_empty()
        || order[2].is_empty()
        || order[3].is_empty()
        || order[4].is_empty()
        || order[5].is_empty()
    {
        return Err(
            "purchase order requires company, number, type, status, currency, and provider".into(),
        );
    }
    Ok(ORDER_HEADERS
        .iter()
        .zip(order)
        .map(|(field, value)| ((*field).to_owned(), value))
        .collect())
}

fn read_selection(path: &Path) -> Result<Vec<ReceiptKey>, Box<dyn Error>> {
    let rows = read_records(path, &SELECTION_HEADERS, "selected warehouse receipts")?;
    if rows.is_empty() {
        return Err("selected warehouse receipts must contain at least one row".into());
    }
    let mut seen = HashSet::new();
    rows.into_iter()
        .map(|row| {
            let key = ReceiptKey {
                warehouse: row[0].clone(),
                receipt_type: row[1].clone(),
                receipt_number: row[2].clone(),
            };
            if key.warehouse.is_empty()
                || key.receipt_type.is_empty()
                || key.receipt_number.is_empty()
                || !seen.insert(key.clone())
            {
                return Err("selected warehouse receipts contain an empty or duplicate key".into());
            }
            Ok(key)
        })
        .collect()
}

fn read_receipts(path: &Path) -> Result<HashMap<ReceiptKey, Vec<String>>, Box<dyn Error>> {
    let rows = read_records(path, &RECEIPT_HEADERS, "warehouse receipts")?;
    let mut receipts = HashMap::new();
    for row in rows {
        let key = ReceiptKey {
            warehouse: row[0].clone(),
            receipt_type: row[1].clone(),
            receipt_number: row[2].clone(),
        };
        if key.warehouse.is_empty() || key.receipt_type.is_empty() || key.receipt_number.is_empty()
        {
            return Err("warehouse receipt requires warehouse, type, and number".into());
        }
        if receipts.insert(key, row).is_some() {
            return Err("warehouse receipts contain a duplicate key".into());
        }
    }
    Ok(receipts)
}

fn validate_selected_receipts(
    receipts: &HashMap<ReceiptKey, Vec<String>>,
    selected: &[ReceiptKey],
    company: &str,
    order_number: &str,
    order_currency: &str,
) -> Result<(), Box<dyn Error>> {
    for key in selected {
        let receipt = receipts.get(key).ok_or_else(|| {
            format!(
                "selected warehouse receipt {} was not found",
                key.receipt_number
            )
        })?;
        if receipt[3] != company || receipt[4] != order_number {
            return Err(format!(
                "selected receipt {} does not belong to purchase order {company}/{order_number}",
                key.receipt_number
            )
            .into());
        }
        if !comprobantes::valid_date(&receipt[5]) {
            return Err(format!(
                "warehouse receipt {} has an invalid receipt_date",
                key.receipt_number
            )
            .into());
        }
        if receipt[6] != order_currency {
            return Err(format!(
                "warehouse receipt {} currency differs from the purchase order",
                key.receipt_number
            )
            .into());
        }
    }
    Ok(())
}

fn read_receipt_lines(
    path: &Path,
    selected: &[ReceiptKey],
    order_currency: &str,
) -> Result<Vec<ReceiptLine>, Box<dyn Error>> {
    let mut legacy_headers = LINE_SOURCE_HEADERS
        .iter()
        .chain(ctmovi09::DETAIL_HEADERS.iter())
        .copied()
        .collect::<Vec<_>>();
    let mut extended_headers = legacy_headers.clone();
    extended_headers.extend(ctmovi09::DETAIL_TAX_FIELDS);
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(legacy_headers.iter().copied());
    let extended = headers.iter().eq(extended_headers.iter().copied());
    if !legacy && !extended {
        return Err(format!(
            "purchase-order receipt lines columns must be {} or {}",
            legacy_headers.join(","),
            extended_headers.join(",")
        )
        .into());
    }
    let detail_fields = if extended {
        legacy_headers.extend(ctmovi09::DETAIL_TAX_FIELDS);
        legacy_headers[LINE_SOURCE_HEADERS.len()..].to_vec()
    } else {
        ctmovi09::DETAIL_HEADERS.to_vec()
    };
    let rows = reader
        .records()
        .enumerate()
        .map(|(index, record)| {
            let record = record?;
            if record.len() != headers.len() {
                return Err(format!(
                    "purchase-order receipt lines row {} has a different number of columns than its header",
                    index + 2
                )
                .into());
            }
            Ok(record.iter().map(clean).collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let selected: HashSet<_> = selected.iter().cloned().collect();
    let mut seen = HashSet::new();
    let mut by_receipt = HashSet::new();
    let mut lines = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let key = ReceiptKey {
            warehouse: row[0].clone(),
            receipt_type: row[1].clone(),
            receipt_number: row[2].clone(),
        };
        let item = row[3].clone();
        if key.warehouse.is_empty()
            || key.receipt_type.is_empty()
            || key.receipt_number.is_empty()
            || item.is_empty()
        {
            return Err(format!(
                "purchase-order receipt lines row {} requires receipt keys and item",
                index + 2
            )
            .into());
        }
        if !seen.insert((key.clone(), item.clone())) {
            return Err(format!(
                "purchase-order receipt lines row {} duplicates a receipt item",
                index + 2
            )
            .into());
        }
        if !selected.contains(&key) {
            continue;
        }
        if row[8] != order_currency {
            return Err(format!(
                "purchase-order receipt line {} currency differs from the order",
                item
            )
            .into());
        }
        let detail = detail_fields
            .iter()
            .zip(row[LINE_SOURCE_HEADERS.len()..].iter())
            .map(|(field, value)| ((*field).to_owned(), value.clone()))
            .collect();
        by_receipt.insert(key.clone());
        lines.push(ReceiptLine {
            key,
            item,
            inventory_code: row[4].clone(),
            description: row[5].clone(),
            quantity: row[6].clone(),
            unit_price: row[7].clone(),
            amount: row[LINE_SOURCE_HEADERS.len() + 2].clone(),
            currency: row[8].clone(),
            detail,
        });
    }
    for key in selected {
        if !by_receipt.contains(&key) {
            return Err(format!(
                "selected warehouse receipt {} has no purchase item lines",
                key.receipt_number
            )
            .into());
        }
    }
    if lines.is_empty() {
        return Err("selected warehouse receipts contain no purchase item lines".into());
    }
    Ok(lines)
}

fn reject_posted_lines(
    path: &Path,
    company: &str,
    order_number: &str,
    lines: &[ReceiptLine],
    module_name: &str,
) -> Result<(), Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let indexes: Vec<_> = SOURCE_FIELDS
        .iter()
        .map(|field| {
            headers
                .iter()
                .position(|header| header == *field)
                .ok_or_else(|| {
                    format!("journal is missing {field}; run {module_name} preparar-journal first")
                })
        })
        .collect::<Result<_, _>>()?;
    let deleted_column = headers.iter().position(|field| field == "_deleted");
    let selected: HashSet<_> = lines
        .iter()
        .map(|line| (line.key.clone(), line.item.clone()))
        .collect();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let stored_company = row.get(indexes[0]).unwrap_or_default();
        let stored_order = row.get(indexes[1]).unwrap_or_default();
        let key = ReceiptKey {
            warehouse: row.get(indexes[2]).unwrap_or_default().to_owned(),
            receipt_type: row.get(indexes[3]).unwrap_or_default().to_owned(),
            receipt_number: row.get(indexes[4]).unwrap_or_default().to_owned(),
        };
        let item = row.get(indexes[5]).unwrap_or_default();
        if stored_company == company
            && stored_order == order_number
            && selected.contains(&(key.clone(), item.to_owned()))
        {
            return Err(format!(
                "purchase-order receipt item {}/{}/{} item {item} is already in the journal",
                key.warehouse, key.receipt_type, key.receipt_number
            )
            .into());
        }
    }
    Ok(())
}

fn add_source_references(
    generated: &[u8],
    company: &str,
    order_number: &str,
    lines: &[ReceiptLine],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = Reader::from_reader(generated);
    let headers = reader.headers()?.clone();
    let indexes: Vec<_> = SOURCE_FIELDS
        .iter()
        .map(|field| {
            headers
                .iter()
                .position(|header| header == *field)
                .ok_or_else(|| format!("generated voucher is missing {field}"))
        })
        .collect::<Result<_, _>>()?;
    let original_len = headers.len();
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    let source_start = records
        .len()
        .checked_sub(lines.len())
        .filter(|start| *start > 0)
        .ok_or("generated purchase voucher has fewer lines than selected receipt data")?;
    let mut writer = Writer::from_writer(out);
    writer.write_record(&headers)?;
    for (index, record) in records.into_iter().enumerate() {
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        if row.len() != original_len {
            return Err(
                "generated voucher row has a different number of columns than its header".into(),
            );
        }
        if let Some(line) = index
            .checked_sub(source_start)
            .and_then(|line_index| lines.get(line_index))
        {
            row[indexes[0]] = company.to_owned();
            row[indexes[1]] = order_number.to_owned();
            row[indexes[2]] = line.key.warehouse.clone();
            row[indexes[3]] = line.key.receipt_type.clone();
            row[indexes[4]] = line.key.receipt_number.clone();
            row[indexes[5]] = line.item.clone();
            row[indexes[6]] = line.inventory_code.clone();
            row[indexes[7]] = line.description.clone();
            row[indexes[8]] = line.quantity.clone();
            row[indexes[9]] = line.unit_price.clone();
            row[indexes[10]] = line.amount.clone();
            row[indexes[11]] = line.currency.clone();
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn read_records(
    path: &Path,
    expected: &[&str],
    label: &str,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected.iter().copied()) {
        return Err(format!("{label} columns must be {}", expected.join(",")).into());
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.len() != expected.len() {
            return Err(
                format!("{label} row has a different number of columns than its header").into(),
            );
        }
        rows.push(record.iter().map(clean).collect());
    }
    Ok(rows)
}

fn clean(value: &str) -> String {
    if value == "-" {
        String::new()
    } else {
        value.to_owned()
    }
}
