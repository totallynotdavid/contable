use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctcpl530, ctregc22, ctregc23},
};
use csv::StringRecord;
use std::{cmp::Ordering, collections::HashMap, error::Error, io::Write, path::Path};

const COLUMNS: [&str; 62] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
    "archive_count",
    "additional_count",
    "archive_total",
    "additional_total",
    "combined_total",
    "source",
    "recalculation",
    "rectified_period",
    "dua_year",
    "voucher_date",
    "voucher_date_basis",
    "sort_date",
    "sort_supplier",
    "subjournal",
    "voucher",
    "provider",
    "identity_type",
    "identity_number",
    "provider_name",
    "document_type",
    "series",
    "document_number",
    "document_date",
    "due_date",
    "purchase_column",
    "taxable_base_1",
    "igv_1",
    "taxable_base_2",
    "igv_2",
    "taxable_base_3",
    "igv_3",
    "igv_rate",
    "unaffected_amount",
    "isc_amount",
    "perception_amount",
    "other_taxes",
    "icbper",
    "total_amount",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
    "reference_annex",
    "non_domiciled_payment_document",
    "external_service_document_number",
    "detraction_date",
    "detraction_certificate_number",
    "detraction_amount",
    "retention",
    "payment_method",
    "external_purchase",
    "state",
    "source_sequence_type",
    "source_sequence",
];

#[derive(Clone, Copy)]
enum Order {
    SubjournalVoucherBreak,
    DocumentDate,
    VoucherDate,
    SupplierIdentity,
    SubjournalVoucher,
    SubjournalDocumentDateBreak,
}

impl Order {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "1" => Ok(Self::SubjournalVoucherBreak),
            "2" => Ok(Self::DocumentDate),
            "3" => Ok(Self::VoucherDate),
            "4" => Ok(Self::SupplierIdentity),
            "5" => Ok(Self::SubjournalVoucher),
            "6" => Ok(Self::SubjournalDocumentDateBreak),
            _ => Err("order must be 1 through 6".into()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "subjournal-voucher-with-break",
            Self::DocumentDate => "document-date",
            Self::VoucherDate => "voucher-date",
            Self::SupplierIdentity => "supplier-identity-partial",
            Self::SubjournalVoucher => "subjournal-voucher",
            Self::SubjournalDocumentDateBreak => "subjournal-document-date-with-break",
        }
    }

    fn number(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "1",
            Self::DocumentDate => "2",
            Self::VoucherDate => "3",
            Self::SupplierIdentity => "4",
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

    fn compare(self, left: &Entry, right: &Entry) -> Ordering {
        let left_row = &left.fields;
        let right_row = &right.fields;
        let compare_identity = || {
            (
                value(left_row, "document_type"),
                value(left_row, "series"),
                value(left_row, "document_number"),
            )
                .cmp(&(
                    value(right_row, "document_type"),
                    value(right_row, "series"),
                    value(right_row, "document_number"),
                ))
        };
        match self {
            Self::SubjournalVoucherBreak | Self::SubjournalVoucher => {
                (value(left_row, "subjournal"), value(left_row, "voucher"))
                    .cmp(&(value(right_row, "subjournal"), value(right_row, "voucher")))
                    .then_with(compare_identity)
            }
            Self::DocumentDate => value(left_row, "document_date")
                .cmp(value(right_row, "document_date"))
                .then_with(compare_identity),
            Self::VoucherDate => left
                .sort_date
                .cmp(&right.sort_date)
                .then_with(compare_identity),
            Self::SupplierIdentity => left
                .sort_supplier
                .cmp(&right.sort_supplier)
                .then_with(compare_identity),
            Self::SubjournalDocumentDateBreak => (
                value(left_row, "subjournal"),
                value(left_row, "document_date"),
            )
                .cmp(&(
                    value(right_row, "subjournal"),
                    value(right_row, "document_date"),
                ))
                .then_with(compare_identity),
        }
    }
}

struct Entry {
    fields: Vec<String>,
    amount: i128,
    sort_date: String,
    sort_supplier: String,
}

