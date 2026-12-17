use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{
    anexos, comprobantes, plan_de_cuentas, subdiarios, tablas_generales, tipo_cambio,
    tipos_documento,
};
use crate::vouchers::column;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const RECEIVABLE_ACCOUNTS: [&str; 2] = ["account", "currency"];
const SALES_DOCUMENTS: [&str; 2] = ["document_type", "side"];
const SALES_SUBJOURNALS: [&str; 5] = [
    "subjournal",
    "igv_rate",
    "register_column",
    "pdb_destination",
    "external_sale",
];
const SALES_SETTINGS: [&str; 6] = [
    "igv_account",
    "isc_account",
    "other_non_base_account",
    "discount_account",
    "voided_client",
    "generic_client",
];
const SALES_ACCOUNTS: [&str; 2] = ["account", "sales_type"];
const RATE_HEADERS: [&str; 2] = ["code", "rate"];
const HEADER_FIELDS: [&str; 43] = [
    "date",
    "voucher",
    "receivable_account",
    "subjournal",
    "customer",
    "ruc",
    "customer_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "reference_annex",
    "cost_center",
    "area",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "reference_igv_amount",
    "reference_base_amount",
    "igv_rate_code",
    "igv_amount",
    "isc_rate_code",
    "isc_amount",
    "discount_amount",
    "other_non_base_amount",
    "total_amount",
    "igv_annex",
    "isc_annex",
    "discount_annex",
    "other_annex",
    "payment_method",
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "memo",
    "detail_memo",
    "icbper_account",
    "icbper_amount",
    "icbper_annex",
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];
const OPTIONAL_HEADER_FIELDS: [&str; 7] = [
    "icbper_account",
    "icbper_amount",
    "icbper_annex",
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];
const CONVERSION_HEADER_FIELDS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];
const DETAIL_FIELDS: [&str; 16] = [
    "account",
    "amount",
    "annex",
    "cost_center",
    "area",
    "due_date",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "payment_method",
    "account_tax_rate_type",
    "memo",
];
const OPTIONAL_DETAIL_FIELDS: [&str; 2] = ["account_tax_rate", "account_tax_base"];
const JOURNAL_VOUCHER_FIELDS: [&str; 17] = [
    "annex",
    "cost_center",
    "area",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "payment_method",
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "memo",
    "sequence",
];
const JOURNAL_SALES_FIELDS: [&str; 19] = [
    "sales_ruc",
    "sales_customer_name",
    "sales_document_type",
    "sales_document_number",
    "sales_document_date",
    "sales_due_date",
    "sales_base_amount",
    "sales_discount_amount",
    "sales_isc_amount",
    "sales_igv_amount",
    "sales_other_non_base_amount",
    "sales_total_amount",
    "sales_igv_rate_code",
    "sales_igv_rate",
    "sales_isc_rate_code",
    "sales_isc_rate",
    "sales_tax_base",
    "sales_reference_igv_amount",
    "sales_reference_base_amount",
];
const OPTIONAL_JOURNAL_SALES_FIELDS: [&str; 2] = ["sales_icbper_amount", "sales_icbper_account"];

type Row = HashMap<String, String>;

