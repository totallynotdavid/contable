use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctregv12},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 33] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "order",
    "total_by_date",
    "subjournal_summary",
    "company",
    "company_extended",
    "use_extended_company",
    "summary_label",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "register_column",
    "document_type",
    "series",
    "document_number",
    "customer_ruc",
    "customer_name",
    "transaction_currency",
    "taxable_base",
    "recalculated_base",
    "exports",
    "unaffected",
    "igv",
    "recalculated_igv",
    "isc",
    "other_taxes",
    "discount",
    "icbper",
    "total",
];

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub order: &'a str,
    pub total_by_date: &'a str,
    pub subjournal_summary: &'a str,
    pub company: &'a str,
    pub company_extended: &'a str,
    pub use_extended_company: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    taxable_base: i128,
    recalculated_base: i128,
    exports: i128,
    unaffected: i128,
    igv: i128,
    recalculated_igv: i128,
    isc: i128,
    other_taxes: i128,
    discount: i128,
    icbper: i128,
    total: i128,
}

impl Amounts {
    fn add_row(&mut self, row: &[String], columns: AmountColumns) -> Result<(), Box<dyn Error>> {
        self.taxable_base = add(
            self.taxable_base,
            amount(row, columns.taxable_base)?,
            "taxable base",
        )?;
        self.recalculated_base = add(
            self.recalculated_base,
            amount(row, columns.recalculated_base)?,
            "recalculated base",
        )?;
        self.exports = add(self.exports, amount(row, columns.exports)?, "exports")?;
        self.unaffected = add(
            self.unaffected,
            amount(row, columns.unaffected)?,
            "unaffected",
        )?;
        self.igv = add(self.igv, amount(row, columns.igv)?, "IGV")?;
        self.recalculated_igv = add(
            self.recalculated_igv,
            amount(row, columns.recalculated_igv)?,
            "recalculated IGV",
        )?;
        self.isc = add(self.isc, amount(row, columns.isc)?, "ISC")?;
        self.other_taxes = add(
            self.other_taxes,
            amount(row, columns.other_taxes)?,
            "other taxes",
        )?;
        self.discount = add(self.discount, amount(row, columns.discount)?, "discount")?;
        self.icbper = add(self.icbper, amount(row, columns.icbper)?, "ICBPER")?;
        self.total = add(self.total, amount(row, columns.total)?, "total")?;
        Ok(())
    }

