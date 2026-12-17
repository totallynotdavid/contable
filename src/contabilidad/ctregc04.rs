use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctregc22, ctregc23, ctregc27, tipo_cambio},
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap},
    error::Error,
    io::Write,
    path::Path,
};

const ANNOTATION_COLUMNS: [&str; 12] = [
    "archive_record",
    "month",
    "selected_currency",
    "source_currency",
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "usd_total",
    "exchange_rate",
];

const OUTPUT_PREFIX: [&str; 8] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
    "boleta_subtotals",
];

const OUTPUT_SUFFIX: [&str; 4] = ["usd_total", "exchange_rate", "usd_status", "notes"];

const SOURCE: usize = 4;
const VOUCHER_DATE: usize = 5;
const SUBJOURNAL: usize = 6;
const VOUCHER: usize = 7;
const CURRENCY: usize = 9;
const PROVIDER: usize = 10;
const DOCUMENT_TYPE: usize = 13;
const DOCUMENT_NUMBER: usize = 14;
const DOCUMENT_DATE: usize = 15;
const DUE_DATE: usize = 16;
const TAXABLE_BASE: usize = 17;
const IGV_AMOUNT: usize = 20;
const TOTAL_AMOUNT: usize = 23;

#[derive(Hash, Eq, PartialEq)]
struct PurchaseKey {
    archive_record: usize,
    month: String,
    selected_currency: String,
    source_currency: String,
    voucher_date: String,
    subjournal: String,
    voucher: String,
    provider: String,
    document_type: String,
    document_number: String,
}

struct Conversion {
    usd_total: Option<i128>,
    exchange_rate: Option<String>,
}

struct Purchase {
    archive_record: usize,
    row: ctregc22::Row,
    conversion: Option<Conversion>,
}

struct StoredTotal {
    amount: i128,
    complete: bool,
}

impl StoredTotal {
    fn new() -> Self {
        Self {
            amount: 0,
            complete: true,
        }
    }

    fn add(&mut self, value: &str, label: &str) -> Result<(), Box<dyn Error>> {
        if value.is_empty() {
            self.complete = false;
            return Ok(());
        }
        self.amount = self
            .amount
            .checked_add(cents(value).map_err(|error| format!("{label}: {error}"))?)
            .ok_or_else(|| format!("{label} subtotal overflow"))?;
        Ok(())
    }

    fn format(&self, count: usize) -> String {
        if count > 0 && self.complete {
            money(self.amount)
        } else {
            String::new()
        }
    }
}

#[derive(Default)]
struct CurrencyTotals {
    count: usize,
    taxable_base: Option<StoredTotal>,
    igv: Option<StoredTotal>,
    total: Option<StoredTotal>,
}

impl CurrencyTotals {
    fn add(&mut self, row: &ctregc22::Row) -> Result<(), Box<dyn Error>> {
        let base = self.taxable_base.get_or_insert_with(StoredTotal::new);
        base.add(&row[TAXABLE_BASE], "taxable base")?;
        let igv = self.igv.get_or_insert_with(StoredTotal::new);
        igv.add(&row[IGV_AMOUNT], "IGV")?;
        let total = self.total.get_or_insert_with(StoredTotal::new);
        total.add(&row[TOTAL_AMOUNT], "purchase total")?;
        self.count += 1;
        Ok(())
    }
}

impl PurchaseKey {
    fn from_archive(row: &ctregc22::Row, archive_record: usize, selected_currency: &str) -> Self {
        Self {
            archive_record,
            month: row[ctregc22::MONTH].clone(),
            selected_currency: selected_currency.to_owned(),
            source_currency: row[CURRENCY].clone(),
            voucher_date: row[VOUCHER_DATE].clone(),
            subjournal: row[SUBJOURNAL].clone(),
            voucher: row[VOUCHER].clone(),
            provider: row[PROVIDER].clone(),
            document_type: row[DOCUMENT_TYPE].clone(),
            document_number: row[DOCUMENT_NUMBER].clone(),
        }
    }

