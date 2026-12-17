use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctregc22, ctregc23, ctregc27},
};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const SOURCE_COLUMNS_START: usize = 4;
const AMOUNT_COLUMNS: [usize; 8] = [17, 18, 20, 21, 22, 23, 27, 32];
const RECLASS_MN: &str = "mn_import_reclassification_amount";
const RECLASS_US: &str = "us_import_reclassification_amount";
const MAPPING_COLUMNS: [&str; 10] = [
    "month",
    "voucher_date",
    "subjournal",
    "voucher",
    "currency",
    "provider",
    "document_type",
    "document_number",
    RECLASS_MN,
    RECLASS_US,
];
const METADATA_COLUMNS: [&str; 7] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
];

#[derive(Hash, Eq, PartialEq)]
struct PurchaseKey {
    month: String,
    voucher_date: String,
    subjournal: String,
    voucher: String,
    currency: String,
    provider: String,
    document_type: String,
    document_number: String,
}

struct Reclassification {
    mn_amount: String,
    us_amount: String,
}

struct ReportPurchase {
    row: ctregc22::Row,
    reclassification_amount: String,
}

fn purchase_key(month: &str, row: &ctregc22::Row) -> PurchaseKey {
    PurchaseKey {
        month: month.to_owned(),
        voucher_date: row[ctregc22::VOUCHER_DATE].clone(),
        subjournal: row[ctregc22::SUBJOURNAL].clone(),
        voucher: row[ctregc22::VOUCHER].clone(),
        currency: row[ctregc22::CURRENCY].clone(),
        provider: row[ctregc22::PROVIDER].clone(),
        document_type: row[ctregc22::DOCUMENT_TYPE].clone(),
        document_number: row[ctregc22::DOCUMENT_NUMBER].clone(),
    }
}

