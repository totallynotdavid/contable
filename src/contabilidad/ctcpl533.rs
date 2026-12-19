use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, ctcpl530, ctpbis01, ctple, ctregc22},
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const LEGACY_METADATA_COLUMNS: [&str; 12] = [
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "currency",
    "entry_number",
    "base_field",
    "state",
    "exchange_rate",
    "payment_method_indicator",
];
const DUA_METADATA_COLUMNS: [&str; 13] = [
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "currency",
    "entry_number",
    "base_field",
    "state",
    "exchange_rate",
    "payment_method_indicator",
    "dua_year",
];
const METADATA_COLUMNS: [&str; 18] = [
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "currency",
    "entry_number",
    "base_field",
    "state",
    "exchange_rate",
    "payment_method_indicator",
    "dua_year",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_customs_office",
    "reference_number",
];
const CLASSIFIED_METADATA_COLUMNS: [&str; 19] = [
    "voucher_date",
    "subjournal",
    "voucher",
    "provider",
    "document_type",
    "document_number",
    "currency",
    "entry_number",
    "base_field",
    "state",
    "exchange_rate",
    "payment_method_indicator",
    "dua_year",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_customs_office",
    "reference_number",
    "goods_service_type",
];

pub(crate) const PLE_COLUMNS: [&str; 42] = [
    "period",
    "cuo",
    "entry_number",
    "document_date",
    "due_date",
    "document_type",
    "series",
    "dua_year",
    "document_number",
    "document_number_end",
    "identity_type",
    "identity_number",
    "supplier_name",
    "taxable_base_1",
    "igv_1",
    "taxable_base_2",
    "igv_2",
    "taxable_base_3",
    "igv_3",
    "unaffected_amount",
    "isc",
    "icbper",
    "other_taxes",
    "total_amount",
    "currency",
    "exchange_rate",
    "reference_date",
    "reference_type",
    "reference_series",
    "reference_customs_office",
    "reference_number",
    "detraction_date",
    "detraction_number",
    "retention_indicator",
    "goods_service_type",
    "contract_project",
    "exchange_rate_error",
    "unlocated_supplier_error",
    "igv_exemption_renunciation_error",
    "dni_ruc_error",
    "payment_method_indicator",
    "state",
];

type PurchaseKey = (String, String, String, String, String, String, String);
type GoodsServiceKey = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);
pub(crate) type PLERecord = Vec<String>;

struct Metadata {
    entry_number: String,
    base_field: usize,
    state: String,
    exchange_rate: String,
    payment_method_indicator: String,
    dua_year: String,
    reference_date: String,
    reference_type: String,
    reference_series: String,
    reference_customs_office: String,
    reference_number: String,
    goods_service_type: String,
}

