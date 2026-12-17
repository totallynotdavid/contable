use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctcpl510, ctregv12},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 45] = [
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
    "source",
    "summary_label",
    "state",
    "document_date",
    "voucher_date",
    "subjournal",
    "voucher",
    "sequence_type",
    "sequence",
    "register_column",
    "document_type",
    "series",
    "document_number",
    "document_number_end",
    "identity_type",
    "identity_number",
    "customer_name",
    "transaction_currency",
    "taxable_base",
    "recalculated_base",
    "exports",
    "exempt",
    "unaffected",
    "igv",
    "recalculated_igv",
    "isc",
    "other_taxes",
    "discount",
    "icbper",
    "total",
    "rectified_period",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_number",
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
    taxable_base: Option<i128>,
    recalculated_base: Option<i128>,
    exports: Option<i128>,
    exempt: Option<i128>,
    unaffected: Option<i128>,
    igv: Option<i128>,
    recalculated_igv: Option<i128>,
    isc: Option<i128>,
    other_taxes: Option<i128>,
    discount: Option<i128>,
    icbper: Option<i128>,
    total: Option<i128>,
}

impl Amounts {
    fn add(self, other: Self) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            taxable_base: add_known(self.taxable_base, other.taxable_base, "taxable base")?,
            recalculated_base: add_known(
                self.recalculated_base,
                other.recalculated_base,
                "recalculated base",
            )?,
            exports: add_known(self.exports, other.exports, "exports")?,
            exempt: add_known(self.exempt, other.exempt, "exempt")?,
            unaffected: add_known(self.unaffected, other.unaffected, "unaffected")?,
            igv: add_known(self.igv, other.igv, "IGV")?,
            recalculated_igv: add_known(
                self.recalculated_igv,
                other.recalculated_igv,
                "recalculated IGV",
            )?,
            isc: add_known(self.isc, other.isc, "ISC")?,
            other_taxes: add_known(self.other_taxes, other.other_taxes, "other taxes")?,
            discount: add_known(self.discount, other.discount, "discount")?,
            icbper: add_known(self.icbper, other.icbper, "ICBPER")?,
            total: add_known(self.total, other.total, "total")?,
        })
    }

    fn fields(self) -> [String; 12] {
        [
            display_amount(self.taxable_base),
            display_amount(self.recalculated_base),
            display_amount(self.exports),
            display_amount(self.exempt),
            display_amount(self.unaffected),
            display_amount(self.igv),
            display_amount(self.recalculated_igv),
            display_amount(self.isc),
            display_amount(self.other_taxes),
            display_amount(self.discount),
            display_amount(self.icbper),
            display_amount(self.total),
        ]
    }
}

#[derive(Default)]
struct Totals {
    amounts: Option<Amounts>,
}

impl Totals {
    fn add(&mut self, row: Amounts) -> Result<(), Box<dyn Error>> {
        self.amounts = Some(match self.amounts {
            Some(previous) => previous.add(row)?,
            None => row,
        });
        Ok(())
    }
}

struct Detail {
    source: String,
    state: String,
    document_date: String,
    voucher_date: String,
    subjournal: String,
    voucher: String,
    sequence_type: String,
    sequence: String,
    register_column: String,
    document_type: String,
    series: String,
    document_number: String,
    document_number_end: String,
    identity_type: String,
    identity_number: String,
    customer_name: String,
    transaction_currency: String,
    rectified_period: String,
    reference_date: String,
    reference_type: String,
    reference_series: String,
    reference_number: String,
    amounts: Amounts,
}

#[derive(Clone, Copy)]
struct RegisterColumns {
    document_date: usize,
    voucher_date: usize,
    subjournal: usize,
    voucher: usize,
    register_column: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    identity_number: usize,
    customer_name: usize,
    transaction_currency: usize,
    amounts: RegisterAmountColumns,
}