pub fn emitir(
    archive_path: &Path,
    additions_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let order = Order::parse(order)?;
    let archive = ctregc22::leer(archive_path)?;
    let selected = archive
        .rows
        .iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
        .collect::<Vec<_>>();
    let voucher_dates = voucher_dates(&selected);
    let mut entries = selected
        .iter()
        .map(|row| archive_entry(row, month, currency))
        .collect::<Result<Vec<_>, _>>()?;
    entries.extend(addition_entries(
        additions_path,
        month,
        currency,
        &voucher_dates,
    )?);
    entries.sort_by(|left, right| order.compare(left, right));

    let mut last_subjournal: Option<String> = None;
    for entry in &mut entries {
        set(&mut entry.fields, "sort_order", order.number());
        set(&mut entry.fields, "sort_name", order.name());
        let subjournal = value(&entry.fields, "subjournal").to_owned();
        let marker = if order.breaks_by_subjournal()
            && last_subjournal.as_deref() != Some(subjournal.as_str())
        {
            "S"
        } else {
            "N"
        };
        set(&mut entry.fields, "subjournal_break", marker);
        last_subjournal = Some(subjournal);
    }

    let archive_count = entries
        .iter()
        .filter(|entry| value(&entry.fields, "record_type") == "purchase")
        .count();
    let additional_count = entries.len() - archive_count;
    let archive_total = sum_type(&entries, "purchase")?;
    let additional_total = sum_type(&entries, "additional")?;
    let combined_total = archive_total
        .checked_add(additional_total)
        .ok_or("combined purchase total overflow")?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(COLUMNS)?;
    for entry in entries {
        writer.write_record(entry.fields)?;
    }
    let mut summary = blank_record();
    set(&mut summary, "record_type", "summary");
    set(&mut summary, "parity", "partial");
    set(&mut summary, "month", month);
    set(&mut summary, "selected_currency", currency);
    set(&mut summary, "sort_order", order.number());
    set(&mut summary, "sort_name", order.name());
    set(&mut summary, "archive_count", archive_count.to_string());
    set(
        &mut summary,
        "additional_count",
        additional_count.to_string(),
    );
    set(&mut summary, "archive_total", money(archive_total));
    set(&mut summary, "additional_total", money(additional_total));
    set(&mut summary, "combined_total", money(combined_total));
    writer.write_record(summary)?;
    writer.flush()?;
    Ok(())
}

fn archive_entry(
    row: &ctregc22::Row,
    month: &str,
    currency: &str,
) -> Result<Entry, Box<dyn Error>> {
    ctregc23::validar_compra(row)?;
    let mut fields = blank_record();
    set_common(&mut fields, "purchase", month, currency);
    set(&mut fields, "source", &row[ctregc22::SOURCE]);
    set(&mut fields, "recalculation", &row[ctregc22::RECALCULATION]);
    set(&mut fields, "voucher_date", &row[ctregc22::VOUCHER_DATE]);
    set(&mut fields, "voucher_date_basis", "purchase-archive");
    set(&mut fields, "subjournal", &row[ctregc22::SUBJOURNAL]);
    set(&mut fields, "voucher", &row[ctregc22::VOUCHER]);
    set(&mut fields, "provider", &row[ctregc22::PROVIDER]);
    set(&mut fields, "identity_number", &row[ctregc22::RUC]);
    set(&mut fields, "provider_name", &row[ctregc22::PROVIDER_NAME]);
    set(&mut fields, "document_type", &row[ctregc22::DOCUMENT_TYPE]);
    let document_number = &row[ctregc22::DOCUMENT_NUMBER];
    if let Some((series, number)) = document_number.split_once('-') {
        set(&mut fields, "series", series);
        set(&mut fields, "document_number", number);
    } else {
        set(&mut fields, "document_number", document_number);
    }
    set(&mut fields, "document_date", &row[ctregc22::DOCUMENT_DATE]);
    set(&mut fields, "due_date", &row[ctregc22::DUE_DATE]);
    set(
        &mut fields,
        "purchase_column",
        &row[ctregc22::PURCHASE_COLUMN],
    );
    set(&mut fields, "taxable_base_1", &row[ctregc22::TAXABLE_BASE]);
    set(&mut fields, "igv_1", &row[ctregc22::IGV_AMOUNT]);
    set(&mut fields, "igv_rate", &row[ctregc22::IGV_RATE]);
    set(
        &mut fields,
        "unaffected_amount",
        &row[ctregc22::UNAFFECTED_BASE],
    );
    set(&mut fields, "isc_amount", &row[ctregc22::ISC_AMOUNT]);
    set(
        &mut fields,
        "perception_amount",
        &row[ctregc22::PERCEPTION_AMOUNT],
    );
    set(&mut fields, "total_amount", &row[ctregc22::TOTAL_AMOUNT]);
    set(
        &mut fields,
        "reference_annex",
        &row[ctregc22::REFERENCE_ANNEX],
    );
    set(
        &mut fields,
        "external_service_document_number",
        &row[ctregc22::EXTERNAL_SERVICE_DOCUMENT_NUMBER],
    );
    set(
        &mut fields,
        "detraction_date",
        &row[ctregc22::DEDUCTION_DATE],
    );
    set(
        &mut fields,
        "detraction_certificate_number",
        &row[ctregc22::DEDUCTION_NUMBER],
    );
    set(
        &mut fields,
        "detraction_amount",
        &row[ctregc22::DEDUCTION_AMOUNT],
    );
    set(
        &mut fields,
        "payment_method",
        &row[ctregc22::PAYMENT_METHOD],
    );
    set(
        &mut fields,
        "external_purchase",
        &row[ctregc22::EXTERNAL_PURCHASE],
    );
    let amount = parse_amount(&row[ctregc22::TOTAL_AMOUNT], "purchase total")?;
    set(&mut fields, "sort_date", &row[ctregc22::VOUCHER_DATE]);
    set(&mut fields, "sort_supplier", &row[ctregc22::PROVIDER]);
    Ok(Entry {
        fields,
        amount,
        sort_date: row[ctregc22::VOUCHER_DATE].clone(),
        sort_supplier: row[ctregc22::PROVIDER].clone(),
    })
}