pub fn emitir(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        company_ruc,
        output_dir,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn emitir_con_cuentas(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    journal: &Path,
    accounts: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        company_ruc,
        output_dir,
        Some((journal, accounts)),
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn emitir_interno(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    company_ruc: &str,
    output_dir: &Path,
    account_defaults: Option<(&Path, &Path)>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if company_ruc.len() != 11 || !company_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("company RUC must contain 11 digits".into());
    }
    if !output_dir.is_dir() {
        return Err("output directory does not exist".into());
    }

    let records = match account_defaults {
        Some((journal, accounts)) => build_records_con_cuentas(
            purchase_register,
            additions,
            voucher_map,
            metadata_path,
            month,
            currency,
            false,
            true,
            journal,
            accounts,
        )?,
        None => build_records(
            purchase_register,
            additions,
            voucher_map,
            metadata_path,
            month,
            currency,
            false,
            true,
        )?,
    };
    let text = ple_text(&records)?;
    let review = review_csv(&records)?;
    let period = month.replace('-', "");
    let information = if records.is_empty() { "0" } else { "1" };
    let stem = format!("LE{company_ruc}{period}00080100001{information}11");
    let text_path = output_dir.join(format!("{stem}.TXT"));
    let review_path = output_dir.join(format!("{stem}-review.csv"));
    write_output_pair(&text_path, &text, &review_path, &review)?;
    writeln!(out, "{}", text_path.display())?;
    writeln!(out, "{}", review_path.display())?;
    Ok(())
}

pub(crate) fn build_records(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    require_separate_other_tax_fields: bool,
    require_dua_year: bool,
) -> Result<Vec<PLERecord>, Box<dyn Error>> {
    build_records_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        require_separate_other_tax_fields,
        require_dua_year,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_records_con_cuentas(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    require_separate_other_tax_fields: bool,
    require_dua_year: bool,
    journal: &Path,
    accounts: &Path,
) -> Result<Vec<PLERecord>, Box<dyn Error>> {
    build_records_interno(
        purchase_register,
        additions,
        voucher_map,
        metadata_path,
        month,
        currency,
        require_separate_other_tax_fields,
        require_dua_year,
        Some((journal, accounts)),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_records_interno(
    purchase_register: &Path,
    additions: &Path,
    voucher_map: &Path,
    metadata_path: &Path,
    month: &str,
    currency: &str,
    require_separate_other_tax_fields: bool,
    require_dua_year: bool,
    account_defaults: Option<(&Path, &Path)>,
) -> Result<Vec<PLERecord>, Box<dyn Error>> {
    validar_periodo(month)?;
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let references = ctple::load_voucher_references(&fs::read(voucher_map)?)?;
    let mut metadata = leer_metadata(metadata_path, month, currency)?;
    let archive = ctregc22::leer(purchase_register)?;
    let goods_services_defaults = account_defaults
        .map(|(journal, accounts)| {
            derive_goods_services_defaults(journal, accounts, &archive.rows, month, currency)
        })
        .transpose()?;
    let mut records = Vec::new();

    for (index, row) in archive.rows.iter().enumerate() {
        if row[ctregc22::MONTH] != month || row[ctregc22::CURRENCY] != currency {
            continue;
        }
        let row_number = index + 2;
        if require_separate_other_tax_fields && !archive.has_separate_other_tax_fields {
            let combined = parse_amount(&row[ctregc22::OTHER_TAXES_AMOUNT], "other taxes")?;
            if combined != 0 {
                return Err(format!(
                    "purchase archive row {row_number} has combined ICBPER/other-tax amounts; regenerate it with the current CTREGC27 schema before PLE 8.3"
                )
                .into());
            }
        }
        let key = purchase_key(row);
        let mut detail = metadata.remove(&key).ok_or_else(|| {
            format!("purchase archive row {row_number} has no matching PLE metadata row")
        })?;
        if matches!(detail.goods_service_type.as_str(), "" | "-")
            && let Some(defaults) = &goods_services_defaults
        {
            let classification_key = goods_service_key(row);
            let types = defaults.get(&classification_key).ok_or_else(|| {
                format!(
                    "purchase archive row {row_number} has no configured posting-account goods/services type; configure CTPBIS01 or supply goods_service_type"
                )
            })?;
            if types.len() != 1 {
                return Err(format!(
                    "purchase archive row {row_number} has conflicting posting-account goods/services types {}; supply goods_service_type explicitly",
                    types.iter().cloned().collect::<Vec<_>>().join(",")
                )
                .into());
            }
            detail.goods_service_type = types.iter().next().expect("one type was checked").clone();
        }
        let reference = references
            .get(&(
                row[ctregc22::SUBJOURNAL].clone(),
                row[ctregc22::VOUCHER].clone(),
            ))
            .ok_or_else(|| {
                format!(
                    "purchase archive row {row_number} has no CUO mapping for {}/{}",
                    row[ctregc22::SUBJOURNAL],
                    row[ctregc22::VOUCHER]
                )
            })?;
        records.push(record_from_archive(
            row,
            &detail,
            reference,
            month,
            currency,
            row_number,
            archive.has_separate_other_tax_fields,
            require_dua_year,
        )?);
    }

    if let Some((key, _)) = metadata.into_iter().next() {
        return Err(format!(
            "PLE metadata row does not match a selected purchase: {}/{}/{} {} {} {} {}",
            key.0, key.1, key.2, key.3, key.4, key.5, key.6
        )
        .into());
    }

    records.extend(records_from_additions(
        additions,
        &references,
        month,
        currency,
        require_dua_year,
    )?);

    validar_claves_unicas(&records)?;
    Ok(records)
}

fn leer_metadata(
    path: &Path,
    month: &str,
    currency: &str,
) -> Result<HashMap<PurchaseKey, Metadata>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let has_classification = headers.iter().eq(CLASSIFIED_METADATA_COLUMNS);
    let has_references = headers.iter().eq(METADATA_COLUMNS) || has_classification;
    let has_dua_year = headers.iter().eq(DUA_METADATA_COLUMNS) || has_references;
    if !has_dua_year && !headers.iter().eq(LEGACY_METADATA_COLUMNS) {
        return Err(format!(
            "PLE metadata columns must be {}",
            METADATA_COLUMNS.join(",")
        )
        .into());
    };
    let column_count = headers.len();
    let mut rows = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != column_count {
            return Err(format!(
                "PLE metadata row {} has the wrong number of fields",
                index + 2
            )
            .into());
        }
        if !comprobantes::valid_date(&record[0]) {
            return Err(
                format!("PLE metadata row {} has an invalid voucher date", index + 2).into(),
            );
        }
        if !matches!(record[6].as_ref(), "MN" | "US") {
            return Err(format!("PLE metadata row {} currency must be MN or US", index + 2).into());
        }
        if !record[0].starts_with(&format!("{month}-")) || record.get(6) != Some(currency) {
            continue;
        }
        let base_field = match record[8].as_ref() {
            "14" => 13,
            "16" => 15,
            "18" => 17,
            _ => {
                return Err(format!(
                    "PLE metadata row {} base_field must be 14, 16, or 18",
                    index + 2
                )
                .into());
            }
        };
        if !matches!(record[9].as_ref(), "0" | "1" | "6" | "7") {
            return Err(
                format!("PLE metadata row {} state must be 0, 1, 6, or 7", index + 2).into(),
            );
        }
        let exchange_rate = optional_rate(&record[10], index + 2)?;
        if !matches!(record[11].as_ref(), "" | "-" | "1") {
            return Err(format!(
                "PLE metadata row {} payment_method_indicator must be blank or 1",
                index + 2
            )
            .into());
        }
        let key = (
            record[0].to_owned(),
            record[1].to_owned(),
            record[2].to_owned(),
            record[3].to_owned(),
            record[4].to_owned(),
            record[5].to_owned(),
            record[6].to_owned(),
        );
        let value = Metadata {
            entry_number: record[7].to_owned(),
            base_field,
            state: record[9].to_owned(),
            exchange_rate,
            payment_method_indicator: if record.get(11) == Some("-") {
                String::new()
            } else {
                record[11].to_owned()
            },
            dua_year: if has_dua_year {
                record[12].to_owned()
            } else {
                String::new()
            },
            reference_date: if has_references {
                record[13].to_owned()
            } else {
                String::new()
            },
            reference_type: if has_references {
                record[14].to_owned()
            } else {
                String::new()
            },
            reference_series: if has_references {
                record[15].to_owned()
            } else {
                String::new()
            },
            reference_customs_office: if has_references {
                record[16].to_owned()
            } else {
                String::new()
            },
            reference_number: if has_references {
                record[17].to_owned()
            } else {
                String::new()
            },
            goods_service_type: if has_classification {
                record[18].to_owned()
            } else {
                String::new()
            },
        };
        if !matches!(
            value.goods_service_type.as_str(),
            "" | "-" | "1" | "2" | "3" | "4" | "5"
        ) {
            return Err(format!(
                "PLE metadata row {} goods_service_type must be blank or 1 through 5",
                index + 2
            )
            .into());
        }
        if rows.insert(key, value).is_some() {
            return Err(format!("PLE metadata row {} duplicates a purchase key", index + 2).into());
        }
    }
    Ok(rows)
}

fn record_from_archive(
    row: &[String],
    metadata: &Metadata,
    reference: &ctple::VoucherReference,
    month: &str,
    currency: &str,
    row_number: usize,
    has_separate_other_tax_fields: bool,
    require_dua_year: bool,
) -> Result<PLERecord, Box<dyn Error>> {
    let fail = |error: Box<dyn Error>| -> Box<dyn Error> {
        format!("purchase archive row {row_number}: {error}").into()
    };
    if row[0] != "purchase" {
        return Err(fail("record is not a purchase".into()));
    }
    let doc_type = &row[ctregc22::DOCUMENT_TYPE];
    validar_tipo_documento(doc_type).map_err(|error| fail(error.into()))?;
    if !matches!(doc_type.as_str(), "50" | "52") && !metadata.dua_year.is_empty() {
        return Err(fail(
            "dua_year is only valid for DUA or DSI documents".into(),
        ));
    }
    let document_date = &row[ctregc22::DOCUMENT_DATE];
    if !comprobantes::valid_date(document_date) || document_date > &format!("{month}-31") {
        return Err(fail(
            "document date is invalid or later than the reporting month".into(),
        ));
    }
    validate_period_state(document_date, month, &metadata.state)
        .map_err(|error| fail(error.into()))?;
    let due_date = optional_date(&row[ctregc22::DUE_DATE]).map_err(|error| fail(error.into()))?;
    validate_due_date(doc_type, due_date.as_deref(), month).map_err(|error| fail(error.into()))?;
    let (series, document_number) = split_document_number(&row[ctregc22::DOCUMENT_NUMBER])
        .map_err(|error| fail(error.into()))?;
    let ruc = &row[ctregc22::RUC];
    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(fail(
            "only suppliers identified by an 11-digit RUC are supported".into(),
        ));
    }
    if row[ctregc22::PROVIDER_NAME].trim().is_empty() {
        return Err(fail("supplier name is required".into()));
    }
    if !reference.cuo.is_empty() && reference.cuo.contains('&') {
        return Err(fail("CUO cannot contain '&'".into()));
    }
    let taxable = parse_amount(&row[ctregc22::TAXABLE_BASE], "taxable base").map_err(fail)?;
    let igv = parse_amount(&row[ctregc22::IGV_AMOUNT], "IGV").map_err(fail)?;
    let unaffected =
        parse_amount(&row[ctregc22::UNAFFECTED_BASE], "unaffected base").map_err(fail)?;
    let isc = parse_amount(&row[ctregc22::ISC_AMOUNT], "ISC").map_err(fail)?;
    let perception = parse_amount(&row[ctregc22::PERCEPTION_AMOUNT], "perception").map_err(fail)?;
    let other_taxes =
        parse_amount(&row[ctregc22::OTHER_TAXES_AMOUNT], "other taxes").map_err(fail)?;
    let (icbper, other_tax) = if has_separate_other_tax_fields {
        (
            parse_amount(&row[ctregc22::ICBPER_AMOUNT], "ICBPER").map_err(fail)?,
            parse_amount(&row[ctregc22::OTHER_TAX_AMOUNT], "other tax").map_err(fail)?,
        )
    } else {
        (0, other_taxes)
    };
    let total = parse_amount(&row[ctregc22::TOTAL_AMOUNT], "total").map_err(fail)?;
    if perception != 0 {
        return Err(fail(
            "perception has no verified PLE 8.1 field mapping".into(),
        ));
    }
    if other_taxes
        != icbper
            .checked_add(other_tax)
            .ok_or_else(|| fail("other tax overflow".into()))?
    {
        return Err(fail(
            "purchase archive other-tax total does not match its separate ICBPER and other-tax amounts".into(),
        ));
    }
    let expected = taxable
        .checked_add(igv)
        .and_then(|value| value.checked_add(unaffected))
        .and_then(|value| value.checked_add(isc))
        .and_then(|value| value.checked_add(icbper))
        .and_then(|value| value.checked_add(other_tax))
        .ok_or_else(|| fail("purchase total overflow".into()))?;
    if total != expected {
        return Err(fail(
            "stored total does not equal the supported base and tax fields".into(),
        ));
    }
    let exchange_rate = if currency == "US" {
        if metadata.exchange_rate.is_empty() {
            return Err(fail(
                "US purchases require an explicit PLE exchange rate".into(),
            ));
        }
        metadata.exchange_rate.clone()
    } else {
        metadata.exchange_rate.clone()
    };
    let mut record = vec![String::new(); PLE_COLUMNS.len()];
    record[0] = format!("{}00", month.replace('-', ""));
    record[1] = reference.cuo.clone();
    record[2] = metadata.entry_number.clone();
    record[3] = ddmmyyyy(document_date).map_err(fail)?;
    record[4] = due_date
        .map(|date| ddmmyyyy(&date))
        .transpose()
        .map_err(fail)?
        .unwrap_or_default();
    record[5] = doc_type.clone();
    record[6] = series;
    record[7] = metadata.dua_year.clone();
    record[8] = document_number;
    record[10] = "6".into();
    record[11] = ruc.clone();
    record[12] = row[ctregc22::PROVIDER_NAME].clone();
    record[metadata.base_field] = money(taxable);
    record[metadata.base_field + 1] = money(igv);
    record[19] = money(unaffected);
    record[20] = money(isc);
    record[21] = money(icbper);
    record[22] = money(other_tax);
    record[23] = money(total);
    record[24] = currency_code(currency).into();
    record[25] = exchange_rate;
    record[26] = optional_ddmmyyyy(&metadata.reference_date).map_err(fail)?;
    record[27] = optional_field(&metadata.reference_type);
    record[28] = optional_field(&metadata.reference_series);
    record[29] = optional_field(&metadata.reference_customs_office);
    record[30] = optional_field(&metadata.reference_number);
    record[31] = optional_ddmmyyyy(&row[ctregc22::DEDUCTION_DATE]).map_err(fail)?;
    record[32] = optional_field(&row[ctregc22::DEDUCTION_NUMBER]);
    record[34] = optional_field(&metadata.goods_service_type);
    record[40] = metadata.payment_method_indicator.clone();
    record[41] = metadata.state.clone();
    validate_record_with_dua_year(&record, require_dua_year).map_err(fail)?;
    Ok(record)
}

fn records_from_additions(
    path: &Path,
    references: &BTreeMap<(String, String), ctple::VoucherReference>,
    month: &str,
    currency: &str,
    require_dua_year: bool,
) -> Result<Vec<PLERecord>, Box<dyn Error>> {
    let mut csv_bytes = Vec::new();
    ctcpl530::listar(path, None, &mut csv_bytes)?;
    let mut reader = csv::Reader::from_reader(csv_bytes.as_slice());
    let headers = reader.headers()?.clone();
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        headers
            .iter()
            .position(|value| value == name)
            .ok_or_else(|| format!("purchase additions are missing {name}").into())
    };
    let declaration_period = index("declaration_period")?;
    let rectified_period = index("rectified_period")?;
    let original_subjournal = index("original_subjournal")?;
    let original_voucher = index("original_voucher")?;
    let sequence_type = index("sequence_type")?;
    let sequence = index("sequence")?;
    let mut output = Vec::new();
    let document_date_limit = format!("{month}-31");
    for (offset, result) in reader.records().enumerate() {
        let row = result?;
        let row_number = offset + 2;
        if row.get(declaration_period) != Some(month) || row.get(16) != Some(currency) {
            continue;
        }
        let get = |name: &str| -> Result<&str, Box<dyn Error>> { Ok(&row[index(name)?]) };
        let subjournal = &row[original_subjournal];
        let voucher = &row[original_voucher];
        let reference = references
            .get(&(subjournal.to_owned(), voucher.to_owned()))
            .ok_or_else(|| {
                format!(
                    "purchase additions row {row_number} has no CUO mapping for {subjournal}/{voucher}"
                )
            })?;
        let doc_type = get("document_type")?;
        validar_tipo_documento(doc_type)
            .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
        let document_date = get("document_date")?;
        let rectified_month = row
            .get(rectified_period)
            .ok_or("purchase addition has no rectified period")?;
        if !comprobantes::valid_date(document_date)
            || document_date > document_date_limit.as_str()
            || get("document_date")?.get(..7) > Some(month)
            || get("document_date")?.get(..7) > Some(rectified_month)
        {
            return Err(format!(
                "purchase additions row {row_number} has an invalid or future document date"
            )
            .into());
        }
        validate_due_date(
            doc_type,
            optional_date(get("due_date")?)?.as_deref(),
            rectified_month,
        )
        .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
        let mut record = vec![String::new(); PLE_COLUMNS.len()];
        record[0] = format!("{}00", row[rectified_period].replace('-', ""));
        record[1] = reference.cuo.clone();
        record[2] = format!("{}{}", &row[sequence_type], &row[sequence]);
        record[3] = ddmmyyyy(document_date)?;
        record[4] = optional_ddmmyyyy(get("due_date")?)?;
        record[5] = doc_type.to_owned();
        record[6] = get("series")?.to_owned();
        record[7] = optional_field(get("dua_year")?);
        record[8] = get("document_number")?.to_owned();
        record[10] = get("identity_type")?.to_owned();
        record[11] = get("identity_number")?.to_owned();
        record[12] = get("supplier_name")?.to_owned();
        for (field, source) in [
            (13, "taxable_base_1"),
            (14, "igv_1"),
            (15, "taxable_base_2"),
            (16, "igv_2"),
            (17, "taxable_base_3"),
            (18, "igv_3"),
            (19, "unaffected_amount"),
            (20, "isc"),
            (21, "icbper"),
            (22, "other_taxes"),
            (23, "total_amount"),
        ] {
            let amount = parse_amount(get(source)?, source)
                .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
            record[field] = money(amount);
        }
        let total = sum_amount_fields(&record)
            .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
        if total != cents(&record[23])? {
            return Err(format!(
                "purchase additions row {row_number} total does not equal PLE fields 14 through 23"
            )
            .into());
        }
        record[24] = currency_code(currency).into();
        record[25] = optional_rate(get("exchange_rate")?, row_number)?;
        record[26] = optional_ddmmyyyy(get("reference_date")?)?;
        record[27] = optional_field(get("reference_type")?);
        record[28] = optional_field(get("reference_series")?);
        record[29] = optional_field(get("reference_customs_office")?);
        record[30] = optional_field(get("reference_number")?);
        record[31] = optional_ddmmyyyy(get("detraction_date")?)?;
        record[32] = optional_field(get("detraction_certificate_number")?);
        record[33] = retention_indicator(get("retention")?)?;
        record[34] = optional_field(get("goods_service_type")?);
        record[35] = optional_field(get("contract_project")?);
        record[40] = payment_method_indicator(get("payment_method")?)?;
        record[41] = "9".into();
        validate_reference_requirements(&record)
            .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
        validate_record_with_dua_year(&record, require_dua_year)
            .map_err(|error| format!("purchase additions row {row_number}: {error}"))?;
        output.push(record);
    }
    Ok(output)
}