    fn from_annotation(row: &csv::StringRecord, archive_record: usize) -> Self {
        Self {
            archive_record,
            month: row[1].to_owned(),
            selected_currency: row[2].to_owned(),
            source_currency: row[3].to_owned(),
            voucher_date: row[4].to_owned(),
            subjournal: row[5].to_owned(),
            voucher: row[6].to_owned(),
            provider: row[7].to_owned(),
            document_type: row[8].to_owned(),
            document_number: row[9].to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
enum Order {
    SubjournalVoucherBreak,
    DocumentDate,
    VoucherDate,
    ProviderDocument,
    SubjournalVoucher,
    SubjournalDocumentDateBreak,
}

impl Order {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "1" => Ok(Self::SubjournalVoucherBreak),
            "2" => Ok(Self::DocumentDate),
            "3" => Ok(Self::VoucherDate),
            "4" => Ok(Self::ProviderDocument),
            "5" => Ok(Self::SubjournalVoucher),
            "6" => Ok(Self::SubjournalDocumentDateBreak),
            _ => Err("order must be 1 through 6".into()),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "subdiario-comprobante-con-quiebre",
            Self::DocumentDate => "fecha-documento",
            Self::VoucherDate => "fecha-comprobante",
            Self::ProviderDocument => "anexo-proveedor-documento",
            Self::SubjournalVoucher => "subdiario-comprobante-sin-quiebre",
            Self::SubjournalDocumentDateBreak => "subdiario-fecha-documento-con-quiebre",
        }
    }

    fn number(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "1",
            Self::DocumentDate => "2",
            Self::VoucherDate => "3",
            Self::ProviderDocument => "4",
            Self::SubjournalVoucher => "5",
            Self::SubjournalDocumentDateBreak => "6",
        }
    }

    fn breaks_by_subjournal(self) -> bool {
        matches!(
            self,
            Self::SubjournalVoucherBreak | Self::SubjournalDocumentDateBreak
        )
    }

    fn compare(self, left: &ctregc22::Row, right: &ctregc22::Row) -> Ordering {
        match self {
            Self::SubjournalVoucherBreak | Self::SubjournalVoucher => {
                (&left[SUBJOURNAL], &left[VOUCHER]).cmp(&(&right[SUBJOURNAL], &right[VOUCHER]))
            }
            Self::DocumentDate => (
                &left[DOCUMENT_DATE],
                &left[DOCUMENT_TYPE],
                &left[DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[DOCUMENT_DATE],
                    &right[DOCUMENT_TYPE],
                    &right[DOCUMENT_NUMBER],
                )),
            Self::VoucherDate => (
                &left[VOUCHER_DATE],
                &left[DOCUMENT_TYPE],
                &left[DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[VOUCHER_DATE],
                    &right[DOCUMENT_TYPE],
                    &right[DOCUMENT_NUMBER],
                )),
            Self::ProviderDocument => (
                &left[PROVIDER],
                &left[DOCUMENT_TYPE],
                &left[DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[PROVIDER],
                    &right[DOCUMENT_TYPE],
                    &right[DOCUMENT_NUMBER],
                )),
            Self::SubjournalDocumentDateBreak => (
                &left[SUBJOURNAL],
                &left[DOCUMENT_DATE],
                &left[DOCUMENT_TYPE],
                &left[DOCUMENT_NUMBER],
            )
                .cmp(&(
                    &right[SUBJOURNAL],
                    &right[DOCUMENT_DATE],
                    &right[DOCUMENT_TYPE],
                    &right[DOCUMENT_NUMBER],
                )),
        }
    }
}