#[derive(Clone, Copy)]
struct RegisterAmountColumns {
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

pub fn emitir(
    register_path: &Path,
    additions_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let columns = register_columns(selection.currency)?;
    let mut details = ctregv12::leer(register_path)?
        .into_iter()
        .filter(|row| has_currency_amounts(row, columns, selection.currency))
        .map(|row| register_detail(&row, columns))
        .collect::<Result<Vec<_>, _>>()?;
    details.extend(read_additions(additions_path, &selection)?);
    details.sort_by_key(|row| sort_key(row, selection.order));

    let mut output = Vec::<Vec<String>>::with_capacity(details.len() + 8);
    output.push(criteria_row(&selection));
    let mut date_totals = BTreeMap::<String, Totals>::new();
    let mut subjournal_totals = BTreeMap::<String, Totals>::new();
    let mut grand_totals = Totals::default();

    for detail in &details {
        if selection.total_by_date == "S" {
            date_totals
                .entry(detail.document_date.clone())
                .or_default()
                .add(detail.amounts)?;
        }
        grand_totals.add(detail.amounts)?;
        if selection.subjournal_summary == "S" {
            subjournal_totals
                .entry(detail.subjournal.clone())
                .or_default()
                .add(detail.amounts)?;
        }
    }

    for (index, detail) in details.iter().enumerate() {
        output.push(detail_row(&selection, detail));
        if selection.total_by_date == "S"
            && details
                .get(index + 1)
                .is_none_or(|next| next.document_date != detail.document_date)
        {
            let totals = date_totals
                .get(&detail.document_date)
                .expect("date total was accumulated");
            output.push(total_row(
                &selection,
                "date_total",
                "TOTAL POR FECHA",
                "combined",
                &detail.document_date,
                "",
                totals.amounts,
            ));
        }
    }

    output.extend(subjournal_totals.into_iter().map(|(subjournal, totals)| {
        total_row(
            &selection,
            "subjournal_total",
            "TOTAL SUBDIARIO",
            "combined",
            "",
            &subjournal,
            totals.amounts,
        )
    }));
    if let Some(amounts) = grand_totals.amounts {
        output.push(total_row(
            &selection,
            "grand_total",
            "TOTAL GENERAL",
            "combined",
            "",
            "",
            Some(amounts),
        ));
    }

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
    if !matches!(selection.order, "1" | "2" | "4" | "5") {
        return Err("order must be 1, 2, 4, or 5".into());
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

fn register_columns(currency: &str) -> Result<RegisterColumns, Box<dyn Error>> {
    let prefix = if currency == "MN" { "VT_MN" } else { "VT_US" };
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        ctregv12::indice(name)
            .ok_or_else(|| format!("sales register column {name} is missing").into())
    };
    let amount = |suffix: &str| index(&format!("{prefix}{suffix}"));
    Ok(RegisterColumns {
        document_date: index("VT_FECDOC")?,
        voucher_date: index("VT_FECCOM")?,
        subjournal: index("VT_SUBDIA")?,
        voucher: index("VT_COMPRO")?,
        register_column: index("VT_COLUM")?,
        document_type: index("VT_TIPDOC")?,
        series: index("VT_SERDOC")?,
        document_number: index("VT_NUMDOC")?,
        identity_number: index("VT_RUC")?,
        customer_name: index("VT_NOMBRE")?,
        transaction_currency: index("VT_CODMON")?,
        amounts: RegisterAmountColumns {
            taxable_base: amount("AFEC")?,
            recalculated_base: amount("BAIMR")?,
            exports: amount("EXPO")?,
            unaffected: amount("INAF")?,
            igv: amount("IGV")?,
            recalculated_igv: amount("IGVR")?,
            isc: amount("ISC")?,
            other_taxes: amount("OTR")?,
            discount: index(if currency == "MN" {
                "VT_MDESCT"
            } else {
                "VT_UDESCT"
            })?,
            icbper: index(if currency == "MN" {
                "VT_MNICBPER"
            } else {
                "VT_USICBPER"
            })?,
            total: amount("TOTAL")?,
        },
    })
}

fn has_currency_amounts(row: &[String], columns: RegisterColumns, currency: &str) -> bool {
    if row[columns.transaction_currency] == currency {
        return true;
    }
    let amounts = columns.amounts;
    [
        amounts.taxable_base,
        amounts.recalculated_base,
        amounts.exports,
        amounts.unaffected,
        amounts.igv,
        amounts.recalculated_igv,
        amounts.isc,
        amounts.other_taxes,
        amounts.discount,
        amounts.icbper,
        amounts.total,
    ]
    .into_iter()
    .any(|index| !row[index].is_empty())
}

fn register_detail(row: &[String], columns: RegisterColumns) -> Result<Detail, Box<dyn Error>> {
    let amount = |index: usize| parse_amount(row[index].as_str(), "sales register");
    let columns_amount = columns.amounts;
    Ok(Detail {
        source: "monthly_archive".to_owned(),
        state: String::new(),
        document_date: row[columns.document_date].clone(),
        voucher_date: row[columns.voucher_date].clone(),
        subjournal: row[columns.subjournal].clone(),
        voucher: row[columns.voucher].clone(),
        sequence_type: String::new(),
        sequence: String::new(),
        register_column: row[columns.register_column].clone(),
        document_type: row[columns.document_type].clone(),
        series: row[columns.series].clone(),
        document_number: row[columns.document_number].clone(),
        document_number_end: String::new(),
        identity_type: String::new(),
        identity_number: row[columns.identity_number].clone(),
        customer_name: row[columns.customer_name].clone(),
        transaction_currency: row[columns.transaction_currency].clone(),
        rectified_period: String::new(),
        reference_date: row[ctregv12::indice("VT_REFFEC").expect("known column")].clone(),
        reference_type: row[ctregv12::indice("VT_REFTD").expect("known column")].clone(),
        reference_series: row[ctregv12::indice("VT_REFSER").expect("known column")].clone(),
        reference_number: row[ctregv12::indice("VT_REFERE").expect("known column")].clone(),
        amounts: Amounts {
            taxable_base: Some(amount(columns_amount.taxable_base)?),
            recalculated_base: Some(amount(columns_amount.recalculated_base)?),
            exports: Some(amount(columns_amount.exports)?),
            exempt: None,
            unaffected: Some(amount(columns_amount.unaffected)?),
            igv: Some(amount(columns_amount.igv)?),
            recalculated_igv: Some(amount(columns_amount.recalculated_igv)?),
            isc: Some(amount(columns_amount.isc)?),
            other_taxes: Some(amount(columns_amount.other_taxes)?),
            discount: Some(amount(columns_amount.discount)?),
            icbper: Some(amount(columns_amount.icbper)?),
            total: Some(amount(columns_amount.total)?),
        },
    })
}

fn read_additions(path: &Path, selection: &Selection<'_>) -> Result<Vec<Detail>, Box<dyn Error>> {
    let mut data = Vec::new();
    ctcpl510::listar(path, Some(selection.month), &mut data)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| format!("sales additions column {name} is missing").into())
    };
    let col = AdditionsColumns {
        voucher_subjournal: index("voucher_subjournal")?,
        voucher: index("voucher")?,
        sequence_type: index("sequence_type")?,
        sequence: index("sequence")?,
        document_type: index("document_type")?,
        series: index("series")?,
        document_number: index("document_number")?,
        document_number_end: index("document_number_end")?,
        document_date: index("document_date")?,
        rectified_period: index("rectified_period")?,
        identity_type: index("identity_type")?,
        identity_number: index("customer_identity_number")?,
        customer_name: index("customer_name")?,
        currency: index("currency")?,
        isc: index("isc")?,
        exports: index("export_value")?,
        igv: index("igv")?,
        taxable_base: index("taxable_base")?,
        other_taxes: index("other_taxes")?,
        exempt: index("exempt")?,
        unaffected: index("unaffected")?,
        total: index("total_amount")?,
        state: index("state")?,
        reference_date: index("reference_date")?,
        reference_type: index("reference_type")?,
        reference_series: index("reference_series")?,
        reference_number: index("reference_number")?,
    };
    let mut details = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.get(col.currency) != Some(selection.currency) {
            continue;
        }
        let amount =
            |column: usize| parse_amount(record.get(column).unwrap_or_default(), "sales addition");
        details.push(Detail {
            source: "addition".to_owned(),
            state: record.get(col.state).unwrap_or_default().to_owned(),
            document_date: record.get(col.document_date).unwrap_or_default().to_owned(),
            voucher_date: String::new(),
            subjournal: record
                .get(col.voucher_subjournal)
                .unwrap_or_default()
                .to_owned(),
            voucher: record.get(col.voucher).unwrap_or_default().to_owned(),
            sequence_type: record.get(col.sequence_type).unwrap_or_default().to_owned(),
            sequence: record.get(col.sequence).unwrap_or_default().to_owned(),
            register_column: String::new(),
            document_type: record.get(col.document_type).unwrap_or_default().to_owned(),
            series: record.get(col.series).unwrap_or_default().to_owned(),
            document_number: record
                .get(col.document_number)
                .unwrap_or_default()
                .to_owned(),
            document_number_end: record
                .get(col.document_number_end)
                .unwrap_or_default()
                .to_owned(),
            identity_type: record.get(col.identity_type).unwrap_or_default().to_owned(),
            identity_number: record
                .get(col.identity_number)
                .unwrap_or_default()
                .to_owned(),
            customer_name: record.get(col.customer_name).unwrap_or_default().to_owned(),
            transaction_currency: selection.currency.to_owned(),
            rectified_period: record
                .get(col.rectified_period)
                .unwrap_or_default()
                .to_owned(),
            reference_date: record
                .get(col.reference_date)
                .unwrap_or_default()
                .to_owned(),
            reference_type: record
                .get(col.reference_type)
                .unwrap_or_default()
                .to_owned(),
            reference_series: record
                .get(col.reference_series)
                .unwrap_or_default()
                .to_owned(),
            reference_number: record
                .get(col.reference_number)
                .unwrap_or_default()
                .to_owned(),
            amounts: Amounts {
                taxable_base: Some(amount(col.taxable_base)?),
                recalculated_base: None,
                exports: Some(amount(col.exports)?),
                exempt: Some(amount(col.exempt)?),
                unaffected: Some(amount(col.unaffected)?),
                igv: Some(amount(col.igv)?),
                recalculated_igv: None,
                isc: Some(amount(col.isc)?),
                other_taxes: Some(amount(col.other_taxes)?),
                discount: None,
                icbper: None,
                total: Some(amount(col.total)?),
            },
        });
    }
    Ok(details)
}