fn purchase_key(row: &[String]) -> PurchaseKey {
    (
        row[ctregc22::VOUCHER_DATE].clone(),
        row[ctregc22::SUBJOURNAL].clone(),
        row[ctregc22::VOUCHER].clone(),
        row[ctregc22::PROVIDER].clone(),
        row[ctregc22::DOCUMENT_TYPE].clone(),
        row[ctregc22::DOCUMENT_NUMBER].clone(),
        row[ctregc22::CURRENCY].clone(),
    )
}

fn goods_service_key(row: &[String]) -> GoodsServiceKey {
    (
        row[ctregc22::VOUCHER_DATE].clone(),
        row[ctregc22::SUBJOURNAL].clone(),
        row[ctregc22::VOUCHER].clone(),
        row[ctregc22::CURRENCY].clone(),
        row[ctregc22::RUC].clone(),
        row[ctregc22::DOCUMENT_TYPE].clone(),
        row[ctregc22::DOCUMENT_NUMBER].clone(),
        row[ctregc22::DOCUMENT_DATE].clone(),
    )
}

fn derive_goods_services_defaults(
    journal_path: &Path,
    accounts_path: &Path,
    archive_rows: &[Vec<String>],
    month: &str,
    currency: &str,
) -> Result<HashMap<GoodsServiceKey, HashSet<String>>, Box<dyn Error>> {
    let selected_keys = archive_rows
        .iter()
        .filter(|row| row[ctregc22::MONTH] == month && row[ctregc22::CURRENCY] == currency)
        .map(|row| goods_service_key(row))
        .collect::<HashSet<_>>();
    let account_defaults = ctpbis01::load_goods_services_defaults(accounts_path)?;
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let mut unique_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !unique_headers.insert(header))
    {
        return Err("journal has empty or duplicate columns".into());
    }
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let journal_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let ruc = column(&headers, "purchase_ruc")?;
    let document_type = column(&headers, "purchase_document_type")?;
    let document_number = column(&headers, "purchase_document_number")?;
    let document_date = column(&headers, "purchase_document_date")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut defaults: HashMap<GoodsServiceKey, HashSet<String>> = HashMap::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of fields").into());
        }
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let key = (
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
            row[journal_currency].to_owned(),
            row[ruc].to_owned(),
            row[document_type].to_owned(),
            row[document_number].to_owned(),
            row[document_date].to_owned(),
        );
        if !selected_keys.contains(&key) {
            continue;
        }
        let account = row[account].trim();
        if let Some(classification) = account_defaults.get(account) {
            defaults
                .entry(key)
                .or_default()
                .insert(classification.clone());
        }
    }
    Ok(defaults)
}