pub fn preparar_journal(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let mut headers = reader.headers()?.clone();
    unique_headers(&headers, "journal")?;
    let original_len = headers.len();
    for required in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ] {
        column(&headers, required)?;
    }
    for field in JOURNAL_VOUCHER_FIELDS
        .into_iter()
        .chain(JOURNAL_SALES_FIELDS)
        .chain(OPTIONAL_JOURNAL_SALES_FIELDS)
    {
        if !headers.iter().any(|header| header == field) {
            headers.push_field(field);
        }
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for record in reader.records() {
        let record = record?;
        if record.len() != original_len {
            return Err("journal row has a different number of columns than its header".into());
        }
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        row.resize(headers.len(), String::new());
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn generar(
    receivable_accounts_path: &Path,
    documents_path: &Path,
    subjournals_path: &Path,
    settings_path: &Path,
    sales_accounts_path: &Path,
    igv_rates_path: &Path,
    isc_rates_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournal_catalog_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    general_tables_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    generar_con_conversion(
        receivable_accounts_path,
        documents_path,
        subjournals_path,
        settings_path,
        sales_accounts_path,
        igv_rates_path,
        isc_rates_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournal_catalog_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header_path,
        details_path,
        None,
        general_tables_path,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar_con_conversion(
    receivable_accounts_path: &Path,
    documents_path: &Path,
    subjournals_path: &Path,
    settings_path: &Path,
    sales_accounts_path: &Path,
    igv_rates_path: &Path,
    isc_rates_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournal_catalog_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let receivable_accounts = read_catalog(receivable_accounts_path, &RECEIVABLE_ACCOUNTS)?;
    let sales_documents = read_catalog(documents_path, &SALES_DOCUMENTS)?;
    let sales_subjournals = read_catalog(subjournals_path, &SALES_SUBJOURNALS)?;
    let sales_accounts = read_catalog(sales_accounts_path, &SALES_ACCOUNTS)?;
    let igv_rates = read_catalog(igv_rates_path, &RATE_HEADERS)?;
    let isc_rates = read_catalog(isc_rates_path, &RATE_HEADERS)?;
    unique_keys(&receivable_accounts, "receivable accounts")?;
    unique_keys(&sales_documents, "sales document types")?;
    unique_keys(&sales_subjournals, "sales subjournals")?;
    unique_keys(&sales_accounts, "sales accounts")?;
    unique_keys(&igv_rates, "IGV rates")?;
    unique_keys(&isc_rates, "ISC rates")?;
    let settings_rows = read_catalog(settings_path, &SALES_SETTINGS)?;
    if settings_rows.len() != 1 {
        return Err("sales settings must contain exactly one row".into());
    }
    let settings = map_row(&SALES_SETTINGS, settings_rows[0].clone());
    let mut header = read_one(
        header_path,
        &HEADER_FIELDS,
        &OPTIONAL_HEADER_FIELDS,
        "sales header",
    )?;
    let conversion_type = header["conversion_type"].clone();
    let rate_date = header["rate_date"].clone();
    let rate_selection = header["rate_selection"].clone();
    let custom_rate = header["custom_rate"].clone();
    let conversion = comprobantes::conversion::seleccionar(
        &conversion_type,
        &rate_date,
        &rate_selection,
        &custom_rate,
        rates_path,
    )?;
    let details = read_sales_details(details_path)?;
    let general_table_codes = general_tables_path
        .map(fs::read)
        .transpose()?
        .map(|data| tablas_generales::load_code_catalog(&data))
        .transpose()?;
    validate_header_tax_rate_code(&header, general_table_codes.as_ref())?;
    if details.is_empty() {
        return Err("sales details must contain at least one row".into());
    }
    let date = header["date"].clone();
    let voucher = header["voucher"].clone();
    let document_date = header["document_date"].clone();
    if !comprobantes::valid_date(&date)
        || !comprobantes::valid_date(&document_date)
        || voucher.trim().is_empty()
        || header["document_number"].trim().is_empty()
    {
        return Err("sales date, document date, voucher, and document number are required".into());
    }
    for field in ["due_date", "document_reference_2_date"] {
        if !header[field].is_empty() && !comprobantes::valid_date(&header[field]) {
            return Err(format!("{field} must be a valid YYYY-MM-DD date").into());
        }
    }
    let account_config = receivable_accounts
        .iter()
        .find(|row| row[0] == header["receivable_account"])
        .ok_or_else(|| {
            format!(
                "receivable account {} is not configured",
                header["receivable_account"]
            )
        })?;
    let currency = account_config[1].as_str();
    if !matches!(currency, "MN" | "US") {
        return Err("receivable account currency must be MN or US".into());
    }
    let document_type = header["document_type"].clone();
    let document_config = sales_documents
        .iter()
        .find(|row| row[0] == document_type)
        .ok_or_else(|| format!("document type {document_type} is not configured for sales"))?;
    let receivable_side = document_config[1].as_str();
    if !matches!(receivable_side, "D" | "H") {
        return Err(format!("sales document type {document_type} has invalid side").into());
    }
    let posting_side = if receivable_side == "D" { "H" } else { "D" };
    let subjournal = header["subjournal"].clone();
    if !sales_subjournals.iter().any(|row| row[0] == subjournal) {
        return Err(format!("subjournal {subjournal} is not configured for sales").into());
    }

    let sales_document_names = tipos_documento::load_names(document_types_path, "06")?;
    let document_name = sales_document_names
        .get(&document_type)
        .ok_or_else(|| format!("document type {document_type} is missing from Table 06"))?
        .to_uppercase();
    let mut document_names = sales_document_names;
    document_names.extend(tipos_documento::load_names(document_types_path, "15")?);
    if (document_name.contains("NOTA DE CREDITO") || document_name.contains("NOTA DE DEBITO"))
        && [
            "document_reference_2_type",
            "document_reference_2_number",
            "document_reference_2_date",
        ]
        .iter()
        .any(|field| header[*field].is_empty())
    {
        return Err(
            "credit and debit notes require the referenced document type, number, and date".into(),
        );
    }
    let subjournal_names = subdiarios::load_names(subjournal_catalog_path)?;
    if !subjournal_names.contains_key(&subjournal) {
        return Err(format!("subjournal {subjournal} is missing from Table 02").into());
    }
    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts_path)?)?;
    let annex_data = fs::read(annexes_path)?;
    let annex_keys = anexos::load_keys(&annex_data)?;
    let annex_names = load_annex_field(&annex_data, "name")?;
    let annex_rucs = load_annex_field(&annex_data, "ruc")?;
    let cost_centers = super::centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    let areas = super::areas::load(&fs::read(areas_path)?)?;

    let customer = header["customer"].clone();
    if !annex_keys.contains(&("C".to_owned(), customer.clone())) {
        return Err(format!("customer {customer} is missing from annex type C").into());
    }
    let generic_client = settings["generic_client"].clone();
    if generic_client.is_empty() {
        return Err("configure the generic client before sales entry".into());
    }
    let (customer_name, ruc) = if customer == generic_client {
        let name = header["customer_name"].trim();
        let ruc = header["ruc"].trim_end();
        if name.is_empty() || !anexos::valid_ruc_or_dni(ruc) {
            return Err("generic client requires a name and an eleven-character RUC or DNI".into());
        }
        (name.to_owned(), ruc.to_owned())
    } else {
        let name = annex_names
            .get(&customer)
            .ok_or_else(|| format!("customer {customer} is missing from annexes"))?;
        let annex_ruc = annex_rucs.get(&customer).cloned().unwrap_or_default();
        if !header["customer_name"].is_empty() && header["customer_name"] != *name {
            return Err("customer name can only be changed for the generic client".into());
        }
        if !header["ruc"].is_empty() && header["ruc"].trim_end() != annex_ruc {
            return Err("customer RUC must match its C annex entry".into());
        }
        (name.clone(), annex_ruc)
    };
    if !anexos::valid_ruc_or_dni(&ruc) {
        return Err("customer RUC or DNI must contain eleven characters".into());
    }
    if customer_name.chars().count() > 40 || customer_name.chars().any(char::is_control) {
        return Err("customer_name must contain at most forty printable characters".into());
    }

    let receivable = account_settings
        .get(&header["receivable_account"])
        .ok_or_else(|| {
            format!(
                "unknown receivable account {}",
                header["receivable_account"]
            )
        })?;
    if receivable.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::A {
        return Err("receivable account must be a posting account".into());
    }
    let mut account_codes: HashMap<String, String> = HashMap::new();
    for (label, field) in [
        ("IGV", "igv_account"),
        ("ISC", "isc_account"),
        ("other non-base", "other_non_base_account"),
        ("discount", "discount_account"),
    ] {
        let code = settings[field].clone();
        if !code.is_empty() {
            let account = account_settings
                .get(&code)
                .ok_or_else(|| format!("unknown {label} account {code}"))?;
            if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
                return Err(format!("{label} account {code} must be a posting account").into());
            }
        }
        account_codes.insert(label.to_owned(), code);
    }
    if account_codes["IGV"].is_empty() {
        return Err("configure the IGV account before sales entry".into());
    }

    let igv_rate = lookup_rate(&igv_rates, &header["igv_rate_code"], "IGV")?;
    let isc = nonnegative_amount(&header["isc_amount"], "isc_amount")?;
    let isc_rate = if header["isc_rate_code"].is_empty() {
        if isc > 0 {
            return Err("isc_rate_code is required when ISC is positive".into());
        }
        0
    } else {
        lookup_rate(&isc_rates, &header["isc_rate_code"], "ISC")?
    };
    if isc > 0 && account_codes["ISC"].is_empty() {
        return Err("configure an ISC account before entering an ISC amount".into());
    }
    let discount = nonnegative_amount(&header["discount_amount"], "discount_amount")?;
    if discount > 0 && account_codes["discount"].is_empty() {
        return Err("configure a discount account before entering a discount".into());
    }
    let other = nonnegative_amount(&header["other_non_base_amount"], "other_non_base_amount")?;
    if other > 0 && account_codes["other non-base"].is_empty() {
        return Err("configure an other non-base account before entering an amount".into());
    }
    let icbper = nonnegative_amount(&header["icbper_amount"], "icbper_amount")?;
    if icbper > 0 && header["icbper_account"].trim().is_empty() {
        return Err("icbper_account is required when icbper_amount is positive".into());
    }
    let total = positive_amount(&header["total_amount"], "total_amount")?;
    let is_boleta = document_name.to_uppercase().contains("BOLETA");
    let sales_account_catalog: HashMap<_, _> = sales_accounts
        .iter()
        .map(|row| (row[0].clone(), row[1].clone()))
        .collect();
    let raw_detail_total = sum_amounts(&details)?;
    let (detail_postings, base, igv) = if is_boleta {
        let (detail_postings, base, igv) =
            split_boleta_details(&details, &sales_account_catalog, igv_rate)?;
        if !header["igv_amount"].is_empty()
            && nonnegative_amount(&header["igv_amount"], "igv_amount")? != igv
        {
            return Err(
                "entered igv_amount does not match the inclusive boleta calculation".into(),
            );
        }
        (detail_postings, base, igv)
    } else {
        let igv = nonnegative_amount(&header["igv_amount"], "igv_amount")?;
        let detail_postings = details
            .iter()
            .map(|detail| positive_amount(&detail["amount"], "sales detail amount"))
            .collect::<Result<Vec<_>, _>>()?;
        (detail_postings, raw_detail_total, igv)
    };
    let calculated_total = base
        .checked_sub(discount)
        .and_then(|value| value.checked_add(isc))
        .and_then(|value| value.checked_add(igv))
        .and_then(|value| value.checked_add(other))
        .and_then(|value| value.checked_add(icbper))
        .ok_or("sales total overflow")?;
    if calculated_total <= 0 || calculated_total != total {
        return Err("total_amount must equal sales value minus discount plus ISC, IGV, other non-base, and ICBPER amounts".into());
    }
    if !is_boleta && header["igv_rate_code"] == "0" && igv > 0 {
        return Err("IGV amount must be zero for rate code 0".into());
    }
    if !header["tax_rate"].is_empty() {
        let rate = tipo_cambio::rate_units(&header["tax_rate"])?;
        if rate > 100 * tipo_cambio::RATE_SCALE {
            return Err("tax_rate cannot exceed 100".into());
        }
        header.insert("tax_rate".to_owned(), format_rate(rate));
    }
    if !header["tax_base"].is_empty() {
        let tax_base = nonnegative_amount(&header["tax_base"], "tax_base")?;
        header.insert("tax_base".to_owned(), money(tax_base));
    }
    for field in ["reference_igv_amount", "reference_base_amount"] {
        if !header[field].is_empty() {
            let amount = nonnegative_amount(&header[field], field)?;
            header.insert(field.to_owned(), money(amount));
        }
    }
    header.insert("isc_amount".to_owned(), money(isc));
    header.insert("discount_amount".to_owned(), money(discount));
    header.insert("other_non_base_amount".to_owned(), money(other));
    header.insert("icbper_amount".to_owned(), money(icbper));
    header.insert("total_amount".to_owned(), money(total));
    if !header["memo"].is_empty()
        && (header["memo"].chars().count() > 30 || header["memo"].chars().any(char::is_control))
    {
        return Err("memo must contain at most thirty printable characters".into());
    }
    if !header["detail_memo"].is_empty()
        && (header["detail_memo"].chars().count() > 30
            || header["detail_memo"].chars().any(char::is_control))
    {
        return Err("detail_memo must contain at most thirty printable characters".into());
    }

    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let journal_headers = journal_reader.headers()?.clone();
    unique_headers(&journal_headers, "journal")?;
    if journal_headers
        .iter()
        .any(|header| header == "voucher_description")
    {
        return Err("voucher_description is reserved for voucher header metadata".into());
    }
    for field in JOURNAL_SALES_FIELDS {
        if !journal_headers.iter().any(|header| header == field) {
            return Err(
                format!("journal is missing {field}; run ctmovi12 preparar-journal first").into(),
            );
        }
    }
    if icbper > 0
        && !journal_headers
            .iter()
            .any(|header| header == OPTIONAL_JOURNAL_SALES_FIELDS[0])
    {
        return Err(
            "journal is missing sales_icbper_amount; run ctmovi12 preparar-journal first".into(),
        );
    }
    if icbper > 0
        && !journal_headers
            .iter()
            .any(|header| header == OPTIONAL_JOURNAL_SALES_FIELDS[1])
    {
        return Err(
            "journal is missing sales_icbper_account; run ctmovi12 preparar-journal first".into(),
        );
    }
    let columns: HashMap<_, _> = journal_headers
        .iter()
        .enumerate()
        .map(|(index, field)| (field.to_owned(), index))
        .collect();
    for required in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ] {
        column(&journal_headers, required)?;
    }
    let header = header_with_values(header, customer_name, ruc, base, igv, igv_rate, isc_rate);
    let voucher_description = if header["memo"].is_empty() {
        automatic_memo(&header)
    } else {
        header["memo"].clone()
    };
    let mut sequence = 1usize;
    let mut output_rows = Vec::with_capacity(details.len() + 5);

    let receivable_row = make_line(
        &columns,
        &journal_headers,
        &account_settings,
        &annex_keys,
        &document_names,
        &cost_centers,
        &areas,
        general_table_codes.as_ref(),
        &header,
        &Row::new(),
        true,
        &date,
        &subjournal,
        &voucher,
        currency,
        receivable_side,
        total,
        &sequence,
    )?;
    output_rows.push(receivable_row);
    sequence += 1;

    for (detail, posting_amount) in details.iter().zip(detail_postings) {
        let sales_type = sales_account_catalog
            .get(&detail["account"])
            .ok_or_else(|| format!("sales account {} is not configured", detail["account"]))?;
        let account = account_settings
            .get(&detail["account"])
            .ok_or_else(|| format!("unknown sales account {}", detail["account"]))?;
        if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
            || account.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico
        {
            return Err(format!(
                "sales account {} cannot be entered manually",
                detail["account"]
            )
            .into());
        }
        if !matches!(
            sales_type.as_str(),
            "" | "EXONERADA" | "INAFECTA" | "EXPORTACION"
        ) {
            return Err(
                format!("sales account {} has invalid sales type", detail["account"]).into(),
            );
        }
        if !detail["memo"].is_empty()
            && (detail["memo"].chars().count() > 30 || detail["memo"].chars().any(char::is_control))
        {
            return Err(
                "sales detail memo must contain at most thirty printable characters".into(),
            );
        }
        let row = make_line(
            &columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &document_names,
            &cost_centers,
            &areas,
            general_table_codes.as_ref(),
            &header,
            detail,
            false,
            &date,
            &subjournal,
            &voucher,
            currency,
            posting_side,
            posting_amount,
            &sequence,
        )?;
        output_rows.push(row);
        sequence += 1;
    }

    for (label, account_field, amount, annex_field) in [
        ("DESCUENTO", "discount", discount, "discount_annex"),
        ("ISC", "ISC", isc, "isc_annex"),
        ("IGV", "IGV", igv, "igv_annex"),
        ("OTROS", "other non-base", other, "other_annex"),
    ] {
        if amount == 0 {
            continue;
        }
        let account = account_codes[account_field].as_str();
        let side = if label == "DESCUENTO" {
            receivable_side
        } else {
            posting_side
        };
        let mut generated = Row::new();
        generated.insert("account".to_owned(), account.to_owned());
        generated.insert("annex".to_owned(), header[annex_field].clone());
        let row = make_line(
            &columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &document_names,
            &cost_centers,
            &areas,
            general_table_codes.as_ref(),
            &header,
            &generated,
            true,
            &date,
            &subjournal,
            &voucher,
            currency,
            side,
            amount,
            &sequence,
        )?;
        output_rows.push(row);
        sequence += 1;
    }
    if icbper > 0 {
        let mut generated = Row::new();
        generated.insert("account".to_owned(), header["icbper_account"].clone());
        generated.insert("annex".to_owned(), header["icbper_annex"].clone());
        let row = make_line(
            &columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &document_names,
            &cost_centers,
            &areas,
            general_table_codes.as_ref(),
            &header,
            &generated,
            true,
            &date,
            &subjournal,
            &voucher,
            currency,
            posting_side,
            icbper,
            &sequence,
        )?;
        output_rows.push(row);
    }
    let mut output_headers = journal_headers.clone();
    output_headers.push_field("voucher_description");
    for row in &mut output_rows {
        row.push(voucher_description.clone());
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&output_headers)?;
    for row in output_rows {
        writer.write_record(row)?;
    }
    let generated = writer.into_inner()?;
    let generated = if let Some(conversion) = conversion {
        comprobantes::conversion::convertir_journal_bytes(&generated, conversion)?
    } else {
        generated
    };
    out.write_all(&generated)?;
    Ok(())
}