    fn fields(self) -> [String; 11] {
        [
            money(self.taxable_base),
            money(self.recalculated_base),
            money(self.exports),
            money(self.unaffected),
            money(self.igv),
            money(self.recalculated_igv),
            money(self.isc),
            money(self.other_taxes),
            money(self.discount),
            money(self.icbper),
            money(self.total),
        ]
    }

    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.taxable_base = add(self.taxable_base, other.taxable_base, "taxable base")?;
        self.recalculated_base = add(
            self.recalculated_base,
            other.recalculated_base,
            "recalculated base",
        )?;
        self.exports = add(self.exports, other.exports, "exports")?;
        self.unaffected = add(self.unaffected, other.unaffected, "unaffected")?;
        self.igv = add(self.igv, other.igv, "IGV")?;
        self.recalculated_igv = add(
            self.recalculated_igv,
            other.recalculated_igv,
            "recalculated IGV",
        )?;
        self.isc = add(self.isc, other.isc, "ISC")?;
        self.other_taxes = add(self.other_taxes, other.other_taxes, "other taxes")?;
        self.discount = add(self.discount, other.discount, "discount")?;
        self.icbper = add(self.icbper, other.icbper, "ICBPER")?;
        self.total = add(self.total, other.total, "total")?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct AmountColumns {
    taxable_base: usize,
    recalculated_base: usize,
    exports: usize,
    unaffected: usize,
    igv: usize,
    recalculated_igv: usize,
    isc: usize,
    other_taxes: usize,
    discount: usize,
    icbper: usize,
    total: usize,
}

#[derive(Clone, Copy)]
struct Columns {
    document_date: usize,
    voucher_date: usize,
    subjournal: usize,
    voucher: usize,
    register_column: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    annex_type: usize,
    annex_code: usize,
    customer_ruc: usize,
    customer_name: usize,
    transaction_currency: usize,
    amounts: AmountColumns,
}

pub fn emitir(
    register_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let columns = columns(selection.currency)?;
    let mut source = ctregv12::leer(register_path)?;
    source.retain(|row| has_currency_amounts(row, columns, selection.currency));
    source.sort_by_key(|row| sort_key(row, columns, selection.order));

    let mut output = Vec::<Vec<String>>::with_capacity(source.len() + 4);
    output.push(criteria_row(&selection));
    let mut grand_total = Amounts::default();
    let mut subjournal_totals = BTreeMap::<String, Amounts>::new();
    let mut active_date: Option<String> = None;
    let mut date_total = Amounts::default();

    for row in &source {
        let row_amounts = row_amounts(row, columns.amounts)?;
        grand_total.add(row_amounts)?;
        if selection.subjournal_summary == "S" {
            let key = row[columns.subjournal].clone();
            let subtotal = subjournal_totals.entry(key).or_default();
            subtotal.add(row_amounts)?;
        }
        if selection.total_by_date == "S" {
            let date = row[columns.document_date].clone();
            if active_date.as_ref().is_some_and(|current| current != &date) {
                output.push(total_row(
                    &selection,
                    "date_total",
                    "TOTAL DEL DÍA",
                    active_date.as_deref().unwrap_or(""),
                    "",
                    date_total,
                ));
                date_total = Amounts::default();
            }
            active_date = Some(date);
            date_total.add(row_amounts)?;
        }
        output.push(detail_row(row, columns, &selection, row_amounts));
    }

    if selection.total_by_date == "S" {
        if let Some(date) = active_date {
            output.push(total_row(
                &selection,
                "date_total",
                "TOTAL DEL DÍA",
                &date,
                "",
                date_total,
            ));
        }
    }
    if selection.subjournal_summary == "S" {
        output.extend(subjournal_totals.into_iter().map(|(subjournal, amounts)| {
            total_row(
                &selection,
                "subjournal_total",
                "TOTAL SUBDIARIO",
                "",
                &subjournal,
                amounts,
            )
        }));
    }
    output.push(total_row(
        &selection,
        "grand_total",
        "TOTAL GENERAL",
        "",
        "",
        grand_total,
    ));

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for row in output {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.month.len() != 7
        || selection.month.as_bytes().get(4) != Some(&b'-')
        || !selection
            .month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{}-01", selection.month))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.order, "1" | "2" | "3" | "4" | "5") {
        return Err("order must be 1, 2, 3, 4, or 5".into());
    }
    if !matches!(selection.total_by_date, "S" | "N")
        || !matches!(selection.subjournal_summary, "S" | "N")
        || !matches!(selection.use_extended_company, "S" | "N")
    {
        return Err("report options must be S or N".into());
    }
    if selection.total_by_date == "S" && selection.order != "2" {
        return Err("totals by document date require order 2".into());
    }
    if selection.company.trim().is_empty() {
        return Err("company is required".into());
    }
    if selection.use_extended_company == "S" && selection.company_extended.trim().is_empty() {
        return Err("extended company name is required when selected".into());
    }
    Ok(())
}

fn columns(currency: &str) -> Result<Columns, Box<dyn Error>> {
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name)
            .ok_or_else(|| format!("sales register column {name} is missing").into())
    };
    let amount = |tail: &str| index(&format!("{prefix}{tail}"));
    let discount = index(if currency == "MN" {
        "VT_MDESCT"
    } else {
        "VT_UDESCT"
    })?;
    let icbper = index(if currency == "MN" {
        "VT_MNICBPER"
    } else {
        "VT_USICBPER"
    })?;
    Ok(Columns {
        document_date: index("VT_FECDOC")?,
        voucher_date: index("VT_FECCOM")?,
        subjournal: index("VT_SUBDIA")?,
        voucher: index("VT_COMPRO")?,
        register_column: index("VT_COLUM")?,
        document_type: index("VT_TIPDOC")?,
        series: index("VT_SERDOC")?,
        document_number: index("VT_NUMDOC")?,
        annex_type: index("VT_VANEXO")?,
        annex_code: index("VT_CODANE")?,
        customer_ruc: index("VT_RUC")?,
        customer_name: index("VT_NOMBRE")?,
        transaction_currency: index("VT_CODMON")?,
        amounts: AmountColumns {
            taxable_base: amount("AFEC")?,
            recalculated_base: amount("BAIMR")?,
            exports: amount("EXPO")?,
            unaffected: amount("INAF")?,
            igv: amount("IGV")?,
            recalculated_igv: amount("IGVR")?,
            isc: amount("ISC")?,
            other_taxes: amount("OTR")?,
            discount,
            icbper,
            total: amount("TOTAL")?,
        },
    })
}