fn validate_period_state(
    document_date: &str,
    report_month: &str,
    state: &str,
) -> Result<(), String> {
    let document_month = document_date.get(..7).ok_or("invalid document date")?;
    if document_month > report_month {
        return Err("document date is later than the reporting period".into());
    }
    match state {
        "0" | "1" if document_month == report_month => Ok(()),
        "6" if document_month < report_month
            && within_previous_twelve_months(document_month, report_month) =>
        {
            Ok(())
        }
        "7" if document_month < report_month
            && !within_previous_twelve_months(document_month, report_month) =>
        {
            Ok(())
        }
        _ => Err("state does not match the document date and reporting period".into()),
    }
}

fn within_previous_twelve_months(document_month: &str, report_month: &str) -> bool {
    fn serial(month: &str) -> Option<i32> {
        let year = month.get(..4)?.parse::<i32>().ok()?;
        let number = month.get(5..7)?.parse::<i32>().ok()?;
        Some(year * 12 + number)
    }
    match (serial(document_month), serial(report_month)) {
        (Some(document), Some(report)) => report - document <= 12,
        _ => false,
    }
}

fn validate_due_date(
    document_type: &str,
    due_date: Option<&str>,
    month: &str,
) -> Result<(), String> {
    if document_type == "14" && due_date.is_none() {
        return Err("document type 14 requires a due date".into());
    }
    if let Some(date) = due_date {
        if date
            .get(..7)
            .is_none_or(|value| value > next_month(month).as_str())
        {
            return Err(
                "due date must not be later than the month after the reporting period".into(),
            );
        }
    }
    Ok(())
}