fn make_line(
    columns: &HashMap<String, usize>,
    headers: &csv::StringRecord,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annexes: &HashSet<(String, String)>,
    document_types: &BTreeMap<String, String>,
    cost_centers: &BTreeMap<String, String>,
    areas: &BTreeMap<String, String>,
    general_table_codes: Option<&tablas_generales::CodeCatalog>,
    header: &Row,
    detail: &Row,
    generated_line: bool,
    date: &str,
    subjournal: &str,
    voucher: &str,
    currency: &str,
    side: &str,
    amount: i128,
    sequence: &usize,
) -> Result<Vec<String>, Box<dyn Error>> {
    let account_code = detail
        .get("account")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| &header["receivable_account"]);
    let account = accounts
        .get(account_code)
        .ok_or_else(|| format!("unknown account {account_code}"))?;
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        || account.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico
    {
        return Err(format!("account {account_code} cannot be entered manually").into());
    }
    if account.bank_reconciliation == "S" {
        return Err(format!(
            "bank-reconciliation account {account_code} is not supported by CTMOVI12"
        )
        .into());
    }
    let mut row = vec![String::new(); headers.len()];
    for (field, value) in [
        ("date", date),
        ("subjournal", subjournal),
        ("voucher", voucher),
        ("currency", currency),
        ("account", account_code),
        ("side", side),
        ("amount", &money(amount)),
    ] {
        set_required(columns, &mut row, field, value)?;
    }
    set_required(columns, &mut row, "sequence", &sequence.to_string())?;
    let memo = detail
        .get("memo")
        .filter(|value| !value.is_empty())
        .or_else(|| header.get("detail_memo").filter(|value| !value.is_empty()))
        .cloned()
        .unwrap_or_else(|| automatic_memo(header));
    set_required(columns, &mut row, "memo", &memo)?;
    for (field, enabled) in [
        ("cost_center", account.requires_cost_center),
        ("area", account.requires_area == "S"),
    ] {
        let value = detail
            .get(field)
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| header.get(field).map(String::as_str))
            .unwrap_or("");
        if enabled {
            if value.is_empty() {
                return Err(format!("account {account_code} requires {field}").into());
            }
            let found = if field == "cost_center" {
                cost_centers.contains_key(value)
            } else {
                areas.contains_key(value)
            };
            if !found {
                return Err(format!("account {account_code} uses unknown {field} {value}").into());
            }
            set_required(columns, &mut row, field, value)?;
        } else if detail.get(field).is_some_and(|value| !value.is_empty()) {
            return Err(format!("account {account_code} is not configured for {field}").into());
        }
    }
    let annex = detail.get("annex").map(String::as_str).unwrap_or("");
    if !account.annex_type.is_empty() {
        let annex = if annex.is_empty() && account.annex_type == "C" {
            header["customer"].as_str()
        } else {
            annex
        };
        if annex.is_empty() || !annexes.contains(&(account.annex_type.clone(), annex.to_owned())) {
            return Err(format!(
                "account {account_code} requires an annex of type {}",
                account.annex_type
            )
            .into());
        }
        set_required(columns, &mut row, "annex", annex)?;
    } else if detail.get("annex").is_some_and(|value| !value.is_empty()) {
        return Err(format!("account {account_code} is not configured for annex").into());
    }
    let reference_annex = preferred_value(detail, header, "reference_annex");
    if !account.reference_annex_type.is_empty() {
        if reference_annex.is_empty()
            || !annexes.contains(&(
                account.reference_annex_type.clone(),
                reference_annex.to_owned(),
            ))
        {
            return Err(format!(
                "account {account_code} requires a reference annex of type {}",
                account.reference_annex_type
            )
            .into());
        }
        set_required(columns, &mut row, "reference_annex", reference_annex)?;
    }
    if account.requires_document_reference == "S" {
        for field in ["document_type", "document_number", "document_date"] {
            let value = preferred_value(detail, header, field);
            if value.is_empty() {
                return Err(format!("account {account_code} requires {field}").into());
            }
            set_required(columns, &mut row, field, value)?;
        }
        let doc_type = value_from_row(&row, columns, "document_type");
        let doc_number = value_from_row(&row, columns, "document_number");
        let doc_date = value_from_row(&row, columns, "document_date");
        if !document_types.contains_key(doc_type)
            || doc_number.is_empty()
            || !comprobantes::valid_date(doc_date)
        {
            return Err(
                format!("account {account_code} requires a valid document reference").into(),
            );
        }
    }
    if account.requires_due_date == "S" {
        let value = preferred_value(detail, header, "due_date");
        if !comprobantes::valid_date(value) {
            return Err(format!("account {account_code} requires a valid due date").into());
        }
        set_required(columns, &mut row, "due_date", value)?;
    }
    if account.requires_document_reference_2 == "S" {
        for field in [
            "document_reference_2_type",
            "document_reference_2_number",
            "document_reference_2_date",
        ] {
            let value = preferred_value(detail, header, field);
            if value.is_empty() {
                return Err(format!("account {account_code} requires {field}").into());
            }
            set_required(columns, &mut row, field, value)?;
        }
        let doc_type = value_from_row(&row, columns, "document_reference_2_type");
        let doc_number = value_from_row(&row, columns, "document_reference_2_number");
        let doc_date = value_from_row(&row, columns, "document_reference_2_date");
        if !document_types.contains_key(doc_type)
            || doc_number.is_empty()
            || !comprobantes::valid_date(doc_date)
        {
            return Err(format!(
                "account {account_code} requires a valid second document reference"
            )
            .into());
        }
    }
    if account.requires_payment_method == "S" {
        let value = preferred_value(detail, header, "payment_method");
        comprobantes::validate_payment_method_value(account_code, true, Some(value))?;
        set_required(columns, &mut row, "payment_method", value)?;
    } else {
        comprobantes::validate_payment_method_value(
            account_code,
            false,
            detail.get("payment_method").map(String::as_str),
        )?;
    }
    if !account.tax_rate_type.is_empty() {
        let value = detail
            .get("account_tax_rate_type")
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| header.get("tax_rate_type").map(String::as_str))
            .unwrap_or("")
            .trim();
        if value.is_empty() {
            return Err(format!("account {account_code} requires tax_rate_type").into());
        }
        let table = match account.tax_rate_type.as_str() {
            "1" => "28",
            "2" => "29",
            _ => return Err(format!("invalid tax rate type for account {account_code}").into()),
        };
        let tables = general_table_codes.ok_or_else(|| {
            format!("tax rate codes require a general-tables CSV containing Table {table}")
        })?;
        if !tables.has_table(table) {
            return Err(format!(
                "tax rate codes require a general-tables CSV containing Table {table}"
            )
            .into());
        }
        if !tables.contains(table, value) {
            return Err(format!("unknown Table {table} tax rate {value}").into());
        }
        set_required(columns, &mut row, "tax_rate_type", value)?;
        let supplied_rate = detail
            .get("account_tax_rate")
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| {
                generated_line.then(|| header.get("tax_rate").map(String::as_str).unwrap_or(""))
            })
            .unwrap_or("");
        let rate = if !supplied_rate.is_empty() {
            supplied_rate.to_owned()
        } else if table == "29" {
            tables.table_29_rate(value)?
        } else {
            return Err(format!("account_tax_rate is required for Table 28 code {value}").into());
        };
        let rate_units = tipo_cambio::rate_units(&rate)?;
        if rate_units > 100 * tipo_cambio::RATE_SCALE {
            return Err("account_tax_rate cannot exceed 100".into());
        }
        let tax_base = detail
            .get("account_tax_base")
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| {
                generated_line.then(|| header.get("tax_base").map(String::as_str).unwrap_or(""))
            })
            .unwrap_or("");
        if tax_base.is_empty() {
            return Err(
                "account_tax_base is required when account_tax_rate_type is supplied".into(),
            );
        }
        nonnegative_amount(tax_base, "account_tax_base")?;
        set_required(columns, &mut row, "tax_rate", &rate)?;
        set_required(columns, &mut row, "tax_base", tax_base)?;
    } else if OPTIONAL_DETAIL_FIELDS
        .iter()
        .chain(["account_tax_rate_type"].iter())
        .any(|field| detail.get(*field).is_some_and(|value| !value.is_empty()))
    {
        return Err(format!("account {account_code} is not configured for tax_rate_type").into());
    }
    for (target, source) in JOURNAL_SALES_FIELDS.iter().zip([
        "ruc",
        "customer_name",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "base_amount",
        "discount_amount",
        "isc_amount",
        "igv_amount",
        "other_non_base_amount",
        "total_amount",
        "igv_rate_code",
        "igv_rate",
        "isc_rate_code",
        "isc_rate",
        "tax_base",
        "reference_igv_amount",
        "reference_base_amount",
    ]) {
        set_required(columns, &mut row, target, &header[source])?;
    }
    for (target, source) in [
        (OPTIONAL_JOURNAL_SALES_FIELDS[0], "icbper_amount"),
        (OPTIONAL_JOURNAL_SALES_FIELDS[1], "icbper_account"),
    ] {
        if columns.contains_key(target) {
            set_required(columns, &mut row, target, &header[source])?;
        }
    }
    Ok(row)
}

