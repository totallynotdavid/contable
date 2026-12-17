use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctregc22, ctregc23},
};
use std::{cmp::Ordering, error::Error, io::Write, path::Path};

const METADATA_COLUMNS: [&str; 7] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "sort_order",
    "sort_name",
    "subjournal_break",
];
const TOTAL_COLUMNS: [usize; 4] = [
    ctregc22::TAXABLE_BASE,
    ctregc22::IGV_AMOUNT,
    ctregc22::UNAFFECTED_BASE,
    ctregc22::TOTAL_AMOUNT,
];

fn field(row: &ctregc22::Row, index: usize) -> &str {
    row[index].as_str()
}

#[derive(Clone, Copy)]
enum Order {
    SubjournalVoucherBreak,
    DocumentDate,
    VoucherDate,
    ProviderAnnex,
    SubjournalVoucher,
    SubjournalDocumentDateBreak,
}

impl Order {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "1" => Ok(Self::SubjournalVoucherBreak),
            "2" => Ok(Self::DocumentDate),
            "3" => Ok(Self::VoucherDate),
            "4" => Ok(Self::ProviderAnnex),
            "5" => Ok(Self::SubjournalVoucher),
            "6" => Ok(Self::SubjournalDocumentDateBreak),
            _ => Err("order must be 1 through 6".into()),
        }
    }

    fn number(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "1",
            Self::DocumentDate => "2",
            Self::VoucherDate => "3",
            Self::ProviderAnnex => "4",
            Self::SubjournalVoucher => "5",
            Self::SubjournalDocumentDateBreak => "6",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::SubjournalVoucherBreak => "subdiario-comprobante-con-quiebre",
            Self::DocumentDate => "fecha-documento",
            Self::VoucherDate => "fecha-comprobante",
            Self::ProviderAnnex => "anexo-proveedor",
            Self::SubjournalVoucher => "subdiario-comprobante-sin-quiebre",
            Self::SubjournalDocumentDateBreak => "subdiario-fecha-documento-con-quiebre",
        }
    }

    fn break_by_subjournal(self) -> bool {
        matches!(
            self,
            Self::SubjournalVoucherBreak | Self::SubjournalDocumentDateBreak
        )
    }

    fn compare(self, left: &ctregc22::Row, right: &ctregc22::Row) -> Ordering {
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
            Self::ProviderAnnex => (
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

pub fn emitir(
    archive_path: &Path,
    month: &str,
    currency: &str,
    order: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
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

    let mut writer = csv::Writer::from_writer(&mut out);
    let mut headers = METADATA_COLUMNS.to_vec();
    headers.extend([
        "document_date",
        "due_date",
        "document_type",
        "document_number",
        "ruc",
        "provider_name",
        "taxable_base",
        "igv_amount",
        "unaffected_base",
        "total_amount",
        "subjournal",
        "voucher",
        "exchange_rate",
        "deduction_number",
        "deduction_date",
    ]);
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

    let mut totals = [0_i128; TOTAL_COLUMNS.len()];
    let mut last_subjournal: Option<String> = None;
    for purchase in purchases {
        ctregc23::validar_compra(&purchase)?;
        for (total, index) in totals.iter_mut().zip(TOTAL_COLUMNS) {
            if purchase[index].is_empty() {
                continue;
            }
            *total = total
                .checked_add(cents(&purchase[index])?)
                .ok_or("purchase report total overflow")?;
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

        let mut row = vec![
            "purchase".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            order.number().to_owned(),
            order.label().to_owned(),
            break_marker.to_owned(),
        ];
        row.extend([
            purchase[ctregc22::DOCUMENT_DATE].clone(),
            purchase[ctregc22::DUE_DATE].clone(),
            purchase[ctregc22::DOCUMENT_TYPE].clone(),
            purchase[ctregc22::DOCUMENT_NUMBER].clone(),
            purchase[ctregc22::RUC].clone(),
            purchase[ctregc22::PROVIDER_NAME].clone(),
            purchase[ctregc22::TAXABLE_BASE].clone(),
            purchase[ctregc22::IGV_AMOUNT].clone(),
            purchase[ctregc22::UNAFFECTED_BASE].clone(),
            purchase[ctregc22::TOTAL_AMOUNT].clone(),
            purchase[ctregc22::SUBJOURNAL].clone(),
            purchase[ctregc22::VOUCHER].clone(),
            String::new(),
            purchase[ctregc22::DEDUCTION_NUMBER].clone(),
            purchase[ctregc22::DEDUCTION_DATE].clone(),
        ]);
        writer.write_record(row)?;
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
    for (amount, index) in totals.into_iter().zip([
        METADATA_COLUMNS.len() + 6,
        METADATA_COLUMNS.len() + 7,
        METADATA_COLUMNS.len() + 8,
        METADATA_COLUMNS.len() + 9,
    ]) {
        total[index] = money(amount);
    }
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}