fn next_month(month: &str) -> String {
    let year = month[..4].parse::<u32>().unwrap_or_default();
    let number = month[5..7].parse::<u32>().unwrap_or_default();
    if number == 12 {
        format!("{:04}-01", year + 1)
    } else {
        format!("{year:04}-{:02}", number + 1)
    }
}

fn split_document_number(value: &str) -> Result<(String, String), String> {
    let Some((series, number)) = value.split_once('-') else {
        return Err("document number must use the documented SERIES-NUMBER form".into());
    };
    if series.is_empty() || number.is_empty() || number.contains('-') {
        return Err("document number must contain exactly one series separator".into());
    }
    Ok((series.to_owned(), number.to_owned()))
}

fn validar_tipo_documento(value: &str) -> Result<(), String> {
    if value.len() != 2
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || matches!(value, "91" | "97" | "98")
    {
        return Err("document type must be a supported two-digit SUNAT code for format 8.1".into());
    }
    Ok(())
}

fn validate_reference_requirements(record: &[String]) -> Result<(), String> {
    if matches!(record[5].as_str(), "07" | "08" | "87" | "88" | "97" | "98")
        && (record[26].is_empty()
            || record[27].is_empty()
            || record[28].is_empty()
            || record[30].is_empty())
    {
        return Err(
            "credit and debit notes require reference date, type, series, and number".into(),
        );
    }
    if matches!(record[27].as_str(), "50" | "52") && record[29].is_empty() {
        return Err("DUA and DSI references require a customs office code".into());
    }
    Ok(())
}