fn header_with_values(
    mut header: Row,
    customer_name: String,
    ruc: String,
    base: i128,
    igv: i128,
    igv_rate: i128,
    isc_rate: i128,
) -> Row {
    header.insert("customer_name".to_owned(), customer_name);
    header.insert("ruc".to_owned(), ruc);
    header.insert("base_amount".to_owned(), money(base));
    header.insert("igv_amount".to_owned(), money(igv));
    header.insert("igv_rate".to_owned(), format_rate(igv_rate));
    header.insert("isc_rate".to_owned(), format_rate(isc_rate));
    header
}

fn read_catalog(path: &Path, headers: &[&str]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(headers.iter().copied()) {
        return Err(format!("{} columns must be {}", path.display(), headers.join(",")).into());
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "{} has a row with the wrong number of columns",
                path.display()
            )
            .into());
        }
        rows.push(
            record
                .iter()
                .map(|value| {
                    if value == "-" {
                        String::new()
                    } else {
                        value.to_owned()
                    }
                })
                .collect(),
        );
    }
    Ok(rows)
}

fn read_one(
    path: &Path,
    headers: &[&str],
    optional_headers: &[&str],
    label: &str,
) -> Result<Row, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let actual_headers = reader.headers()?.clone();
    unique_headers(&actual_headers, label)?;
    let full_header = actual_headers.iter().eq(headers.iter().copied());
    let legacy_header = actual_headers
        .iter()
        .eq(headers[..headers.len() - optional_headers.len()]
            .iter()
            .copied());
    let prior_extended_header = actual_headers
        .iter()
        .eq(headers[..headers.len() - CONVERSION_HEADER_FIELDS.len()]
            .iter()
            .copied());
    if !full_header && !legacy_header && !prior_extended_header {
        return Err(format!("{label} columns do not match the supported format").into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != actual_headers.len() {
            return Err(format!(
                "{label} row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        let mut row: Row = actual_headers
            .iter()
            .zip(record.iter())
            .map(|(field, value)| {
                (
                    field.to_owned(),
                    if value == "-" {
                        String::new()
                    } else {
                        value.to_owned()
                    },
                )
            })
            .collect();
        for field in optional_headers {
            row.entry((*field).to_owned()).or_default();
        }
        rows.push(row);
    }
    if rows.len() != 1 {
        return Err(format!("{label} must contain exactly one row").into());
    }
    Ok(rows.remove(0))
}

fn read_sales_details(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    unique_headers(&headers, "sales details")?;
    let required = headers.iter().eq(DETAIL_FIELDS);
    let extended = headers
        .iter()
        .eq(DETAIL_FIELDS.into_iter().chain(OPTIONAL_DETAIL_FIELDS));
    if !required && !extended {
        return Err("sales details columns do not match the supported format".into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "sales details row {} has a different number of columns than its header",
                index + 2
            )
            .into());
        }
        let mut row: Row = headers
            .iter()
            .zip(record.iter())
            .map(|(field, value)| {
                (
                    field.to_owned(),
                    if value == "-" {
                        String::new()
                    } else {
                        value.to_owned()
                    },
                )
            })
            .collect();
        for field in OPTIONAL_DETAIL_FIELDS {
            row.entry(field.to_owned()).or_default();
        }
        rows.push(row);
    }
    Ok(rows)
}

fn map_row(headers: &[&str], values: Vec<String>) -> Row {
    headers
        .iter()
        .zip(values)
        .map(|(field, value)| ((*field).to_owned(), value))
        .collect()
}

fn unique_headers(headers: &csv::StringRecord, label: &str) -> Result<(), Box<dyn Error>> {
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err(format!("{label} has empty or duplicate columns").into());
    }
    Ok(())
}