pub fn preparar(
    archive_path: &Path,
    month: &str,
    selected_currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, selected_currency)?;
    let archive = ctregc22::leer(archive_path)?;
    let selected = archive
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row[ctregc22::MONTH] == month && row[CURRENCY] != selected_currency)
        .collect::<Vec<_>>();
    for (_, row) in &selected {
        validar_compra(row)?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ANNOTATION_COLUMNS)?;
    for (index, row) in selected {
        let usd_total = if row[CURRENCY] == "US" {
            row[TOTAL_AMOUNT].as_str()
        } else {
            ""
        };
        writer.write_record([
            (index + 1).to_string().as_str(),
            row[ctregc22::MONTH].as_str(),
            selected_currency,
            row[CURRENCY].as_str(),
            row[VOUCHER_DATE].as_str(),
            row[SUBJOURNAL].as_str(),
            row[VOUCHER].as_str(),
            row[PROVIDER].as_str(),
            row[DOCUMENT_TYPE].as_str(),
            row[DOCUMENT_NUMBER].as_str(),
            usd_total,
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
    selected_currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(month, selected_currency)?;
    let order = Order::parse(order)?;
    let archive = ctregc22::leer(archive_path)?;
    let mut annotations = read_annotations(annotations_path, month, selected_currency)?;
    let mut purchases = Vec::new();
    for (index, row) in archive
        .rows
        .into_iter()
        .enumerate()
        .filter(|(_, row)| row[ctregc22::MONTH] == month)
    {
        validar_compra(&row)?;
        let conversion = if row[CURRENCY] == selected_currency {
            None
        } else {
            let key = PurchaseKey::from_archive(&row, index + 1, selected_currency);
            let conversion = annotations.remove(&key).ok_or_else(|| {
                format!(
                    "CTREGC04 CSV is missing {}/{}/{} {}/{}",
                    row[VOUCHER_DATE],
                    row[SUBJOURNAL],
                    row[VOUCHER],
                    row[DOCUMENT_TYPE],
                    row[DOCUMENT_NUMBER]
                )
            })?;
            if row[CURRENCY] == "US"
                && !row[TOTAL_AMOUNT].is_empty()
                && conversion.usd_total != Some(cents(&row[TOTAL_AMOUNT])?)
            {
                return Err(format!(
                    "CTREGC04 CSV USD total for archive row {} must match its stored US purchase total",
                    index + 1
                )
                .into());
            }
            Some(conversion)
        };
        purchases.push(Purchase {
            archive_record: index + 1,
            row,
            conversion,
        });
    }

    if !annotations.is_empty() {
        return Err(format!(
            "CTREGC04 CSV has {} row(s) that do not match the purchase archive",
            annotations.len()
        )
        .into());
    }

    purchases.sort_by(|left, right| {
        order
            .compare(&left.row, &right.row)
            .then_with(|| left.archive_record.cmp(&right.archive_record))
    });
    escribir_reporte(&purchases, month, selected_currency, order, out)
}

fn read_annotations(
    path: &Path,
    month: &str,
    selected_currency: &str,
) -> Result<HashMap<PurchaseKey, Conversion>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if !reader.headers()?.iter().eq(ANNOTATION_COLUMNS) {
        return Err(format!(
            "CTREGC04 CSV columns must be {}",
            ANNOTATION_COLUMNS.join(",")
        )
        .into());
    }

    let mut annotations = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != ANNOTATION_COLUMNS.len() {
            return Err(format!("CTREGC04 row {row_number} has the wrong number of fields").into());
        }
        let archive_record = row[0]
            .parse::<usize>()
            .map_err(|_| format!("CTREGC04 row {row_number} has an invalid archive record"))?;
        if archive_record == 0
            || row.get(1) != Some(month)
            || row.get(2) != Some(selected_currency)
            || !matches!(&row[3], "MN" | "US")
            || row.get(3) == Some(selected_currency)
        {
            return Err(
                format!("CTREGC04 row {row_number} has invalid currency or period keys").into(),
            );
        }
        if !comprobantes::valid_date(&row[4])
            || row[5].is_empty()
            || row[6].is_empty()
            || row[7].is_empty()
            || row[8].is_empty()
            || row[9].is_empty()
        {
            return Err(format!("CTREGC04 row {row_number} has an incomplete purchase key").into());
        }
        let usd_total = if row[10].is_empty() {
            None
        } else {
            Some(cents(&row[10]).map_err(|error| format!("CTREGC04 row {row_number}: {error}"))?)
        };
        let exchange_rate = if row[11].is_empty() {
            None
        } else {
            tipo_cambio::rate_units(&row[11])
                .map_err(|error| format!("CTREGC04 row {row_number}: {error}"))?;
            Some(row[11].to_owned())
        };
        let key = PurchaseKey::from_annotation(&row, archive_record);
        if annotations
            .insert(
                key,
                Conversion {
                    usd_total,
                    exchange_rate,
                },
            )
            .is_some()
        {
            return Err(format!("CTREGC04 row {row_number} duplicates a purchase key").into());
        }
    }
    Ok(annotations)
}

fn validar_seleccion(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn validar_compra(row: &[String]) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_compra(row)?;
    if !comprobantes::valid_date(&row[VOUCHER_DATE]) {
        return Err("purchase voucher date is invalid".into());
    }
    for (index, label) in [(DOCUMENT_DATE, "document date"), (DUE_DATE, "due date")] {
        if !row[index].is_empty() && !comprobantes::valid_date(&row[index]) {
            return Err(format!("purchase {label} is invalid").into());
        }
    }
    if !matches!(row[CURRENCY].as_str(), "MN" | "US") {
        return Err("purchase currency must be MN or US".into());
    }
    Ok(())
}