fn retention_indicator(value: &str) -> Result<String, Box<dyn Error>> {
    match value {
        "" | "-" | "0" => Ok(String::new()),
        "1" => Ok("1".into()),
        _ => Err("retention must be 0, 1, or blank".into()),
    }
}

fn payment_method_indicator(value: &str) -> Result<String, Box<dyn Error>> {
    match value {
        "" | "-" | "0" => Ok(String::new()),
        "1" => Ok("1".into()),
        _ => Err("payment_method must be 0, 1, or blank for PLE 8.1".into()),
    }
}

fn currency_code(currency: &str) -> &'static str {
    match currency {
        "MN" => "PEN",
        "US" => "USD",
        _ => unreachable!("currency is validated before record generation"),
    }
}

fn parse_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| format!("{label}: {error}").into())
    }
}

fn optional_rate(value: &str, row_number: usize) -> Result<String, Box<dyn Error>> {
    if value.trim().is_empty() || value == "-" {
        return Ok(String::new());
    }
    let numeric = value
        .parse::<f64>()
        .map_err(|_| format!("row {row_number} has an invalid exchange rate"))?;
    let (integer, decimal) = value.split_once('.').unwrap_or((value, ""));
    if numeric <= 0.0
        || !numeric.is_finite()
        || integer.is_empty()
        || integer.len() > 1
        || decimal.len() > 3
        || (value.contains('.') && decimal.is_empty())
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        || !decimal.bytes().all(|byte| byte.is_ascii_digit())
        || value.matches('.').count() > 1
    {
        return Err(format!("row {row_number} has an invalid exchange rate").into());
    }
    Ok(value.to_owned())
}

