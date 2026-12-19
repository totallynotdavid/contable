use crate::contabilidad::{ctregc27, importes::money};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 34] = [
    "record_type",
    "parity",
    "month",
    "date_basis",
    "order",
    "selected_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "currency",
    "provider",
    "ruc",
    "provider_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "purchase_column",
    "taxable_base",
    "unaffected_base",
    "igv_rate",
    "igv_amount",
    "isc_amount",
    "perception_amount",
    "icbper_amount",
    "other_tax_amount",
    "other_taxes_amount",
    "total_amount",
    "reference_annex",
    "deduction_number",
    "deduction_date",
    "deduction_amount",
    "payment_method",
    "purchase_count",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub date_basis: &'a str,
    pub order: &'a str,
}

#[derive(Default)]
struct Totals {
    count: usize,
    taxable_base: i128,
    unaffected_base: i128,
    igv: i128,
    isc: i128,
    perception: i128,
    icbper: i128,
    other_tax: i128,
    other_taxes: i128,
    total: i128,
}

impl Totals {
    fn add(&mut self, purchase: &ctregc27::Compra) -> Result<(), Box<dyn Error>> {
        self.count += 1;
        self.taxable_base = add(self.taxable_base, purchase.taxable_base, "taxable base")?;
        self.unaffected_base = add(
            self.unaffected_base,
            purchase.unaffected_base,
            "unaffected base",
        )?;
        self.igv = add(self.igv, purchase.igv_amount, "IGV")?;
        self.isc = add(self.isc, purchase.isc_amount, "ISC")?;
        self.perception = add(self.perception, purchase.perception_amount, "perception")?;
        self.icbper = add(self.icbper, purchase.icbper_amount, "ICBPER")?;
        self.other_tax = add(self.other_tax, purchase.other_tax_amount, "other tax")?;
        self.other_taxes = add(self.other_taxes, purchase.other_taxes_amount, "other taxes")?;
        self.total = add(self.total, purchase.total_amount, "total")?;
        Ok(())
    }
}

fn add(left: i128, right: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| format!("{label} total overflow").into())
}

pub fn emitir(
    journal_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_seleccion(selection)?;
    let mut purchases: Vec<_> =
        ctregc27::compras_contado(journal_path, selection.month, selection.date_basis)?
            .into_iter()
            .filter(|purchase| {
                let date = match selection.date_basis {
                    "documento" => purchase.document_date.as_str(),
                    "comprobante" => purchase.voucher_date.as_str(),
                    _ => unreachable!("date basis is validated"),
                };
                date.get(..7) == Some(selection.month)
            })
            .collect();
    purchases.sort_by(|left, right| {
        let primary = match selection.order {
            "proveedor" => (
                left.provider_name.as_str(),
                left.document_type.as_str(),
                left.document_number.as_str(),
            )
                .cmp(&(
                    right.provider_name.as_str(),
                    right.document_type.as_str(),
                    right.document_number.as_str(),
                )),
            "tipo" => (
                left.document_type.as_str(),
                left.document_number.as_str(),
                "",
            )
                .cmp(&(
                    right.document_type.as_str(),
                    right.document_number.as_str(),
                    "",
                )),
            "fecha" => (
                selected_date(left, selection.date_basis),
                left.document_type.as_str(),
                left.document_number.as_str(),
            )
                .cmp(&(
                    selected_date(right, selection.date_basis),
                    right.document_type.as_str(),
                    right.document_number.as_str(),
                )),
            "subdiario" => (
                left.subjournal.as_str(),
                left.document_type.as_str(),
                left.document_number.as_str(),
            )
                .cmp(&(
                    right.subjournal.as_str(),
                    right.document_type.as_str(),
                    right.document_number.as_str(),
                )),
            _ => unreachable!("order is validated"),
        };
        primary.then_with(|| {
            (
                left.voucher_date.as_str(),
                left.subjournal.as_str(),
                left.voucher.as_str(),
                left.provider.as_str(),
            )
                .cmp(&(
                    right.voucher_date.as_str(),
                    right.subjournal.as_str(),
                    right.voucher.as_str(),
                    right.provider.as_str(),
                ))
        })
    });

    let mut totals = BTreeMap::<String, Totals>::new();
    for purchase in &purchases {
        totals
            .entry(purchase.currency.clone())
            .or_default()
            .add(purchase)?;
    }
    write_report(&purchases, &totals, selection, &mut out)
}