fn addition_entries(
    path: &Path,
    month: &str,
    currency: &str,
    voucher_dates: &HashMap<(String, String), Option<String>>,
) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut data = Vec::new();
    ctcpl530::listar(path, None, &mut data)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let indexes = headers
        .iter()
        .enumerate()
        .map(|(index, name)| (name.to_owned(), index))
        .collect::<HashMap<_, _>>();
    let mut output = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if field(&record, &indexes, "declaration_period")? != month
            || field(&record, &indexes, "currency")? != currency
        {
            continue;
        }
        output.push(addition_entry(
            &record,
            &indexes,
            month,
            currency,
            row_number,
            voucher_dates,
        )?);
    }
    Ok(output)
}

fn addition_entry(
    record: &StringRecord,
    indexes: &HashMap<String, usize>,
    month: &str,
    currency: &str,
    row_number: usize,
    voucher_dates: &HashMap<(String, String), Option<String>>,
) -> Result<Entry, Box<dyn Error>> {
    let mut fields = blank_record();
    set_common(&mut fields, "additional", month, currency);
    let subjournal = field(record, indexes, "original_subjournal")?;
    let voucher = field(record, indexes, "original_voucher")?;
    set(&mut fields, "subjournal", subjournal);
    set(&mut fields, "voucher", voucher);
    set(
        &mut fields,
        "identity_type",
        field(record, indexes, "identity_type")?,
    );
    set(
        &mut fields,
        "identity_number",
        field(record, indexes, "identity_number")?,
    );
    set(
        &mut fields,
        "provider_name",
        field(record, indexes, "supplier_name")?,
    );
    set(
        &mut fields,
        "document_type",
        field(record, indexes, "document_type")?,
    );
    let series = field(record, indexes, "series")?;
    let number = field(record, indexes, "document_number")?;
    set(&mut fields, "series", series);
    set(
        &mut fields,
        "document_number",
        if series.is_empty() {
            number.to_owned()
        } else {
            format!("{series}-{number}")
        },
    );
    set(
        &mut fields,
        "document_date",
        field(record, indexes, "document_date")?,
    );
    set(&mut fields, "due_date", field(record, indexes, "due_date")?);
    set(
        &mut fields,
        "purchase_column",
        field(record, indexes, "purchase_column")?,
    );
    for (source, target) in [
        ("rectified_period", "rectified_period"),
        ("dua_year", "dua_year"),
        ("taxable_base_1", "taxable_base_1"),
        ("igv_1", "igv_1"),
        ("taxable_base_2", "taxable_base_2"),
        ("igv_2", "igv_2"),
        ("taxable_base_3", "taxable_base_3"),
        ("igv_3", "igv_3"),
        ("unaffected_amount", "unaffected_amount"),
        ("isc_amount", "isc_amount"),
        ("other_taxes", "other_taxes"),
        ("icbper", "icbper"),
        ("total_amount", "total_amount"),
        ("exchange_rate", "exchange_rate"),
        ("reference_date", "reference_date"),
        ("reference_type", "reference_type"),
        ("reference_series", "reference_series"),
        ("reference_number", "reference_number"),
        (
            "non_domiciled_payment_document",
            "non_domiciled_payment_document",
        ),
        ("detraction_date", "detraction_date"),
        (
            "detraction_certificate_number",
            "detraction_certificate_number",
        ),
        ("retention", "retention"),
        ("payment_method", "payment_method"),
        ("state", "state"),
    ] {
        set(&mut fields, target, field(record, indexes, source)?);
    }
    set(
        &mut fields,
        "source_sequence_type",
        field(record, indexes, "sequence_type")?,
    );
    set(
        &mut fields,
        "source_sequence",
        field(record, indexes, "sequence")?,
    );
    set(
        &mut fields,
        "goods_service_type",
        field(record, indexes, "goods_service_type")?,
    );
    set(
        &mut fields,
        "contract_project",
        field(record, indexes, "contract_project")?,
    );
    let voucher_key = (subjournal.to_owned(), voucher.to_owned());
    let linked_date = voucher_dates.get(&voucher_key).cloned().flatten();
    let date_basis = if linked_date.is_some() {
        "original-voucher-archive"
    } else {
        "document-date-fallback"
    };
    let sort_date = if let Some(date) = linked_date.as_deref() {
        set(&mut fields, "voucher_date", date);
        set(&mut fields, "sort_date", date);
        date.to_owned()
    } else {
        let date = field(record, indexes, "document_date")?.to_owned();
        set(&mut fields, "sort_date", &date);
        date
    };
    set(&mut fields, "voucher_date_basis", date_basis);
    let sort_supplier = format!(
        "{}:{}",
        field(record, indexes, "identity_type")?,
        field(record, indexes, "identity_number")?
    );
    set(&mut fields, "sort_supplier", &sort_supplier);
    let amount = parse_amount(
        field(record, indexes, "total_amount")?,
        &format!("purchase additions row {row_number} total"),
    )?;
    Ok(Entry {
        fields,
        amount,
        sort_date,
        sort_supplier,
    })
}