fn optional_date(value: &str) -> Result<Option<String>, String> {
    if value.is_empty() || value == "-" {
        Ok(None)
    } else if comprobantes::valid_date(value) {
        Ok(Some(value.to_owned()))
    } else {
        Err(format!("invalid date {value}"))
    }
}

fn optional_ddmmyyyy(value: &str) -> Result<String, Box<dyn Error>> {
    match optional_date(value).map_err(|error| -> Box<dyn Error> { error.into() })? {
        Some(date) => ddmmyyyy(&date),
        None => Ok(String::new()),
    }
}

fn ddmmyyyy(value: &str) -> Result<String, Box<dyn Error>> {
    if !comprobantes::valid_date(value) {
        return Err(format!("invalid PLE date {value}").into());
    }
    let mut parts = value.split('-');
    let year = parts.next().ok_or("invalid date")?;
    let month = parts.next().ok_or("invalid date")?;
    let day = parts.next().ok_or("invalid date")?;
    Ok(format!("{day}/{month}/{year}"))
}

fn optional_field(value: &str) -> String {
    if value == "-" {
        String::new()
    } else {
        value.to_owned()
    }
}

fn validate_record(record: &[String]) -> Result<(), Box<dyn Error>> {
    validate_record_with_dua_year(record, true)
}

