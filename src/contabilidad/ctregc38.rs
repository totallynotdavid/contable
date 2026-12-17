use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, comprobantes, ctregc23, plan_de_cuentas},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const OUTPUT_COLUMNS: [&str; 25] = [
    "record_type",
    "parity",
    "month",
    "selected_currency",
    "area_from",
    "area_to",
    "area",
    "area_name",
    "voucher_date",
    "document_date",
    "document_type",
    "document_number",
    "provider_ruc",
    "provider_name",
    "subjournal",
    "voucher",
    "account",
    "side",
    "area_amount",
    "document_igv_amount",
    "voucher_exchange_rate",
    "source_row",
    "area_debit_total",
    "area_credit_total",
    "notes",
];

struct Selection<'a> {
    month: &'a str,
    currency: &'a str,
    area_from: &'a str,
    area_to: &'a str,
}

struct JournalColumns {
    date: usize,
    subjournal: usize,
    voucher: usize,
    currency: usize,
    account: usize,
    side: usize,
    amount: usize,
    area: usize,
    provider_ruc: usize,
    provider_name: usize,
    document_type: usize,
    document_number: usize,
    igv_amount: usize,
    document_date: Option<usize>,
    exchange_rate: Option<usize>,
}

struct Detail {
    area: String,
    area_name: String,
    voucher_date: String,
    document_date: String,
    document_type: String,
    document_number: String,
    provider_ruc: String,
    provider_name: String,
    subjournal: String,
    voucher: String,
    account: String,
    side: String,
    amount: i128,
    document_igv_amount: String,
    exchange_rate: String,
    source_row: String,
}

struct ReportData {
    details: Vec<Detail>,
    totals: BTreeMap<String, (i128, i128)>,
}

impl JournalColumns {
    fn new(headers: &csv::StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            date: column(headers, "date")?,
            subjournal: column(headers, "subjournal")?,
            voucher: column(headers, "voucher")?,
            currency: column(headers, "currency")?,
            account: column(headers, "account")?,
            side: column(headers, "side")?,
            amount: column(headers, "amount")?,
            area: column(headers, "area")?,
            provider_ruc: column(headers, "purchase_ruc")?,
            provider_name: column(headers, "purchase_provider_name")?,
            document_type: column(headers, "purchase_document_type")?,
            document_number: column(headers, "purchase_document_number")?,
            igv_amount: column(headers, "purchase_igv_amount")?,
            document_date: headers
                .iter()
                .position(|name| name == "purchase_document_date"),
            exchange_rate: headers
                .iter()
                .position(|name| name == "voucher_exchange_rate"),
        })
    }
}

pub fn emitir(
    journal_path: &Path,
    accounts_path: &Path,
    areas_path: &Path,
    month: &str,
    currency: &str,
    area_from: &str,
    area_to: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let area_names = areas::load(&fs::read(areas_path)?)?;
    if !area_names.contains_key(area_from) || !area_names.contains_key(area_to) {
        return Err("both area endpoints must exist in the area catalog".into());
    }
    if area_from > area_to {
        return Err("area_from must not be greater than area_to".into());
    }

    let selection = Selection {
        month,
        currency,
        area_from,
        area_to,
    };
    let data = read_report(journal_path, &account_settings, &area_names, &selection)?;
    write_report(&data, &area_names, &selection, out)
}

fn read_report(
    journal_path: &Path,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    area_names: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<ReportData, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let mut unique = HashSet::new();
    if headers
        .iter()
        .any(|name| name.is_empty() || !unique.insert(name))
    {
        return Err("journal headers must be nonempty and unique".into());
    }
    let columns = JournalColumns::new(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut details = Vec::new();
    let mut totals = BTreeMap::<String, (i128, i128)>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number} has a different number of columns than its header"
            )
            .into());
        }
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let Some(detail) = read_detail(
            &row,
            row_number,
            &columns,
            account_settings,
            area_names,
            selection,
        )?
        else {
            continue;
        };
        add_to_total(&mut totals, &detail)?;
        details.push(detail);
    }

    details.sort_by(|left, right| {
        (
            &left.area,
            &left.voucher_date,
            &left.subjournal,
            &left.voucher,
            &left.account,
        )
            .cmp(&(
                &right.area,
                &right.voucher_date,
                &right.subjournal,
                &right.voucher,
                &right.account,
            ))
    });
    Ok(ReportData { details, totals })
}

