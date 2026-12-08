use crate::{
    contabilidad::{comprobantes, ctregc22, ctregc23},
    vouchers::{cents, money},
};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const ANNOTATION_COLUMNS: [&str; 9] = [
    "month",
    "voucher_date",
    "subjournal",
    "voucher",
    "currency",
    "provider",
    "document_type",
    "document_number",
    "manual_reintegro_amount",
];

const OUTPUT_COLUMNS: [&str; 25] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "source",
    "purchase_column",
    "voucher_date",
    "document_date",
    "due_date",
    "document_type",
    "document_number",
    "provider_ruc",
    "provider_name",
    "subjournal",
    "voucher",
    "taxable_base",
    "igv_amount",
    "total_amount",
    "manual_reintegro_amount",
    "reintegro_status",
    "taxable_base_total",
    "igv_total",
    "purchase_total",
    "manual_reintegro_total",
    "notes",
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

struct Purchase {
    row: ctregc22::Row,
    manual_reintegro_amount: Option<i128>,
}

struct Totals {
    taxable_base: i128,
    igv: i128,
    purchase: i128,
    manual_reintegro: i128,
    manual_reintegro_count: usize,
}

impl PurchaseKey {
    fn from_archive(row: &ctregc22::Row) -> Self {
        Self {
            month: row[ctregc22::MONTH].clone(),
            voucher_date: row[ctregc22::VOUCHER_DATE].clone(),
            subjournal: row[ctregc22::SUBJOURNAL].clone(),
            voucher: row[ctregc22::VOUCHER].clone(),
            currency: row[ctregc22::CURRENCY].clone(),
            provider: row[ctregc22::PROVIDER].clone(),
            document_type: row[ctregc22::DOCUMENT_TYPE].clone(),
            document_number: row[ctregc22::DOCUMENT_NUMBER].clone(),
        }
    }
}