fn unique_keys(rows: &[Vec<String>], label: &str) -> Result<(), Box<dyn Error>> {
    let mut keys = HashSet::new();
    for row in rows {
        if row[0].is_empty() || !keys.insert(row[0].as_str()) {
            return Err(format!("{label} has an empty or duplicate key").into());
        }
    }
    Ok(())
}

fn load_annex_field(data: &[u8], field: &str) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let kind = column(&headers, "type")?;
    let code = column(&headers, "code")?;
    let value = column(&headers, field)?;
    let mut fields = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row.get(kind) == Some("C") {
            fields.insert(row[code].to_owned(), row[value].to_owned());
        }
    }
    Ok(fields)
}

fn lookup_rate(rows: &[Vec<String>], code: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if code == "0" {
        return Ok(0);
    }
    let row = rows
        .iter()
        .find(|row| row[0] == code)
        .ok_or_else(|| format!("unknown {label} rate code {code}"))?;
    let value = tipo_cambio::rate_units(&row[1])?;
    if value > 100 * tipo_cambio::RATE_SCALE {
        return Err(format!("{label} rate cannot exceed 100").into());
    }
    Ok(value)
}

fn split_tax_inclusive(gross: i128, rate: i128) -> Result<(i128, i128), Box<dyn Error>> {
    if rate == 0 {
        return Ok((gross, 0));
    }
    let percent = 100i128
        .checked_mul(tipo_cambio::RATE_SCALE)
        .ok_or("percentage overflow")?;
    let denominator = percent
        .checked_add(rate)
        .ok_or("tax denominator overflow")?;
    let numerator = gross.checked_mul(percent).ok_or("tax base overflow")?;
    let base = numerator
        .checked_add(denominator / 2)
        .ok_or("tax rounding overflow")?
        / denominator;
    Ok((base, gross - base))
}

