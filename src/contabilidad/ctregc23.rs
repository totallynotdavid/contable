use crate::{
    contabilidad::{ctregc22, ctregc27},
    vouchers::{cents, money},
};
use std::{cmp::Ordering, error::Error, io::Write, path::Path};

const SOURCE_COLUMNS_START: usize = 4;

#[derive(Clone, Copy)]
pub(crate) enum Order {
    SubjournalVoucherBreak,
    DocumentDate,
    VoucherDate,
    Provider,
    SubjournalVoucher,
    SubjournalDocumentDateBreak,
}

fn field(row: &ctregc22::Row, index: usize) -> &str {
    row[index].as_str()
}

impl Order {
    pub(crate) fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "1" => Ok(Self::SubjournalVoucherBreak),
            "2" => Ok(Self::DocumentDate),
            "3" => Ok(Self::VoucherDate),
            "4" => Ok(Self::Provider),
            "5" => Ok(Self::SubjournalVoucher),
            "6" => Ok(Self::SubjournalDocumentDateBreak),
            _ => Err("order must be 1 through 6".into()),
        }
    }

    pub(crate) fn number(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "1",
            Self::DocumentDate => "2",
            Self::VoucherDate => "3",
            Self::Provider => "4",
            Self::SubjournalVoucher => "5",
            Self::SubjournalDocumentDateBreak => "6",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "subdiario-comprobante-con-quiebre",
            Self::DocumentDate => "fecha-documento",
            Self::VoucherDate => "fecha-comprobante",
            Self::Provider => "proveedor",
            Self::SubjournalVoucher => "subdiario-comprobante-sin-quiebre",
            Self::SubjournalDocumentDateBreak => "subdiario-fecha-documento-con-quiebre",
        }
    }

    pub(crate) fn break_by_subjournal(self) -> bool {
        matches!(
            self,
            Self::SubjournalVoucherBreak | Self::SubjournalDocumentDateBreak
        )
    }

    pub(crate) fn compare(self, left: &ctregc22::Row, right: &ctregc22::Row) -> Ordering {
        match self {
            Self::SubjournalVoucherBreak | Self::SubjournalVoucher => (
                field(left, ctregc22::SUBJOURNAL),
                field(left, ctregc22::VOUCHER),
            )
                .cmp(&(
                    field(right, ctregc22::SUBJOURNAL),
                    field(right, ctregc22::VOUCHER),
                )),
            Self::DocumentDate => (
                field(left, ctregc22::DOCUMENT_DATE),
                field(left, ctregc22::DOCUMENT_TYPE),
                field(left, ctregc22::DOCUMENT_NUMBER),
            )
                .cmp(&(
                    field(right, ctregc22::DOCUMENT_DATE),
                    field(right, ctregc22::DOCUMENT_TYPE),
                    field(right, ctregc22::DOCUMENT_NUMBER),
                )),
            Self::VoucherDate => (
                field(left, ctregc22::VOUCHER_DATE),
                field(left, ctregc22::DOCUMENT_TYPE),
                field(left, ctregc22::DOCUMENT_NUMBER),
            )
                .cmp(&(
                    field(right, ctregc22::VOUCHER_DATE),
                    field(right, ctregc22::DOCUMENT_TYPE),
                    field(right, ctregc22::DOCUMENT_NUMBER),
                )),
            Self::Provider => (
                field(left, ctregc22::PROVIDER),
                field(left, ctregc22::DOCUMENT_TYPE),
                field(left, ctregc22::DOCUMENT_NUMBER),
            )
                .cmp(&(
                    field(right, ctregc22::PROVIDER),
                    field(right, ctregc22::DOCUMENT_TYPE),
                    field(right, ctregc22::DOCUMENT_NUMBER),
                )),
            Self::SubjournalDocumentDateBreak => (
                field(left, ctregc22::SUBJOURNAL),
                field(left, ctregc22::DOCUMENT_DATE),
                field(left, ctregc22::DOCUMENT_TYPE),
                field(left, ctregc22::DOCUMENT_NUMBER),
            )
                .cmp(&(
                    field(right, ctregc22::SUBJOURNAL),
                    field(right, ctregc22::DOCUMENT_DATE),
                    field(right, ctregc22::DOCUMENT_TYPE),
                    field(right, ctregc22::DOCUMENT_NUMBER),
                )),
        }
    }
}

const METADATA_COLUMNS: [&str; 7] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
];
const AMOUNT_COLUMNS: [usize; 8] = [17, 18, 20, 21, 22, 23, 27, 32];

pub fn emitir(
    archive_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let order = Order::parse(order)?;
    let archive = ctregc22::leer(archive_path)?;
    let mut purchases = archive
        .rows
        .into_iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
        .collect::<Vec<_>>();
    purchases.sort_by(|left, right| order.compare(left, right));

    let mut writer = csv::Writer::from_writer(out);
    let mut headers = METADATA_COLUMNS.to_vec();
    headers.extend(
        ctregc27::REGISTER_COLUMNS
            .iter()
            .skip(SOURCE_COLUMNS_START)
            .copied(),
    );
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
    for purchase in purchases {
        let subjournal = purchase[ctregc22::SUBJOURNAL].clone();
        let break_marker = if order.break_by_subjournal()
            && last_subjournal.as_deref() != Some(subjournal.as_str())
        {
            "S"
        } else {
            "N"
        };
        last_subjournal = Some(subjournal);

        validar_compra(&purchase)?;
        for (total, index) in totals.iter_mut().zip(AMOUNT_COLUMNS) {
            if !purchase[index].is_empty() {
                *total = total
                    .checked_add(cents(&purchase[index])?)
                    .ok_or("purchase register total overflow")?;
            }
        }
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
        total[7 + index - 4] = money(amount);
    }
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn validar_compra(row: &[String]) -> Result<(), Box<dyn Error>> {
    for index in AMOUNT_COLUMNS {
        if !row[index].is_empty() {
            cents(&row[index])
                .map_err(|error| format!("{}: {error}", ctregc27::REGISTER_COLUMNS[index]))?;
        }
    }
    if row[ctregc22::PROVIDER].is_empty()
        || row[ctregc22::DOCUMENT_TYPE].is_empty()
        || row[ctregc22::DOCUMENT_NUMBER].is_empty()
    {
        return Err("purchase provider and document identity are required".into());
    }
    Ok(())
}

pub(crate) fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    let Some((year, month_number)) = month.split_once('-') else {
        return Err("month must be YYYY-MM".into());
    };
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || month_number.len() != 2
        || !month_number.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&month_number.parse::<u8>().unwrap_or_default())
    {
        return Err("month must be YYYY-MM".into());
    }
    Ok(())
}