fn voucher_dates(rows: &[&ctregc22::Row]) -> HashMap<(String, String), Option<String>> {
    let mut dates = HashMap::new();
    for row in rows {
        let key = (
            row[ctregc22::SUBJOURNAL].clone(),
            row[ctregc22::VOUCHER].clone(),
        );
        let date = row[ctregc22::VOUCHER_DATE].clone();
        dates
            .entry(key)
            .and_modify(|existing: &mut Option<String>| {
                if existing.as_deref() != Some(date.as_str()) {
                    *existing = None;
                }
            })
            .or_insert(Some(date));
    }
    dates
}

fn sum_type(entries: &[Entry], record_type: &str) -> Result<i128, Box<dyn Error>> {
    entries
        .iter()
        .filter(|entry| value(&entry.fields, "record_type") == record_type)
        .try_fold(0_i128, |total, entry| {
            total
                .checked_add(entry.amount)
                .ok_or_else(|| format!("{record_type} purchase total overflow").into())
        })
}

fn field<'a>(
    record: &'a StringRecord,
    indexes: &HashMap<String, usize>,
    name: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let index = indexes
        .get(name)
        .ok_or_else(|| format!("purchase additions CSV has no {name} column"))?;
    record
        .get(*index)
        .ok_or_else(|| format!("purchase additions row has no {name} value").into())
}

fn blank_record() -> Vec<String> {
    vec![String::new(); COLUMNS.len()]
}

fn set(row: &mut [String], column: &str, value: impl Into<String>) {
    let index = COLUMNS
        .iter()
        .position(|name| *name == column)
        .expect("internal CTCPL535 column name");
    row[index] = value.into();
}

fn value<'a>(row: &'a [String], column: &str) -> &'a str {
    let index = COLUMNS
        .iter()
        .position(|name| *name == column)
        .expect("internal CTCPL535 column name");
    row[index].as_str()
}

fn set_common(row: &mut [String], record_type: &str, month: &str, currency: &str) {
    set(row, "record_type", record_type);
    set(row, "parity", "partial");
    set(row, "month", month);
    set(row, "selected_currency", currency);
}

fn parse_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() || value == "-" {
        Ok(0)
    } else {
        cents(value).map_err(|error| format!("{label}: {error}").into())
    }
}