fn read_detail(
    row: &csv::StringRecord,
    row_number: usize,
    columns: &JournalColumns,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    area_names: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<Option<Detail>, Box<dyn Error>> {
    let value = |index| row.get(index).unwrap_or_default();
    let date = value(columns.date);
    if value(columns.document_type).is_empty()
        || date.get(..7) != Some(selection.month)
        || value(columns.currency) != selection.currency
    {
        return Ok(None);
    }

    let account_code = value(columns.account);
    let account = account_settings
        .get(account_code)
        .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
    if account.requires_area != "S"
        || !matches!(
            account.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::G
        )
    {
        return Ok(None);
    }

    let area = value(columns.area);
    if area.is_empty() {
        return Err(
            format!("row {row_number}: purchase account {account_code} requires an area").into(),
        );
    }
    let area_name = area_names
        .get(area)
        .ok_or_else(|| format!("row {row_number}: unknown area {area}"))?;
    if area < selection.area_from || area > selection.area_to {
        return Ok(None);
    }
    if !comprobantes::valid_date(date) {
        return Err(format!("row {row_number}: invalid voucher date").into());
    }

    let document_type = value(columns.document_type);
    let document_number = value(columns.document_number);
    if document_number.is_empty() {
        return Err(format!("row {row_number}: purchase document number is required").into());
    }
    let side = value(columns.side);
    if !matches!(side, "D" | "H") {
        return Err(format!("row {row_number}: side must be D or H").into());
    }
    let amount = cents(value(columns.amount))
        .map_err(|error| format!("row {row_number}: amount: {error}"))?;
    let document_igv = value(columns.igv_amount);
    let document_igv_amount = if document_igv.is_empty() {
        String::new()
    } else {
        money(
            cents(document_igv)
                .map_err(|error| format!("row {row_number}: purchase_igv_amount: {error}"))?,
        )
    };
    let document_date = columns
        .document_date
        .map(|index| row[index].to_owned())
        .unwrap_or_default();
    if !document_date.is_empty() && !comprobantes::valid_date(&document_date) {
        return Err(format!("row {row_number}: invalid purchase document date").into());
    }

    Ok(Some(Detail {
        area: area.to_owned(),
        area_name: area_name.to_owned(),
        voucher_date: date.to_owned(),
        document_date,
        document_type: document_type.to_owned(),
        document_number: document_number.to_owned(),
        provider_ruc: value(columns.provider_ruc).to_owned(),
        provider_name: value(columns.provider_name).to_owned(),
        subjournal: value(columns.subjournal).to_owned(),
        voucher: value(columns.voucher).to_owned(),
        account: account_code.to_owned(),
        side: side.to_owned(),
        amount,
        document_igv_amount,
        exchange_rate: columns
            .exchange_rate
            .map(|index| row[index].to_owned())
            .unwrap_or_default(),
        source_row: row_number.to_string(),
    }))
}

fn add_to_total(
    totals: &mut BTreeMap<String, (i128, i128)>,
    detail: &Detail,
) -> Result<(), Box<dyn Error>> {
    let total = totals.entry(detail.area.clone()).or_default();
    let amount = if detail.side == "D" {
        &mut total.0
    } else {
        &mut total.1
    };
    *amount = amount
        .checked_add(detail.amount)
        .ok_or_else(|| format!("area {} total overflow", detail.area))?;
    Ok(())
}

fn write_report(
    report: &ReportData,
    area_names: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_COLUMNS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.month,
        selection.currency,
        selection.area_from,
        selection.area_to,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "IGV is document-level and is not apportioned to an area.",
    ])?;

    for detail in &report.details {
        writer.write_record([
            "detail".to_owned(),
            "partial".to_owned(),
            selection.month.to_owned(),
            selection.currency.to_owned(),
            selection.area_from.to_owned(),
            selection.area_to.to_owned(),
            detail.area.clone(),
            detail.area_name.clone(),
            detail.voucher_date.clone(),
            detail.document_date.clone(),
            detail.document_type.clone(),
            detail.document_number.clone(),
            detail.provider_ruc.clone(),
            detail.provider_name.clone(),
            detail.subjournal.clone(),
            detail.voucher.clone(),
            detail.account.clone(),
            detail.side.clone(),
            money(detail.amount),
            detail.document_igv_amount.clone(),
            detail.exchange_rate.clone(),
            detail.source_row.clone(),
            String::new(),
            String::new(),
            String::new(),
        ])?;
    }
    for (area, (debit, credit)) in &report.totals {
        writer.write_record([
            "area_total".to_owned(),
            "partial".to_owned(),
            selection.month.to_owned(),
            selection.currency.to_owned(),
            selection.area_from.to_owned(),
            selection.area_to.to_owned(),
            area.clone(),
            area_names[area].clone(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            money(*debit),
            money(*credit),
            "Totals preserve debit and credit separately; legacy IGV allocation remains unknown."
                .to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