fn split_boleta_details(
    details: &[Row],
    sales_accounts: &HashMap<String, String>,
    rate: i128,
) -> Result<(Vec<i128>, i128, i128), Box<dyn Error>> {
    let mut postings = Vec::with_capacity(details.len());
    let mut base = 0i128;
    let mut igv = 0i128;
    for detail in details {
        let amount = positive_amount(&detail["amount"], "sales detail amount")?;
        let sales_type = sales_accounts
            .get(&detail["account"])
            .ok_or_else(|| format!("sales account {} is not configured", detail["account"]))?;
        let (line_base, line_igv) = match sales_type.as_str() {
            "" => split_tax_inclusive(amount, rate)?,
            "EXONERADA" | "INAFECTA" | "EXPORTACION" => (amount, 0),
            _ => {
                return Err(
                    format!("sales account {} has invalid sales type", detail["account"]).into(),
                );
            }
        };
        postings.push(line_base);
        base = base.checked_add(line_base).ok_or("sales base overflow")?;
        igv = igv.checked_add(line_igv).ok_or("sales IGV overflow")?;
    }
    Ok((postings, base, igv))
}

fn sum_amounts(rows: &[Row]) -> Result<i128, Box<dyn Error>> {
    rows.iter().try_fold(0i128, |sum, row| {
        let amount = positive_amount(&row["amount"], "sales detail amount")?;
        sum.checked_add(amount)
            .ok_or_else(|| Box::<dyn Error>::from("sales detail total overflow"))
    })
}