fn escribir_reporte(
    purchases: &[Purchase],
    month: &str,
    selected_currency: &str,
    order: Order,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut headers = OUTPUT_PREFIX.to_vec();
    headers.extend(ctregc27::REGISTER_COLUMNS.iter().skip(SOURCE).copied());
    headers.extend(OUTPUT_SUFFIX);
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;

    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = selected_currency.to_owned();
    criteria[4] = order.number().to_owned();
    criteria[5] = order.label().to_owned();
    criteria[7] = "not-reproduced".to_owned();
    criteria[headers.len() - 1] = "USD values and exchange rates for MN purchases are manual inputs; no conversion is calculated. Boleta subtotals are not reproduced.".to_owned();
    writer.write_record(criteria)?;

    let mut native_totals: BTreeMap<String, CurrencyTotals> = BTreeMap::new();
    let mut cross_usd_total = StoredTotal::new();
    let mut cross_count = 0;
    for (position, purchase) in purchases.iter().enumerate() {
        let row = &purchase.row;
        native_totals
            .entry(row[CURRENCY].clone())
            .or_default()
            .add(row)?;
        let conversion = purchase.conversion.as_ref();
        if conversion.is_some() {
            cross_count += 1;
            if let Some(amount) = conversion.and_then(|value| value.usd_total) {
                cross_usd_total.amount = cross_usd_total
                    .amount
                    .checked_add(amount)
                    .ok_or("cross-currency USD subtotal overflow")?;
            } else {
                cross_usd_total.complete = false;
            }
        }

        let previous_subjournal = position
            .checked_sub(1)
            .map(|index| purchases[index].row[SUBJOURNAL].as_str());
        let mut record = vec![String::new(); headers.len()];
        record[0] = "purchase".to_owned();
        record[1] = "partial".to_owned();
        record[2] = month.to_owned();
        record[3] = selected_currency.to_owned();
        record[4] = order.number().to_owned();
        record[5] = order.label().to_owned();
        record[6] = if order.breaks_by_subjournal()
            && previous_subjournal != Some(row[SUBJOURNAL].as_str())
        {
            "S"
        } else {
            "N"
        }
        .to_owned();
        record[7] = "not-reproduced".to_owned();
        for (target, value) in record[OUTPUT_PREFIX.len()..OUTPUT_PREFIX.len() + row.len() - SOURCE]
            .iter_mut()
            .zip(row.iter().skip(SOURCE))
        {
            *target = value.clone();
        }
        let suffix = OUTPUT_PREFIX.len() + row.len() - SOURCE;
        record[suffix] = conversion
            .and_then(|value| value.usd_total)
            .map(money)
            .unwrap_or_default();
        record[suffix + 1] = conversion
            .and_then(|value| value.exchange_rate.clone())
            .unwrap_or_default();
        record[suffix + 2] = conversion_status(conversion);
        record[suffix + 3] = if conversion.is_some() {
            "USD amount and rate are manually entered or taken from the stored US total; conversion logic remains unverified.".to_owned()
        } else {
            String::new()
        };
        writer.write_record(record)?;
    }

    for (currency, totals) in native_totals {
        let mut total = vec![String::new(); headers.len()];
        total[0] = "total".to_owned();
        total[1] = "partial".to_owned();
        total[2] = month.to_owned();
        total[3] = selected_currency.to_owned();
        total[4] = order.number().to_owned();
        total[5] = order.label().to_owned();
        total[7] = "not-reproduced".to_owned();
        let register = OUTPUT_PREFIX.len();
        total[register + CURRENCY - SOURCE] = currency;
        total[register + TAXABLE_BASE - SOURCE] = totals
            .taxable_base
            .as_ref()
            .map(|value| value.format(totals.count))
            .unwrap_or_default();
        total[register + IGV_AMOUNT - SOURCE] = totals
            .igv
            .as_ref()
            .map(|value| value.format(totals.count))
            .unwrap_or_default();
        total[register + TOTAL_AMOUNT - SOURCE] = totals
            .total
            .as_ref()
            .map(|value| value.format(totals.count))
            .unwrap_or_default();
        writer.write_record(total)?;
    }

    let mut total = vec![String::new(); headers.len()];
    total[0] = "cross_currency_total".to_owned();
    total[1] = "partial".to_owned();
    total[2] = month.to_owned();
    total[3] = selected_currency.to_owned();
    total[4] = order.number().to_owned();
    total[5] = order.label().to_owned();
    total[7] = "not-reproduced".to_owned();
    let suffix = OUTPUT_PREFIX.len() + ctregc27::REGISTER_COLUMNS.len() - SOURCE;
    total[suffix] = cross_usd_total.format(cross_count);
    total[suffix + 3] =
        "Subtotal de valores USD para compras en otra moneda; queda vacío si falta un valor."
            .to_owned();
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

fn conversion_status(conversion: Option<&Conversion>) -> String {
    match conversion {
        None => String::new(),
        Some(Conversion {
            usd_total: Some(_),
            exchange_rate: Some(_),
        }) => "completo".to_owned(),
        Some(Conversion {
            usd_total: None,
            exchange_rate: Some(_),
        }) => "sin-total-usd".to_owned(),
        Some(Conversion {
            usd_total: Some(_),
            exchange_rate: None,
        }) => "sin-tipo-cambio".to_owned(),
        Some(Conversion {
            usd_total: None,
            exchange_rate: None,
        }) => "sin-datos".to_owned(),
    }
}