fn sort_key(
    row: &[String],
    columns: Columns,
    order: &str,
) -> (String, String, String, String, String) {
    let document_type = row[columns.document_type].clone();
    let series = row[columns.series].clone();
    let number = row[columns.document_number].clone();
    let document_date = row[columns.document_date].clone();
    match order {
        "1" => (document_type, series, number, document_date, String::new()),
        "2" => (document_date, document_type, series, number, String::new()),
        "3" => (
            row[columns.voucher_date].clone(),
            document_type,
            series,
            number,
            String::new(),
        ),
        "4" => (
            row[columns.annex_type].clone(),
            row[columns.annex_code].clone(),
            document_type,
            series,
            number,
        ),
        "5" => (
            row[columns.subjournal].clone(),
            document_date,
            document_type,
            series,
            number,
        ),
        _ => unreachable!("order was validated"),
    }
}

fn row_amounts(row: &[String], columns: AmountColumns) -> Result<Amounts, Box<dyn Error>> {
    let mut amounts = Amounts::default();
    amounts.add_row(row, columns)?;
    Ok(amounts)
}

fn has_currency_amounts(row: &[String], columns: Columns, currency: &str) -> bool {
    if row[columns.transaction_currency] == currency {
        return true;
    }
    // Legacy archives can carry converted amounts; CTREGV11's native-only rows leave these blank.
    [
        columns.amounts.taxable_base,
        columns.amounts.recalculated_base,
        columns.amounts.exports,
        columns.amounts.unaffected,
        columns.amounts.igv,
        columns.amounts.recalculated_igv,
        columns.amounts.isc,
        columns.amounts.other_taxes,
        columns.amounts.discount,
        columns.amounts.icbper,
        columns.amounts.total,
    ]
    .into_iter()
    .any(|index| !row[index].is_empty())
}

fn amount(row: &[String], index: usize) -> Result<i128, Box<dyn Error>> {
    if row[index].is_empty() {
        Ok(0)
    } else {
        cents(&row[index]).map_err(|error| format!("invalid sales amount: {error}").into())
    }
}

fn add(left: i128, right: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| format!("sales {label} total overflow").into())
}

fn criteria_row(selection: &Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.order.to_owned();
    row[5] = selection.total_by_date.to_owned();
    row[6] = selection.subjournal_summary.to_owned();
    row[7] = selection.company.to_owned();
    row[8] = selection.company_extended.to_owned();
    row[9] = selection.use_extended_company.to_owned();
    row
}

fn detail_row(
    source: &[String],
    columns: Columns,
    selection: &Selection<'_>,
    amounts: Amounts,
) -> Vec<String> {
    let mut row = base_row(selection, "detail", "");
    row[11] = source[columns.document_date].clone();
    row[12] = source[columns.voucher_date].clone();
    row[13] = source[columns.subjournal].clone();
    row[14] = source[columns.voucher].clone();
    row[15] = source[columns.register_column].clone();
    row[16] = source[columns.document_type].clone();
    row[17] = source[columns.series].clone();
    row[18] = source[columns.document_number].clone();
    row[19] = source[columns.customer_ruc].clone();
    row[20] = source[columns.customer_name].clone();
    row[21] = source[columns.transaction_currency].clone();
    set_amounts(&mut row, amounts);
    row
}

fn total_row(
    selection: &Selection<'_>,
    kind: &str,
    label: &str,
    document_date: &str,
    subjournal: &str,
    amounts: Amounts,
) -> Vec<String> {
    let mut row = base_row(selection, kind, label);
    row[11] = document_date.to_owned();
    row[13] = subjournal.to_owned();
    set_amounts(&mut row, amounts);
    row
}

fn base_row(selection: &Selection<'_>, kind: &str, label: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = kind.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.order.to_owned();
    row[5] = selection.total_by_date.to_owned();
    row[6] = selection.subjournal_summary.to_owned();
    row[7] = selection.company.to_owned();
    row[8] = selection.company_extended.to_owned();
    row[9] = selection.use_extended_company.to_owned();
    row[10] = label.to_owned();
    row
}

fn set_amounts(row: &mut [String], amounts: Amounts) {
    for (index, value) in amounts.fields().into_iter().enumerate() {
        row[22 + index] = value;
    }
}