fn positive_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    let amount = cents(value).map_err(|error| format!("{label}: {error}"))?;
    if amount <= 0 {
        return Err(format!("{label} must be greater than zero").into());
    }
    Ok(amount)
}

fn nonnegative_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(0);
    }
    let amount = cents(value).map_err(|error| format!("{label}: {error}"))?;
    if amount < 0 {
        return Err(format!("{label} cannot be negative").into());
    }
    Ok(amount)
}

fn format_rate(value: i128) -> String {
    let scale = tipo_cambio::RATE_SCALE;
    format!(
        "{}.{}",
        value / scale,
        format!("{:07}", value % scale).trim_end_matches('0')
    )
    .trim_end_matches('.')
    .to_owned()
}

fn automatic_memo(header: &Row) -> String {
    let document_type = if header["document_reference_2_type"].is_empty() {
        &header["document_type"]
    } else {
        &header["document_reference_2_type"]
    };
    let document_number = if header["document_reference_2_number"].is_empty() {
        &header["document_number"]
    } else {
        &header["document_reference_2_number"]
    };
    let memo = format!(
        "{}, {} {}",
        header["customer_name"], document_type, document_number
    );
    memo.chars().take(30).collect()
}

fn preferred_value<'a>(detail: &'a Row, header: &'a Row, field: &str) -> &'a str {
    detail
        .get(field)
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .unwrap_or_else(|| header.get(field).map(String::as_str).unwrap_or(""))
}

fn set_required(
    columns: &HashMap<String, usize>,
    row: &mut [String],
    field: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    let index = columns
        .get(field)
        .ok_or_else(|| format!("journal is missing {field} column"))?;
    row[*index] = value.to_owned();
    Ok(())
}

fn value_from_row<'a>(row: &'a [String], columns: &HashMap<String, usize>, field: &str) -> &'a str {
    columns
        .get(field)
        .map(|index| row[*index].as_str())
        .unwrap_or("")
}

fn validate_header_tax_rate_code(
    header: &Row,
    general_table_codes: Option<&tablas_generales::CodeCatalog>,
) -> Result<(), Box<dyn Error>> {
    let code = header["tax_rate_type"].trim();
    if code.is_empty() {
        return Ok(());
    }
    let tables = general_table_codes.ok_or(
        "sales tax-rate codes require a general-tables CSV containing Table 28 or Table 29",
    )?;
    if !tables.contains("28", code) && !tables.contains("29", code) {
        return Err(format!("unknown Table 28 or Table 29 tax rate {code}").into());
    }
    Ok(())
}