pub fn preparar(archive_path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    let archive = ctregc22::leer(archive_path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ANNOTATION_COLUMNS)?;
    for row in archive
        .rows
        .iter()
        .filter(|row| row[ctregc22::MONTH] == month)
    {
        ctregc23::validar_compra(row)?;
        writer.write_record([
            row[ctregc22::MONTH].as_str(),
            row[ctregc22::VOUCHER_DATE].as_str(),
            row[ctregc22::SUBJOURNAL].as_str(),
            row[ctregc22::VOUCHER].as_str(),
            row[ctregc22::CURRENCY].as_str(),
            row[ctregc22::PROVIDER].as_str(),
            row[ctregc22::DOCUMENT_TYPE].as_str(),
            row[ctregc22::DOCUMENT_NUMBER].as_str(),
            "",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn emitir(
    archive_path: &Path,
    annotations_path: &Path,
    month: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let archive = ctregc22::leer(archive_path)?;
    let mut annotations = read_annotations(annotations_path, month)?;
    let mut purchases = Vec::new();
    for row in archive
        .rows
        .into_iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
    {
        ctregc23::validar_compra(&row)?;
        let key = PurchaseKey::from_archive(&row);
        let manual_reintegro_amount = annotations.remove(&key).ok_or_else(|| {
            format!(
                "reintegro CSV is missing {}/{}/{} {}/{}",
                row[ctregc22::VOUCHER_DATE],
                row[ctregc22::SUBJOURNAL],
                row[ctregc22::VOUCHER],
                row[ctregc22::DOCUMENT_TYPE],
                row[ctregc22::DOCUMENT_NUMBER]
            )
        })?;
        purchases.push(Purchase {
            row,
            manual_reintegro_amount,
        });
    }

    let unused_selected_currency = annotations
        .keys()
        .filter(|key| key.currency == currency)
        .count();
    if unused_selected_currency > 0 {
        return Err(format!(
            "reintegro CSV has {unused_selected_currency} row(s) that do not match the purchase archive"
        )
        .into());
    }

    let totals = totalizar(&purchases)?;
    escribir_reporte(&purchases, &totals, month, currency, out)
}

fn read_annotations(
    path: &Path,
    month: &str,
) -> Result<HashMap<PurchaseKey, Option<i128>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if !headers.iter().eq(ANNOTATION_COLUMNS) {
        return Err(format!(
            "reintegro CSV columns must be {}",
            ANNOTATION_COLUMNS.join(",")
        )
        .into());
    }

    let mut annotations = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != ANNOTATION_COLUMNS.len() {
            return Err(
                format!("reintegro row {row_number} has the wrong number of fields").into(),
            );
        }
        if row.get(0) != Some(month) {
            return Err(format!("reintegro row {row_number} is for a different month").into());
        }
        if !comprobantes::valid_date(&row[1]) || row[1].get(..7) != Some(month) {
            return Err(format!("reintegro row {row_number} has an invalid voucher date").into());
        }
        if !matches!(&row[4], "MN" | "US") {
            return Err(format!("reintegro row {row_number} has an invalid currency").into());
        }
        if row[2].is_empty() || row[3].is_empty() || row[6].is_empty() || row[7].is_empty() {
            return Err(
                format!("reintegro row {row_number} has an incomplete purchase key").into(),
            );
        }

        let amount = if row[8].is_empty() {
            None
        } else {
            Some(cents(&row[8]).map_err(|error| format!("reintegro row {row_number}: {error}"))?)
        };
        let key = PurchaseKey {
            month: row[0].to_owned(),
            voucher_date: row[1].to_owned(),
            subjournal: row[2].to_owned(),
            voucher: row[3].to_owned(),
            currency: row[4].to_owned(),
            provider: row[5].to_owned(),
            document_type: row[6].to_owned(),
            document_number: row[7].to_owned(),
        };
        if annotations.insert(key, amount).is_some() {
            return Err(format!("reintegro row {row_number} duplicates a purchase key").into());
        }
    }
    Ok(annotations)
}

fn totalizar(purchases: &[Purchase]) -> Result<Totals, Box<dyn Error>> {
    let mut totals = Totals {
        taxable_base: 0,
        igv: 0,
        purchase: 0,
        manual_reintegro: 0,
        manual_reintegro_count: 0,
    };
    for purchase in purchases {
        totals.taxable_base = sum_field(
            totals.taxable_base,
            &purchase.row[ctregc22::TAXABLE_BASE],
            "taxable base",
        )?;
        totals.igv = sum_field(totals.igv, &purchase.row[ctregc22::IGV_AMOUNT], "IGV")?;
        totals.purchase = sum_field(
            totals.purchase,
            &purchase.row[ctregc22::TOTAL_AMOUNT],
            "purchase total",
        )?;
        if let Some(amount) = purchase.manual_reintegro_amount {
            totals.manual_reintegro = totals
                .manual_reintegro
                .checked_add(amount)
                .ok_or("manual reintegro subtotal overflow")?;
            totals.manual_reintegro_count += 1;
        }
    }
    Ok(totals)
}

fn sum_field(current: i128, value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(current);
    }
    current
        .checked_add(cents(value).map_err(|error| format!("{label}: {error}"))?)
        .ok_or_else(|| format!("{label} subtotal overflow").into())
}

fn escribir_reporte(
    purchases: &[Purchase],
    totals: &Totals,
    month: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_COLUMNS)?;
    let mut criteria = vec![String::new(); OUTPUT_COLUMNS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = currency.to_owned();
    criteria[24] = "Reintegro amounts are manual annotations; no formula is applied.".to_owned();
    writer.write_record(criteria)?;

    for purchase in purchases {
        let row = &purchase.row;
        let mut record = vec![String::new(); OUTPUT_COLUMNS.len()];
        record[0] = "purchase".to_owned();
        record[1] = "partial".to_owned();
        record[2] = month.to_owned();
        record[3] = currency.to_owned();
        record[4] = row[ctregc22::SOURCE].clone();
        record[5] = row[ctregc22::PURCHASE_COLUMN].clone();
        record[6] = row[ctregc22::VOUCHER_DATE].clone();
        record[7] = row[ctregc22::DOCUMENT_DATE].clone();
        record[8] = row[ctregc22::DUE_DATE].clone();
        record[9] = row[ctregc22::DOCUMENT_TYPE].clone();
        record[10] = row[ctregc22::DOCUMENT_NUMBER].clone();
        record[11] = row[ctregc22::RUC].clone();
        record[12] = row[ctregc22::PROVIDER_NAME].clone();
        record[13] = row[ctregc22::SUBJOURNAL].clone();
        record[14] = row[ctregc22::VOUCHER].clone();
        record[15] = row[ctregc22::TAXABLE_BASE].clone();
        record[16] = row[ctregc22::IGV_AMOUNT].clone();
        record[17] = row[ctregc22::TOTAL_AMOUNT].clone();
        record[18] = purchase
            .manual_reintegro_amount
            .map(money)
            .unwrap_or_default();
        record[19] = if purchase.manual_reintegro_amount.is_some() {
            "ingresado".to_owned()
        } else {
            "sin-dato".to_owned()
        };
        writer.write_record(record)?;
    }

    let mut total = vec![String::new(); OUTPUT_COLUMNS.len()];
    total[0] = "total".to_owned();
    total[1] = "partial".to_owned();
    total[2] = month.to_owned();
    total[3] = currency.to_owned();
    total[19] = format!("subtotal-ingresado-{}", totals.manual_reintegro_count);
    total[20] = money(totals.taxable_base);
    total[21] = money(totals.igv);
    total[22] = money(totals.purchase);
    total[23] = if totals.manual_reintegro_count == 0 {
        String::new()
    } else {
        money(totals.manual_reintegro)
    };
    total[24] =
        "Purchase totals come from the archive; reintegro is a subtotal of entered values only."
            .to_owned();
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}