struct AdditionsColumns {
    voucher_subjournal: usize,
    voucher: usize,
    sequence_type: usize,
    sequence: usize,
    document_type: usize,
    series: usize,
    document_number: usize,
    document_number_end: usize,
    document_date: usize,
    rectified_period: usize,
    identity_type: usize,
    identity_number: usize,
    customer_name: usize,
    currency: usize,
    isc: usize,
    exports: usize,
    igv: usize,
    taxable_base: usize,
    other_taxes: usize,
    exempt: usize,
    unaffected: usize,
    total: usize,
    state: usize,
    reference_date: usize,
    reference_type: usize,
    reference_series: usize,
    reference_number: usize,
}

fn sort_key(detail: &Detail, order: &str) -> Vec<String> {
    match order {
        "1" => vec![
            detail.document_type.clone(),
            detail.series.clone(),
            detail.document_number.clone(),
            detail.document_date.clone(),
        ],
        "2" => vec![
            detail.document_date.clone(),
            detail.document_type.clone(),
            detail.series.clone(),
            detail.document_number.clone(),
        ],
        "4" => vec![
            detail.identity_type.clone(),
            detail.identity_number.clone(),
            detail.document_type.clone(),
            detail.series.clone(),
            detail.document_number.clone(),
        ],
        "5" => vec![
            detail.subjournal.chars().take(2).collect(),
            detail.document_date.clone(),
            detail.document_type.clone(),
            detail.series.clone(),
            detail.document_number.clone(),
        ],
        _ => unreachable!("order was validated"),
    }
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

fn detail_row(selection: &Selection<'_>, detail: &Detail) -> Vec<String> {
    let mut row = base_row(selection, "detail", &detail.source, "");
    row[12] = detail.state.clone();
    row[13] = detail.document_date.clone();
    row[14] = detail.voucher_date.clone();
    row[15] = detail.subjournal.clone();
    row[16] = detail.voucher.clone();
    row[17] = detail.sequence_type.clone();
    row[18] = detail.sequence.clone();
    row[19] = detail.register_column.clone();
    row[20] = detail.document_type.clone();
    row[21] = detail.series.clone();
    row[22] = detail.document_number.clone();
    row[23] = detail.document_number_end.clone();
    row[24] = detail.identity_type.clone();
    row[25] = detail.identity_number.clone();
    row[26] = detail.customer_name.clone();
    row[27] = detail.transaction_currency.clone();
    set_amounts(&mut row, detail.amounts);
    row[40] = detail.rectified_period.clone();
    row[41] = detail.reference_date.clone();
    row[42] = detail.reference_type.clone();
    row[43] = detail.reference_series.clone();
    row[44] = detail.reference_number.clone();
    row
}

fn total_row(
    selection: &Selection<'_>,
    kind: &str,
    label: &str,
    source: &str,
    document_date: &str,
    subjournal: &str,
    amounts: Option<Amounts>,
) -> Vec<String> {
    let mut row = base_row(selection, kind, source, label);
    row[13] = document_date.to_owned();
    row[15] = subjournal.to_owned();
    if let Some(amounts) = amounts {
        set_amounts(&mut row, amounts);
    }
    row
}

fn base_row(selection: &Selection<'_>, kind: &str, source: &str, label: &str) -> Vec<String> {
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
    row[10] = source.to_owned();
    row[11] = label.to_owned();
    row
}

fn set_amounts(row: &mut [String], amounts: Amounts) {
    for (index, value) in amounts.fields().into_iter().enumerate() {
        row[28 + index] = value;
    }
}

fn parse_amount(value: &str, source: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| format!("invalid {source} amount: {error}").into())
}

fn display_amount(value: Option<i128>) -> String {
    value.map(money).unwrap_or_default()
}

fn add_known(
    left: Option<i128>,
    right: Option<i128>,
    label: &str,
) -> Result<Option<i128>, Box<dyn Error>> {
    match (left, right) {
        (Some(left), Some(right)) => left
            .checked_add(right)
            .map(Some)
            .ok_or_else(|| format!("sales {label} total overflow").into()),
        _ => Ok(None),
    }
}