fn validate_record_with_dua_year(
    record: &[String],
    require_dua_year: bool,
) -> Result<(), Box<dyn Error>> {
    if record.len() != PLE_COLUMNS.len() {
        return Err("PLE 8.1 record must contain 42 fields".into());
    }
    validate_reference_requirements(record)?;
    for (index, field) in record.iter().enumerate() {
        if field.contains(['|', '\r', '\n']) {
            return Err(format!("PLE field {} contains a record delimiter", index + 1).into());
        }
        if matches!(index, 1 | 2) && field.contains('&') {
            return Err(format!("PLE field {} cannot contain '&'", index + 1).into());
        }
    }
    if record[0].len() != 8 || !record[0].bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("PLE period must use AAAAMM00 format".into());
    }
    if record[2].len() < 2
        || record[2].len() > 10
        || !matches!(record[2].as_bytes().first(), Some(b'A' | b'M' | b'C'))
    {
        return Err("PLE entry number must be 2 to 10 characters and begin with A, M, or C".into());
    }
    for (index, label) in [
        (1, "CUO"),
        (2, "entry number"),
        (3, "document date"),
        (5, "document type"),
        (8, "document number"),
        (10, "identity type"),
        (11, "identity number"),
        (12, "supplier name"),
        (23, "total amount"),
    ] {
        if record[index].is_empty() {
            return Err(format!("PLE {label} is required").into());
        }
    }
    if !matches!(record[24].as_str(), "PEN" | "USD") {
        return Err("PLE currency must be PEN or USD".into());
    }
    if !matches!(record[10].as_str(), "1" | "2" | "3" | "4" | "6" | "7") {
        return Err("PLE supplier identity type must be a supported Table 2 code".into());
    }
    if record[10] == "6"
        && (record[11].len() != 11 || !record[11].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("RUC supplier identity must contain 11 digits".into());
    }
    if matches!(record[5].as_str(), "50" | "52") {
        if require_dua_year || !record[7].is_empty() {
            if record[7].len() != 4 || !record[7].bytes().all(|byte| byte.is_ascii_digit()) {
                return Err("DUA and DSI documents require a four-digit issue year".into());
            }
            let issue_year = record[7].parse::<u32>()?;
            let period_year = record[0][..4].parse::<u32>()?;
            if issue_year <= 1981 || issue_year > period_year {
                return Err("DUA and DSI issue year is outside the supported period".into());
            }
        }
        if record[6].len() != 3 {
            return Err(
                "DUA and DSI documents require a three-character customs office code".into(),
            );
        }
    }
    if !matches!(record[41].as_str(), "0" | "1" | "6" | "7" | "9") {
        return Err("PLE state must be 0, 1, 6, 7, or 9".into());
    }
    Ok(())
}

fn validar_claves_unicas(records: &[PLERecord]) -> Result<(), Box<dyn Error>> {
    let mut keys = HashSet::new();
    for (index, record) in records.iter().enumerate() {
        let key = (record[0].clone(), record[1].clone(), record[2].clone());
        if !keys.insert(key) {
            return Err(format!(
                "PLE row {} duplicates the period, CUO, and entry-number key",
                index + 1
            )
            .into());
        }
    }
    Ok(())
}

fn sum_amount_fields(record: &[String]) -> Result<i128, Box<dyn Error>> {
    let mut total = 0i128;
    for field in &record[13..23] {
        total = total
            .checked_add(parse_amount(field, "PLE amount")?)
            .ok_or("PLE total overflow")?;
    }
    Ok(total)
}

fn ple_text(records: &[PLERecord]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut output = Vec::new();
    for record in records {
        validate_record(record)?;
        output.extend_from_slice(record.join("|").as_bytes());
        output.extend_from_slice(b"|\r\n");
    }
    Ok(output)
}

fn review_csv(records: &[PLERecord]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(PLE_COLUMNS)?;
    for record in records {
        writer.write_record(record)?;
    }
    Ok(writer.into_inner()?)
}

pub(crate) fn write_output_pair(
    text_path: &Path,
    text: &[u8],
    review_path: &Path,
    review: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut text_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(text_path)?;
    if let Err(error) = text_file.write_all(text) {
        let _ = fs::remove_file(text_path);
        return Err(error.into());
    }
    let mut review_file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(review_path)
    {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_file(text_path);
            return Err(error.into());
        }
    };
    if let Err(error) = review_file.write_all(review) {
        let _ = fs::remove_file(review_path);
        let _ = fs::remove_file(text_path);
        return Err(error.into());
    }
    Ok(())
}

fn validar_periodo(month: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !month
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM month".into());
    }
    Ok(())
}