fn validar_seleccion(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7
        || !selection.month.is_ascii()
        || selection.month.as_bytes()[4] != b'-'
        || !selection.month[..4]
            .bytes()
            .all(|byte| byte.is_ascii_digit())
        || !selection.month[5..]
            .bytes()
            .all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&selection.month[5..].parse::<u8>()?)
    {
        return Err("month must be YYYY-MM".into());
    }
    if !matches!(selection.date_basis, "documento" | "comprobante") {
        return Err("date basis must be documento or comprobante".into());
    }
    if !matches!(
        selection.order,
        "proveedor" | "tipo" | "fecha" | "subdiario"
    ) {
        return Err("order must be proveedor, tipo, fecha, or subdiario".into());
    }
    Ok(())
}

fn write_report(
    purchases: &[ctregc27::Compra],
    totals: &BTreeMap<String, Totals>,
    selection: Selection<'_>,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = blank_row();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selection.month.to_owned();
    criteria[3] = selection.date_basis.to_owned();
    criteria[4] = selection.order.to_owned();
    writer.write_record(criteria)?;

    for purchase in purchases {
        let mut row = blank_row();
        row[0] = "purchase".to_owned();
        row[1] = "partial".to_owned();
        row[5] = selected_date(purchase, selection.date_basis).to_owned();
        row[6] = purchase.voucher_date.clone();
        row[7] = purchase.subjournal.clone();
        row[8] = purchase.voucher.clone();
        row[9] = purchase.currency.clone();
        row[10] = purchase.provider.clone();
        row[11] = purchase.ruc.clone();
        row[12] = purchase.provider_name.clone();
        row[13] = purchase.document_type.clone();
        row[14] = purchase.document_number.clone();
        row[15] = purchase.document_date.clone();
        row[16] = purchase.due_date.clone();
        row[17] = purchase.purchase_column.clone();
        row[18] = money(purchase.taxable_base);
        row[19] = money(purchase.unaffected_base);
        row[20] = purchase.igv_rate.clone();
        row[21] = money(purchase.igv_amount);
        row[22] = money(purchase.isc_amount);
        row[23] = money(purchase.perception_amount);
        row[24] = money(purchase.icbper_amount);
        row[25] = money(purchase.other_tax_amount);
        row[26] = money(purchase.other_taxes_amount);
        row[27] = money(purchase.total_amount);
        row[28] = purchase.reference_annex.clone();
        row[29] = purchase.deduction_number.clone();
        row[30] = purchase.deduction_date.clone();
        row[31] = money(purchase.deduction_amount);
        row[32] = purchase.payment_method.clone();
        writer.write_record(row)?;
    }

    for (currency, amounts) in totals {
        let mut row = blank_row();
        row[0] = "currency_total".to_owned();
        row[1] = "partial".to_owned();
        row[2] = selection.month.to_owned();
        row[3] = selection.date_basis.to_owned();
        row[4] = selection.order.to_owned();
        row[9] = currency.clone();
        row[18] = money(amounts.taxable_base);
        row[19] = money(amounts.unaffected_base);
        row[21] = money(amounts.igv);
        row[22] = money(amounts.isc);
        row[23] = money(amounts.perception);
        row[24] = money(amounts.icbper);
        row[25] = money(amounts.other_tax);
        row[26] = money(amounts.other_taxes);
        row[27] = money(amounts.total);
        row[33] = amounts.count.to_string();
        writer.write_record(row)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn selected_date<'a>(purchase: &'a ctregc27::Compra, date_basis: &str) -> &'a str {
    match date_basis {
        "documento" => &purchase.document_date,
        "comprobante" => &purchase.voucher_date,
        _ => unreachable!("date basis is validated"),
    }
}

fn blank_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}