pub fn preparar(archive_path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    let archive = ctregc22::leer(archive_path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(MAPPING_COLUMNS)?;
    for row in archive
        .rows
        .iter()
        .filter(|row| row[ctregc22::MONTH] == month)
    {
        writer.write_record([
            month,
            row[ctregc22::VOUCHER_DATE].as_str(),
            row[ctregc22::SUBJOURNAL].as_str(),
            row[ctregc22::VOUCHER].as_str(),
            row[ctregc22::CURRENCY].as_str(),
            row[ctregc22::PROVIDER].as_str(),
            row[ctregc22::DOCUMENT_TYPE].as_str(),
            row[ctregc22::DOCUMENT_NUMBER].as_str(),
            "",
            "",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn emitir(
    archive_path: &Path,
    reclassification_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let order = ctregc23::Order::parse(order)?;
    let archive = ctregc22::leer(archive_path)?;
    let reclassifications = leer_reclasificaciones(reclassification_path, month)?;
    let mut purchases = seleccionar_compras(archive, reclassifications, month, currency)?;
    purchases.sort_by(|left, right| order.compare(&left.row, &right.row));
    escribir_reporte(purchases, month, currency, order, out)
}

fn seleccionar_compras(
    archive: ctregc22::Archive,
    mut reclassifications: HashMap<PurchaseKey, Reclassification>,
    month: &str,
    currency: &str,
) -> Result<Vec<ReportPurchase>, Box<dyn Error>> {
    let purchases = archive
        .rows
        .into_iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
        .map(|row| {
            let row_key = purchase_key(month, &row);
            let values = reclassifications.remove(&row_key).ok_or_else(|| {
                format!(
                    "reclassification CSV is missing {}/{}/{} {}/{}",
                    row[ctregc22::VOUCHER_DATE],
                    row[ctregc22::SUBJOURNAL],
                    row[ctregc22::VOUCHER],
                    row[ctregc22::DOCUMENT_TYPE],
                    row[ctregc22::DOCUMENT_NUMBER]
                )
            })?;
            let amount = if currency == "MN" {
                values.mn_amount
            } else {
                values.us_amount
            };
            Ok(ReportPurchase {
                row,
                reclassification_amount: amount,
            })
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;

    let unused_selected_currency = reclassifications
        .keys()
        .filter(|row_key| row_key.currency == currency)
        .count();
    if unused_selected_currency > 0 {
        return Err(format!(
            "reclassification CSV has {unused_selected_currency} row(s) that do not match the purchase archive"
        )
        .into());
    }
    Ok(purchases)
}

fn escribir_reporte(
    purchases: Vec<ReportPurchase>,
    month: &str,
    currency: &str,
    order: ctregc23::Order,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let mut headers = METADATA_COLUMNS.to_vec();
    headers.extend(
        ctregc27::REGISTER_COLUMNS
            .iter()
            .skip(SOURCE_COLUMNS_START)
            .copied(),
    );
    headers.extend(["reclassification_amount", "reclassification_status"]);
    writer.write_record(&headers)?;

    let mut criteria = vec![
        "criteria".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        order.number().to_owned(),
        order.label().to_owned(),
        String::new(),
    ];
    criteria.resize(headers.len(), String::new());
    writer.write_record(criteria)?;

    let mut last_subjournal: Option<String> = None;
    let mut totals = [0_i128; AMOUNT_COLUMNS.len()];
    let mut reclassification_total = 0_i128;
    let mut reclassification_count = 0_usize;
    for report_purchase in purchases {
        let purchase = report_purchase.row;
        ctregc23::validar_compra(&purchase)?;
        for (total, index) in totals.iter_mut().zip(AMOUNT_COLUMNS) {
            if !purchase[index].is_empty() {
                *total = total
                    .checked_add(cents(&purchase[index])?)
                    .ok_or("purchase register total overflow")?;
            }
        }
        let subjournal = purchase[ctregc22::SUBJOURNAL].clone();
        let break_marker = if order.break_by_subjournal()
            && last_subjournal.as_deref() != Some(subjournal.as_str())
        {
            "S"
        } else {
            "N"
        };
        last_subjournal = Some(subjournal);

        let (amount, status) = if report_purchase.reclassification_amount.is_empty() {
            (String::new(), "sin-dato")
        } else {
            let amount = cents(&report_purchase.reclassification_amount)?;
            reclassification_total = reclassification_total
                .checked_add(amount)
                .ok_or("reclassification total overflow")?;
            reclassification_count += 1;
            (money(amount), "ingresado")
        };
        let mut record = vec![
            "purchase".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            order.number().to_owned(),
            order.label().to_owned(),
            break_marker.to_owned(),
        ];
        record.extend(purchase.into_iter().skip(SOURCE_COLUMNS_START));
        record.extend([amount, status.to_owned()]);
        writer.write_record(record)?;
    }

    let mut total = vec![
        "total".to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        order.number().to_owned(),
        order.label().to_owned(),
        String::new(),
    ];
    total.resize(headers.len(), String::new());
    for (amount, index) in totals.into_iter().zip(AMOUNT_COLUMNS) {
        total[7 + index - SOURCE_COLUMNS_START] = money(amount);
    }
    total[headers.len() - 2] = if reclassification_count == 0 {
        String::new()
    } else {
        money(reclassification_total)
    };
    total[headers.len() - 1] = format!("subtotal-registrado-{reclassification_count}");
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

fn leer_reclasificaciones(
    path: &Path,
    month: &str,
) -> Result<HashMap<PurchaseKey, Reclassification>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(MAPPING_COLUMNS) {
        return Err(format!(
            "reclassification CSV columns must be {}",
            MAPPING_COLUMNS.join(",")
        )
        .into());
    }
    let mut values = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != MAPPING_COLUMNS.len() {
            return Err(format!(
                "reclassification row {row_number} has the wrong number of fields"
            )
            .into());
        }
        if record.get(0) != Some(month) {
            return Err(
                format!("reclassification row {row_number} is for a different month").into(),
            );
        }
        if !matches!(record[4].as_ref(), "MN" | "US") {
            return Err(
                format!("reclassification row {row_number} has an invalid currency").into(),
            );
        }
        for field in [8, 9] {
            if !record[field].is_empty() {
                cents(&record[field])
                    .map_err(|error| format!("reclassification row {row_number}: {error}"))?;
            }
        }
        let row_key = PurchaseKey {
            month: record[0].to_owned(),
            voucher_date: record[1].to_owned(),
            subjournal: record[2].to_owned(),
            voucher: record[3].to_owned(),
            currency: record[4].to_owned(),
            provider: record[5].to_owned(),
            document_type: record[6].to_owned(),
            document_number: record[7].to_owned(),
        };
        let values_for_row = Reclassification {
            mn_amount: record[8].to_owned(),
            us_amount: record[9].to_owned(),
        };
        if values.insert(row_key, values_for_row).is_some() {
            return Err(format!(
                "reclassification row {row_number} duplicates a purchase identity"
            )
            .into());
        }
    }
    Ok(values)
}
