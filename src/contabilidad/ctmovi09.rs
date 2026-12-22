use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{
    anexos, comprobantes, parametros_generales, plan_de_cuentas, subdiarios, tablas_generales,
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

mod cartera;

pub fn crear_registro_cartera(
    headers: &Path,
    details: &Path,
    general_tables: &Path,
    cartera: &Path,
    subjournal: &str,
    voucher: &str,
    sunat_document_type: &str,
    source_document_number: &str,
    user: &str,
    created_at: &str,
    output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    cartera::crear_registro(
        headers,
        details,
        general_tables,
        cartera,
        subjournal,
        voucher,
        sunat_document_type,
        source_document_number,
        user,
        created_at,
        output,
        out,
    )
}

const PURCHASE_ACCOUNTS: [&str; 2] = ["account", "currency"];
const PURCHASE_DOCUMENTS: [&str; 3] = ["document_type", "side", "requires_due_date"];
const PURCHASE_SUBJOURNALS: [&str; 4] = [
    "subjournal",
    "purchase_column",
    "pdb_destination",
    "external_purchase",
];
const PURCHASE_SETTINGS: [&str; 12] = [
    "generic_supplier",
    "isc_account",
    "igv_account",
    "igv_rate",
    "cash_igv_account",
    "reference_annex",
    "perception_account",
    "detraction_account",
    "detraction_document",
    "detraction_minimum",
    "detraction_side",
    "reference_annex_type",
];
const LEGACY_PURCHASE_SETTINGS: [&str; 7] = [
    "generic_supplier",
    "isc_account",
    "igv_account",
    "igv_rate",
    "cash_igv_account",
    "reference_annex",
    "perception_account",
];
pub(crate) const PURCHASE_HEADERS: [&str; 32] = [
    "date",
    "voucher",
    "payable_account",
    "subjournal",
    "provider",
    "ruc",
    "provider_name",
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
    "net_amount",
    "igv_amount",
    "igv_rate",
    "isc_amount",
    "total_amount",
    "igv_annex",
    "isc_annex",
    "deduction_number",
    "deduction_date",
    "deduction_amount",
    "tax_rate_type",
    "tax_rate",
    "tax_base",
    "payment_method",
    "memo",
];
pub(crate) const CONVERSION_FIELDS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
];
const MOVEMENT_MEMO_HEADER: [&str; 1] = ["detail_memo"];
pub(crate) const DETAIL_HEADERS: [&str; 17] = [
    "account",
    "side",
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
pub(crate) const DETAIL_TAX_FIELDS: [&str; 2] = ["account_tax_rate", "account_tax_base"];
const JOURNAL_PURCHASE_FIELDS: [&str; 17] = [
    "purchase_ruc",
    "purchase_provider_name",
    "purchase_document_type",
    "purchase_document_number",
    "purchase_document_date",
    "purchase_due_date",
    "purchase_net_amount",
    "purchase_igv_amount",
    "purchase_igv_rate",
    "purchase_isc_amount",
    "purchase_total_amount",
    "purchase_deduction_number",
    "purchase_deduction_date",
    "purchase_deduction_amount",
    "purchase_tax_rate_type",
    "purchase_tax_rate",
    "purchase_tax_base",
];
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

pub(crate) type Row = HashMap<String, String>;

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
        .chain(JOURNAL_PURCHASE_FIELDS)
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

pub fn generar_con_conversion(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    generar_modo(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header_path,
        details_path,
        true,
        "ctmovi09",
        rates_path,
        general_tables_path,
        general_settings_path,
        out,
    )
}

pub fn generar_sin_credito_fiscal_con_conversion(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    generar_modo(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header_path,
        details_path,
        false,
        "ctmovf09",
        rates_path,
        general_tables_path,
        general_settings_path,
        out,
    )
}

fn generar_modo(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    details_path: &Path,
    igv_creditable: bool,
    module_name: &str,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let header = read_purchase_header(header_path)?;
    let conversion = crate::contabilidad::comprobantes::conversion::seleccionar(
        &header["conversion_type"],
        &header["rate_date"],
        &header["rate_selection"],
        &header["custom_rate"],
        rates_path,
    )?;
    let conversion_rate = conversion
        .as_ref()
        .map(|tipo| {
            crate::contabilidad::comprobantes::conversion::resolved_rate_units(
                &header["date"],
                tipo,
            )
        })
        .transpose()?;
    let details = read_purchase_details(details_path)?;
    let general_table_codes = general_tables_path
        .map(fs::read)
        .transpose()?
        .map(|data| tablas_generales::load_code_catalog(&data))
        .transpose()?;
    let mut generated = Vec::new();
    generar_modo_con_entradas(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header.clone(),
        details,
        igv_creditable,
        module_name,
        general_table_codes.as_ref(),
        general_settings_path,
        conversion_rate,
        &mut generated,
    )?;
    if let Some(conversion) = conversion {
        let converted = crate::contabilidad::comprobantes::conversion::convertir_journal_bytes(
            &generated, conversion,
        )?;
        out.write_all(&converted)?;
    } else {
        out.write_all(&generated)?;
    }
    Ok(())
}

pub(crate) fn read_purchase_header(path: &Path) -> Result<Row, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(PURCHASE_HEADERS.iter().copied());
    let extended = headers.iter().eq(PURCHASE_HEADERS
        .iter()
        .chain(CONVERSION_FIELDS.iter())
        .copied());
    let with_movement_memo = headers.iter().eq(PURCHASE_HEADERS
        .iter()
        .chain(MOVEMENT_MEMO_HEADER.iter())
        .copied());
    let with_movement_memo_conversion = headers.iter().eq(PURCHASE_HEADERS
        .iter()
        .chain(MOVEMENT_MEMO_HEADER.iter())
        .chain(CONVERSION_FIELDS.iter())
        .copied());
    if !legacy && !extended && !with_movement_memo && !with_movement_memo_conversion {
        let mut with_movement = PURCHASE_HEADERS.to_vec();
        with_movement.extend(MOVEMENT_MEMO_HEADER);
        let mut with_conversion = PURCHASE_HEADERS.to_vec();
        with_conversion.extend(CONVERSION_FIELDS);
        let mut with_both = with_movement.clone();
        with_both.extend(CONVERSION_FIELDS);
        return Err(format!(
            "purchase header columns must be {}, {}, {}, or {}",
            PURCHASE_HEADERS.join(","),
            with_movement.join(","),
            with_conversion.join(","),
            with_both.join(",")
        )
        .into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("purchase header must contain exactly one row".into());
    }
    let record = &rows[0];
    if record.len() != headers.len() {
        return Err("purchase header row has a different number of columns than its header".into());
    }
    let mut header: Row = headers
        .iter()
        .zip(record.iter())
        .map(|(field, value)| (field.to_owned(), clean(value)))
        .collect();
    for field in MOVEMENT_MEMO_HEADER.into_iter().chain(CONVERSION_FIELDS) {
        header.entry(field.to_owned()).or_default();
    }
    Ok(header)
}

pub(crate) fn configured_purchase_currency(
    path: &Path,
    payable_account: &str,
) -> Result<String, Box<dyn Error>> {
    let purchase_accounts = read_catalog(path, &PURCHASE_ACCOUNTS)?;
    unique_keys(&purchase_accounts, "purchase accounts")?;
    Ok(purchase_currency(&purchase_accounts, payable_account)?.to_owned())
}

fn purchase_currency<'a>(
    purchase_accounts: &'a [Vec<String>],
    payable_account: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let account_config = purchase_accounts
        .iter()
        .find(|row| row[0] == payable_account)
        .ok_or_else(|| {
            format!("payable account {payable_account} is not configured for purchases")
        })?;
    let currency = account_config[1].as_str();
    if !matches!(currency, "MN" | "US") {
        return Err(format!("purchase account {payable_account} currency must be MN or US").into());
    }
    Ok(currency)
}

fn clean(value: &str) -> String {
    if value == "-" {
        String::new()
    } else {
        value.to_owned()
    }
}

pub(crate) fn generar_desde_datos(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header: Row,
    details: Vec<Row>,
    module_name: &str,
    general_tables_path: Option<&Path>,
    general_settings_path: Option<&Path>,
    conversion_rate: Option<i128>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let general_table_codes = general_tables_path
        .map(fs::read)
        .transpose()?
        .map(|data| tablas_generales::load_code_catalog(&data))
        .transpose()?;
    generar_modo_con_entradas(
        purchase_accounts_path,
        purchase_documents_path,
        purchase_subjournals_path,
        settings_path,
        accounts_path,
        annexes_path,
        document_types_path,
        subjournals_path,
        cost_centers_path,
        areas_path,
        journal_path,
        header,
        details,
        true,
        module_name,
        general_table_codes.as_ref(),
        general_settings_path,
        conversion_rate,
        out,
    )
}

fn generar_modo_con_entradas(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header: Row,
    details: Vec<Row>,
    igv_creditable: bool,
    module_name: &str,
    general_table_codes: Option<&tablas_generales::CodeCatalog>,
    general_settings_path: Option<&Path>,
    conversion_rate: Option<i128>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let purchase_accounts = read_catalog(purchase_accounts_path, &PURCHASE_ACCOUNTS)?;
    let purchase_documents = read_catalog(purchase_documents_path, &PURCHASE_DOCUMENTS)?;
    let purchase_subjournals = read_catalog(purchase_subjournals_path, &PURCHASE_SUBJOURNALS)?;
    unique_keys(&purchase_accounts, "purchase accounts")?;
    unique_keys(&purchase_documents, "purchase document types")?;
    unique_keys(&purchase_subjournals, "purchase subjournals")?;
    let settings = read_purchase_settings(settings_path)?;
    let detraction_enabled = general_settings_path
        .map(|path| parametros_generales::habilitado(path, "PUDETRA"))
        .transpose()?
        .unwrap_or(false);
    if details.is_empty() {
        return Err("purchase details must contain at least one row".into());
    }

    let date = header["date"].clone();
    let voucher = header["voucher"].clone();
    let document_date = header["document_date"].clone();
    if !comprobantes::valid_date(&date)
        || !comprobantes::valid_date(&document_date)
        || voucher.trim().is_empty()
        || header["document_number"].trim().is_empty()
    {
        return Err("purchase date, document date, and voucher are required".into());
    }
    if !header["due_date"].is_empty() && !comprobantes::valid_date(&header["due_date"]) {
        return Err("due_date must be a valid YYYY-MM-DD date".into());
    }
    if !header["document_reference_2_date"].is_empty()
        && !comprobantes::valid_date(&header["document_reference_2_date"])
    {
        return Err("document_reference_2_date must be a valid YYYY-MM-DD date".into());
    }
    if !header["provider_name"].is_empty()
        && (header["provider_name"].chars().count() > 40
            || header["provider_name"].chars().any(char::is_control))
    {
        return Err("provider_name must contain at most forty printable characters".into());
    }

    let payable_account = header["payable_account"].clone();
    let currency = purchase_currency(&purchase_accounts, &payable_account)?;
    let subjournal = header["subjournal"].clone();
    let purchase_subjournal = purchase_subjournals
        .iter()
        .find(|row| row[0] == *subjournal)
        .ok_or_else(|| format!("subjournal {subjournal} is not configured for purchases"))?;
    if !igv_creditable && purchase_subjournal[1] != "4" {
        return Err(format!(
            "CTMOVF09 requires purchase subjournal {subjournal} to use register column 4"
        )
        .into());
    }

    let document_type = header["document_type"].clone();
    let document = purchase_documents
        .iter()
        .find(|row| row[0] == *document_type)
        .ok_or_else(|| format!("document type {document_type} is not configured for purchases"))?;
    let tax_side = document[1].as_str();
    if !matches!(tax_side, "D" | "H") || !matches!(document[2].as_str(), "S" | "N") {
        return Err(format!("purchase document type {document_type} has invalid settings").into());
    }
    let payable_side = if tax_side == "D" { "H" } else { "D" };
    if document[2] == "S" && header["due_date"].is_empty() {
        return Err(format!("document type {document_type} requires a due date").into());
    }

    let account_data = fs::read(accounts_path)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_data = fs::read(annexes_path)?;
    let annex_keys = anexos::load_keys(&annex_data)?;
    let annex_names = load_annex_names(&annex_data)?;
    let document_types = tipos_documento::load_names(document_types_path, "06")?;
    if !document_types.contains_key(&document_type) {
        return Err(format!("document type {document_type} is missing from Table 06").into());
    }
    if !settings["detraction_account"].is_empty() {
        let detraction_account = account_settings
            .get(&settings["detraction_account"])
            .ok_or_else(|| {
                format!(
                    "unknown detraction account {}",
                    settings["detraction_account"]
                )
            })?;
        if detraction_account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err("detraction account cannot be a title account".into());
        }
        if !document_types.contains_key(&settings["detraction_document"]) {
            return Err(format!(
                "detraction document {} is missing from Table 06",
                settings["detraction_document"]
            )
            .into());
        }
    }
    let subjournal_names = subdiarios::load_names(subjournals_path)?;
    if !subjournal_names.contains_key(&subjournal) {
        return Err(format!("subjournal {subjournal} is missing from Table 02").into());
    }
    let cost_centers = super::centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    let areas = super::areas::load(&fs::read(areas_path)?)?;

    let generic_supplier = &settings["generic_supplier"];
    let provider = header["provider"].clone();
    if !annex_keys.contains(&("P".to_owned(), provider.clone())) {
        return Err(format!("provider {provider} is missing from annex type P").into());
    }
    let (provider_name, ruc) = if provider.as_str() == generic_supplier.as_str() {
        let name = header["provider_name"].trim();
        let ruc = header["ruc"].trim_end();
        if name.is_empty() || !anexos::valid_ruc_or_dni(ruc) {
            return Err(
                "generic supplier requires a name and an eleven-character RUC or DNI".into(),
            );
        }
        (name.to_owned(), ruc.to_owned())
    } else {
        let annex_name = annex_names
            .get(&provider)
            .ok_or_else(|| format!("provider {provider} is missing from annexes"))?;
        let annex_ruc = load_annex_rucs(&annex_data)?
            .remove(&provider)
            .unwrap_or_default();
        if !header["provider_name"].is_empty() && header["provider_name"] != *annex_name {
            return Err("provider name can only be changed for the generic supplier".into());
        }
        if !header["ruc"].is_empty() && header["ruc"] != annex_ruc {
            return Err("provider RUC must match its P annex entry".into());
        }
        (annex_name.clone(), annex_ruc)
    };
    if !anexos::valid_ruc_or_dni(&ruc) {
        return Err("provider RUC or DNI must contain eleven characters".into());
    }

    let payable = account_settings
        .get(&payable_account)
        .ok_or_else(|| format!("unknown payable account {payable_account}"))?;
    if payable.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::P {
        return Err(format!("payable account {payable_account} must have type P").into());
    }
    let igv_account = settings["igv_account"].as_str();
    let isc_account = settings["isc_account"].as_str();
    for (label, code, required) in [
        ("IGV", igv_account, igv_creditable),
        ("ISC", isc_account, false),
    ] {
        if required && code.is_empty() {
            return Err(format!("configure the {label} account before purchase entry").into());
        }
        if !code.is_empty() {
            let account = account_settings
                .get(code)
                .ok_or_else(|| format!("unknown {label} account {code}"))?;
            if account.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::P {
                return Err(format!("{label} account {code} must have type P").into());
            }
        }
    }
    if payable.annex_type == "P" && !annex_keys.contains(&("P".to_owned(), provider.clone())) {
        return Err("payable account requires a valid provider annex".into());
    }

    let net = positive_amount(&header["net_amount"], "net_amount")?;
    let igv = nonnegative_amount(&header["igv_amount"], "igv_amount")?;
    let isc = nonnegative_amount(&header["isc_amount"], "isc_amount")?;
    let total = positive_amount(&header["total_amount"], "total_amount")?;
    let detail_total = details.iter().try_fold(0i128, |sum, row| {
        let amount = positive_amount(&row["amount"], "detail amount")?;
        let total = sum
            .checked_add(amount)
            .ok_or_else(|| Box::<dyn Error>::from("purchase detail total overflow"))?;
        Ok::<_, Box<dyn Error>>(total)
    })?;
    let calculated_total = net
        .checked_add(igv)
        .and_then(|value| value.checked_add(isc))
        .ok_or("purchase total overflow")?;
    let detail_total_expected = if igv_creditable {
        net
    } else {
        net.checked_add(igv)
            .ok_or("purchase detail total overflow")?
    };
    if detail_total != detail_total_expected {
        return Err(if igv_creditable {
            "expense and asset detail amounts must equal net_amount"
        } else {
            "CTMOVF09 expense and asset detail amounts must equal net_amount + igv_amount"
        }
        .into());
    }
    if calculated_total != total {
        return Err("total_amount must equal net_amount + igv_amount + isc_amount".into());
    }
    if isc > 0 && isc_account.is_empty() {
        return Err("configure an ISC account before entering an ISC amount".into());
    }
    for field in ["igv_rate", "tax_rate"] {
        if !header[field].is_empty() {
            let rate = crate::contabilidad::tipo_cambio::rate_units(&header[field])?;
            if rate > 100 * crate::contabilidad::tipo_cambio::RATE_SCALE {
                return Err(format!("{field} cannot exceed 100").into());
            }
        }
    }
    if !header["deduction_date"].is_empty() && !comprobantes::valid_date(&header["deduction_date"])
    {
        return Err("deduction_date must be a valid YYYY-MM-DD date".into());
    }
    let deduction_amount = if header["deduction_amount"].is_empty() {
        0
    } else {
        nonnegative_amount(&header["deduction_amount"], "deduction_amount")?
    };
    let detraction_entered = !header["deduction_number"].is_empty()
        || !header["deduction_date"].is_empty()
        || deduction_amount > 0;
    if detraction_entered && !detraction_enabled {
        return Err("Table 93 PUDETRA must be enabled to enter purchase detractions".into());
    }
    if deduction_amount > 0 && header["deduction_number"].is_empty() {
        return Err("deduction_number is required when deduction_amount is positive".into());
    }
    if header["deduction_number"].chars().count() > 20 {
        return Err("deduction_number cannot exceed twenty characters".into());
    }
    if !header["deduction_number"].is_empty() && header["deduction_date"].is_empty() {
        return Err("deduction_date is required when deduction_number is supplied".into());
    }
    let detraction_minimum_mn = if settings["detraction_minimum"].is_empty() {
        0
    } else {
        cents(&settings["detraction_minimum"])?
    };
    let detraction_minimum = if currency == "US"
        && detraction_minimum_mn > 0
        && !header["deduction_number"].is_empty()
    {
        let rate = conversion_rate
            .ok_or("US-currency detraction threshold requires a resolved exchange rate")?;
        comprobantes::conversion::minimum_mn_to_us(detraction_minimum_mn, rate)?
    } else {
        detraction_minimum_mn
    };
    let post_detraction =
        !header["deduction_number"].is_empty() && total > detraction_minimum && igv > 0;
    let detraction_amount = if post_detraction {
        if settings["detraction_account"].is_empty() {
            return Err("configure the detraction account before posting a detraction".into());
        }
        if !document_types.contains_key(&settings["detraction_document"]) {
            return Err(format!(
                "configure detraction document {} in Table 06 before posting a detraction",
                settings["detraction_document"]
            )
            .into());
        }
        deduction_amount
    } else {
        0
    };
    if header["tax_rate_type"].is_empty()
        && (!header["tax_rate"].is_empty() || !header["tax_base"].is_empty())
    {
        return Err("tax_rate_type is required when tax_rate or tax_base is supplied".into());
    }
    if !header["tax_base"].is_empty() {
        nonnegative_amount(&header["tax_base"], "tax_base")?;
    }
    for field in ["memo", "detail_memo"] {
        if !header[field].is_empty()
            && (header[field].chars().count() > 30 || header[field].chars().any(char::is_control))
        {
            return Err(format!("{field} must contain at most thirty printable characters").into());
        }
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
    for field in JOURNAL_PURCHASE_FIELDS {
        if !journal_headers.iter().any(|header| header == field) {
            return Err(format!(
                "journal is missing {field}; run {module_name} preparar-journal first"
            )
            .into());
        }
    }
    let mut columns = HashMap::new();
    for (index, name) in journal_headers.iter().enumerate() {
        columns.insert(name.to_owned(), index);
    }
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
    let header = header_with_values(header, provider_name, ruc, &settings)?;
    validate_header_tax_rate_code(&header, general_table_codes)?;
    let voucher_description = if header["memo"].is_empty() {
        automatic_voucher_description(&header)
    } else {
        header["memo"].clone()
    };
    let mut output_headers = journal_headers.clone();
    output_headers.push_field("voucher_description");
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&output_headers)?;
    let mut generated = Vec::new();
    if igv_creditable && igv > 0 {
        generated.push((
            igv_account,
            tax_side,
            igv,
            header["igv_annex"].as_str(),
            "IGV",
        ));
    }
    if isc > 0 {
        generated.push((
            isc_account,
            tax_side,
            isc,
            header["isc_annex"].as_str(),
            "ISC",
        ));
    }
    if total > 0 {
        generated.push((
            payable_account.as_str(),
            payable_side,
            total,
            "",
            "PROVISION",
        ));
    }
    if post_detraction {
        let detraction_side = if matches!(header["document_type"].as_str(), "NA" | "PA") {
            "D"
        } else {
            settings["detraction_side"].as_str()
        };
        generated.push((
            settings["detraction_account"].as_str(),
            detraction_side,
            detraction_amount,
            "",
            "DETRACCION",
        ));
        generated.push((
            payable_account.as_str(),
            tax_side,
            detraction_amount,
            "",
            "DETRACCION_OFFSET",
        ));
    }

    let mut sequence = 1usize;
    for (account, side, amount, annex, label) in generated {
        let mut fields = Row::new();
        fields.insert("account".to_owned(), account.to_owned());
        fields.insert("side".to_owned(), side.to_owned());
        fields.insert("amount".to_owned(), money(amount));
        fields.insert("annex".to_owned(), annex.to_owned());
        let movement_memo = if header["detail_memo"].is_empty() {
            automatic_movement_memo(&header)
        } else {
            header["detail_memo"].clone()
        };
        fields.insert("memo".to_owned(), movement_memo);
        if label == "PROVISION" {
            for field in [
                "document_type",
                "document_number",
                "document_date",
                "due_date",
            ] {
                fields.insert(field.to_owned(), header[field].clone());
            }
        } else if label == "DETRACCION" {
            fields.insert(
                "document_type".to_owned(),
                settings["detraction_document"].clone(),
            );
            fields.insert(
                "document_number".to_owned(),
                header["deduction_number"].clone(),
            );
            fields.insert("document_date".to_owned(), header["deduction_date"].clone());
            fields.insert("due_date".to_owned(), header["due_date"].clone());
            if account_settings
                .get(account)
                .is_some_and(|account| account.annex_type == "P")
            {
                fields.insert("annex".to_owned(), provider.clone());
            }
        } else if label == "DETRACCION_OFFSET" {
            fields.insert("document_type".to_owned(), header["document_type"].clone());
            fields.insert(
                "document_number".to_owned(),
                header["document_number"].clone(),
            );
            fields.insert("document_date".to_owned(), header["document_date"].clone());
            fields.insert("due_date".to_owned(), header["due_date"].clone());
            if account_settings
                .get(account)
                .is_some_and(|account| account.annex_type == "P")
            {
                fields.insert("annex".to_owned(), provider.clone());
            }
        }
        let mut row = make_line(
            &columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &document_types,
            &document_types,
            &cost_centers,
            &areas,
            general_table_codes,
            &header,
            &fields,
            &date,
            &subjournal,
            &voucher,
            currency,
            side,
            &sequence,
            true,
            false,
        )?;
        if matches!(label, "PROVISION" | "DETRACCION" | "DETRACCION_OFFSET") {
            for field in ["document_type", "document_number", "document_date"] {
                set_required(&columns, &mut row, field, &fields[field])?;
            }
            set_optional(
                &columns,
                &mut row,
                "due_date",
                fields.get("due_date").map(String::as_str).unwrap_or(""),
            )?;
        }
        row.push(voucher_description.clone());
        writer.write_record(row)?;
        sequence += 1;
    }
    for detail in &details {
        if detail["side"] != *tax_side {
            return Err(format!(
                "detail side must match document type {document_type} side {tax_side}"
            )
            .into());
        }
        let detail_account = account_settings
            .get(&detail["account"])
            .ok_or_else(|| format!("unknown account {}", detail["account"]))?;
        if !matches!(
            detail_account.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::G
        ) {
            return Err(format!(
                "purchase detail account {} must be an asset or expense account",
                detail["account"]
            )
            .into());
        }
        for field in ["due_date", "document_date", "document_reference_2_date"] {
            if !detail[field].is_empty() && !comprobantes::valid_date(&detail[field]) {
                return Err(format!("detail {field} must be a valid YYYY-MM-DD date").into());
            }
        }
        if !detail["memo"].is_empty()
            && (detail["memo"].chars().count() > 30 || detail["memo"].chars().any(char::is_control))
        {
            return Err("detail memo must contain at most thirty printable characters".into());
        }
        let mut row = make_line(
            &columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &document_types,
            &document_types,
            &cost_centers,
            &areas,
            general_table_codes,
            &header,
            detail,
            &date,
            &subjournal,
            &voucher,
            currency,
            tax_side,
            &sequence,
            false,
            false,
        )?;
        row.push(voucher_description.clone());
        writer.write_record(row)?;
        sequence += 1;
    }
    writer.flush()?;
    Ok(())
}

pub(crate) fn make_line(
    columns: &HashMap<String, usize>,
    headers: &csv::StringRecord,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annexes: &HashSet<(String, String)>,
    document_types: &BTreeMap<String, String>,
    bank_document_types: &BTreeMap<String, String>,
    cost_centers: &BTreeMap<String, String>,
    areas: &BTreeMap<String, String>,
    general_table_codes: Option<&tablas_generales::CodeCatalog>,
    header: &Row,
    detail: &Row,
    date: &str,
    subjournal: &str,
    voucher: &str,
    currency: &str,
    expected_side: &str,
    sequence: &usize,
    generated_line: bool,
    allow_bank_reconciliation: bool,
) -> Result<Vec<String>, Box<dyn Error>> {
    let account_code = detail
        .get("account")
        .filter(|value| !value.is_empty())
        .ok_or("detail account is required")?;
    let account = accounts
        .get(account_code)
        .ok_or_else(|| format!("unknown account {account_code}"))?;
    if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        || account.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico
    {
        return Err(format!("account {account_code} cannot be entered manually").into());
    }
    if account.bank_reconciliation && !allow_bank_reconciliation {
        return Err(format!(
            "bank-reconciliation account {account_code} is not supported by CTMOVI09"
        )
        .into());
    }
    if detail.get("side").map(String::as_str) != Some(expected_side) {
        return Err(format!("detail side must be {expected_side}").into());
    }
    let mut row = vec![String::new(); headers.len()];
    for (field, value) in [
        ("date", date),
        ("subjournal", subjournal),
        ("voucher", voucher),
        ("currency", currency),
        ("account", account_code),
        ("side", expected_side),
        (
            "amount",
            detail.get("amount").map(String::as_str).unwrap_or(""),
        ),
    ] {
        set_required(columns, &mut row, field, value)?;
    }
    if columns.contains_key("sequence") {
        set_required(columns, &mut row, "sequence", &sequence.to_string())?;
    }

    let payable_line = account_code.as_str() == header["payable_account"].as_str();
    let memo = detail
        .get("memo")
        .filter(|value| !value.is_empty())
        .or_else(|| header.get("detail_memo").filter(|value| !value.is_empty()))
        .cloned()
        .unwrap_or_else(|| automatic_movement_memo(header));
    set_optional(columns, &mut row, "memo", &memo)?;

    for (field, enabled) in [
        ("cost_center", account.requires_cost_center),
        ("area", account.requires_area),
    ] {
        let value = detail
            .get(field)
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| {
                (payable_line && enabled)
                    .then(|| header.get(field).map(String::as_str).unwrap_or(""))
            })
            .unwrap_or("");
        if enabled {
            if value.is_empty() {
                return Err(format!("account {account_code} requires {field}").into());
            }
            let known = if field == "cost_center" {
                cost_centers.contains_key(value)
            } else {
                areas.contains_key(value)
            };
            if !known {
                return Err(format!("account {account_code} uses unknown {field} {value}").into());
            }
            set_required(columns, &mut row, field, value)?;
        } else if !generated_line && detail.get(field).is_some_and(|value| !value.is_empty()) {
            return Err(format!("account {account_code} is not configured for {field}").into());
        }
    }

    let annex = detail.get("annex").map(String::as_str).unwrap_or("");
    if !account.annex_type.is_empty() {
        let annex = if annex.is_empty() && account.annex_type == "P" && payable_line {
            header["provider"].as_str()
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
    } else if !generated_line && !annex.is_empty() {
        return Err(format!("account {account_code} is not configured for annex").into());
    }

    let reference_annex = preferred_value(detail, header, "reference_annex");
    if !account.reference_annex_type.is_empty() {
        let reference_annex = if reference_annex.is_empty() && account.reference_annex_type == "P" {
            header["provider"].as_str()
        } else {
            reference_annex
        };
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
    } else if !generated_line
        && detail
            .get("reference_annex")
            .is_some_and(|value| !value.is_empty())
    {
        return Err(format!("account {account_code} is not configured for reference_annex").into());
    }
    if account.requires_document_reference {
        for field in ["document_type", "document_number", "document_date"] {
            let value = preferred_value(detail, header, field);
            if value.is_empty() {
                return Err(format!("account {account_code} requires {field}").into());
            }
            set_required(columns, &mut row, field, value)?;
        }
        let (doc_type, doc_number, doc_date) = required_reference(&row, columns, account_code)?;
        let reference_types = if account.bank_reconciliation {
            bank_document_types
        } else {
            document_types
        };
        if !reference_types.contains_key(doc_type)
            || !comprobantes::valid_date(doc_date)
            || doc_number.is_empty()
        {
            return Err(
                format!("account {account_code} requires a valid document reference").into(),
            );
        }
    } else if !generated_line
        && ["document_type", "document_number", "document_date"]
            .iter()
            .any(|field| detail.get(*field).is_some_and(|value| !value.is_empty()))
    {
        return Err(
            format!("account {account_code} is not configured for document reference").into(),
        );
    }
    if account.requires_due_date {
        let due_date = preferred_value(detail, header, "due_date");
        if due_date.is_empty() {
            return Err(format!("account {account_code} requires due_date").into());
        }
        set_required(columns, &mut row, "due_date", due_date)?;
        let due = value_from_row(&row, columns, "due_date");
        if !comprobantes::valid_date(due) {
            return Err(format!("account {account_code} requires a valid due date").into());
        }
    } else if !generated_line
        && detail
            .get("due_date")
            .is_some_and(|value| !value.is_empty())
    {
        return Err(format!("account {account_code} is not configured for due_date").into());
    }
    if account.requires_document_reference_2 {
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
        let (doc_type, doc_number, doc_date) = (
            value_from_row(&row, columns, "document_reference_2_type"),
            value_from_row(&row, columns, "document_reference_2_number"),
            value_from_row(&row, columns, "document_reference_2_date"),
        );
        let reference_types = if account.bank_reconciliation {
            bank_document_types
        } else {
            document_types
        };
        if !reference_types.contains_key(doc_type)
            || doc_number.is_empty()
            || !comprobantes::valid_date(doc_date)
        {
            return Err(format!(
                "account {account_code} requires a valid second document reference"
            )
            .into());
        }
    } else if !generated_line
        && [
            "document_reference_2_type",
            "document_reference_2_number",
            "document_reference_2_date",
        ]
        .iter()
        .any(|field| detail.get(*field).is_some_and(|value| !value.is_empty()))
    {
        return Err(format!(
            "account {account_code} is not configured for second document reference"
        )
        .into());
    }
    if account.requires_payment_method {
        let payment_method = preferred_value(detail, header, "payment_method");
        if payment_method.is_empty() {
            return Err(format!("account {account_code} requires a payment method").into());
        }
        set_required(columns, &mut row, "payment_method", payment_method)?;
    } else if !generated_line
        && detail
            .get("payment_method")
            .is_some_and(|value| !value.is_empty())
    {
        return Err(format!("account {account_code} is not configured for payment_method").into());
    }
    if let Some(rate_type) = account.tax_rate_type {
        if columns.get("tax_rate_type").is_none() {
            return Err("journal is missing tax_rate_type required by the selected account".into());
        }
        let tax_rate_type = detail
            .get("account_tax_rate_type")
            .filter(|value| !value.is_empty())
            .map(String::as_str)
            .or_else(|| {
                generated_line.then(|| {
                    header
                        .get("tax_rate_type")
                        .map(String::as_str)
                        .unwrap_or("")
                })
            })
            .unwrap_or("");
        if tax_rate_type.is_empty() {
            return Err(format!("account {account_code} requires tax_rate_type").into());
        }
        let table = rate_type.table_code();
        let tables = general_table_codes.ok_or_else(|| {
            format!("tax rate codes require a general-tables CSV containing Table {table}")
        })?;
        if !tables.has_table(table) {
            return Err(format!(
                "tax rate codes require a general-tables CSV containing Table {table}"
            )
            .into());
        }
        if !tables.contains(table, tax_rate_type) {
            return Err(format!("unknown Table {table} tax rate {tax_rate_type}").into());
        }
        set_required(columns, &mut row, "tax_rate_type", tax_rate_type)?;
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
            tables.table_29_rate(tax_rate_type)?
        } else {
            return Err(
                format!("account_tax_rate is required for Table 28 code {tax_rate_type}").into(),
            );
        };
        let rate_units = crate::contabilidad::tipo_cambio::rate_units(&rate)?;
        if rate_units > 100 * crate::contabilidad::tipo_cambio::RATE_SCALE {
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
    } else if !generated_line
        && [
            "account_tax_rate_type",
            "account_tax_rate",
            "account_tax_base",
        ]
        .iter()
        .any(|field| detail.get(*field).is_some_and(|value| !value.is_empty()))
    {
        return Err(format!("account {account_code} is not configured for tax_rate_type").into());
    }

    for (target, source) in JOURNAL_PURCHASE_FIELDS.iter().zip([
        "ruc",
        "provider_name",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "net_amount",
        "igv_amount",
        "igv_rate",
        "isc_amount",
        "total_amount",
        "deduction_number",
        "deduction_date",
        "deduction_amount",
        "tax_rate_type",
        "tax_rate",
        "tax_base",
    ]) {
        set_required(columns, &mut row, target, &header[source])?;
    }
    Ok(row)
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
        "purchase tax-rate codes require a general-tables CSV containing Table 28 or Table 29",
    )?;
    if !tables.contains("28", code) && !tables.contains("29", code) {
        return Err(format!("unknown Table 28 or Table 29 tax rate {code}").into());
    }
    Ok(())
}

fn header_with_values(
    mut header: Row,
    provider_name: String,
    ruc: String,
    settings: &Row,
) -> Result<Row, Box<dyn Error>> {
    header.insert("provider_name".to_owned(), provider_name);
    header.insert("ruc".to_owned(), ruc);
    if header["igv_rate"].is_empty() {
        header.insert("igv_rate".to_owned(), settings["igv_rate"].clone());
    }
    if header["reference_annex"].is_empty() {
        header.insert(
            "reference_annex".to_owned(),
            settings["reference_annex"].clone(),
        );
    }
    for field in PURCHASE_HEADERS {
        if !header.contains_key(field) {
            return Err(format!("purchase header is missing {field}").into());
        }
    }
    Ok(header)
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

pub(crate) fn automatic_movement_memo(header: &HashMap<String, String>) -> String {
    automatic_memo_identity(header).chars().take(30).collect()
}

fn automatic_voucher_description(header: &Row) -> String {
    automatic_movement_memo(header)
}

fn automatic_memo_identity(header: &Row) -> String {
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
    format!(
        "{}, {} {}",
        header["provider_name"], document_type, document_number
    )
}

pub(crate) fn read_purchase_settings(path: &Path) -> Result<Row, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy_schema = headers.iter().eq(LEGACY_PURCHASE_SETTINGS.iter().copied());
    let legacy_detraction_schema = headers.iter().eq([
        "generic_supplier",
        "isc_account",
        "igv_account",
        "igv_rate",
        "cash_igv_account",
        "reference_annex",
        "perception_account",
        "detraction_account",
        "detraction_document",
        "detraction_minimum",
    ]);
    let legacy_current_schema = headers.iter().eq([
        "generic_supplier",
        "isc_account",
        "igv_account",
        "igv_rate",
        "cash_igv_account",
        "reference_annex",
        "perception_account",
        "detraction_account",
        "detraction_document",
        "detraction_minimum",
        "detraction_side",
    ]);
    if !legacy_schema
        && !legacy_detraction_schema
        && !legacy_current_schema
        && headers.iter().ne(PURCHASE_SETTINGS.iter().copied())
    {
        return Err(format!(
            "{} columns must be {}",
            path.display(),
            PURCHASE_SETTINGS.join(",")
        )
        .into());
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
        let mut row: Vec<_> = record.iter().map(str::to_owned).collect();
        if legacy_schema {
            row.extend([
                String::new(),
                String::new(),
                "0.00".to_owned(),
                String::new(),
                String::new(),
            ]);
        } else if legacy_detraction_schema {
            row.push(if row[7].trim().is_empty() {
                String::new()
            } else {
                "H".to_owned()
            });
            row.push(String::new());
        } else if legacy_current_schema {
            row.push(String::new());
        }
        rows.push(row);
    }
    if rows.len() != 1 {
        return Err("purchase settings must contain exactly one row".into());
    }
    let settings = map_row(&PURCHASE_SETTINGS, rows.remove(0));
    let detraction_minimum = if settings["detraction_minimum"].is_empty() {
        0
    } else {
        cents(&settings["detraction_minimum"])?
    };
    if detraction_minimum < 0 {
        return Err("detraction_minimum cannot be negative".into());
    }
    if settings["detraction_account"].is_empty() {
        if !settings["detraction_document"].is_empty()
            || !settings["detraction_side"].is_empty()
            || detraction_minimum != 0
        {
            return Err(
                "detraction account is required when detraction settings are supplied".into(),
            );
        }
    } else if settings["detraction_document"].is_empty()
        || settings["detraction_document"].len() > 2
        || !settings["detraction_document"]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
        || !matches!(settings["detraction_side"].as_str(), "D" | "H")
        || settings["detraction_minimum"].is_empty()
    {
        return Err("detraction settings require a document, side, and minimum amount".into());
    }
    Ok(settings)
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
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}

fn read_purchase_details(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(DETAIL_HEADERS.iter().copied());
    let extended = headers.iter().eq(DETAIL_HEADERS
        .iter()
        .chain(DETAIL_TAX_FIELDS.iter())
        .copied());
    if !legacy && !extended {
        let mut extended_headers = DETAIL_HEADERS.to_vec();
        extended_headers.extend(DETAIL_TAX_FIELDS);
        return Err(format!(
            "{} columns must be {} or {}",
            path.display(),
            DETAIL_HEADERS.join(","),
            extended_headers.join(",")
        )
        .into());
    }
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "{} row {} has a different number of columns than its header",
                path.display(),
                index + 2
            )
            .into());
        }
        let mut row: Row = headers
            .iter()
            .zip(record.iter())
            .map(|(field, value)| (field.to_owned(), clean(value)))
            .collect();
        for field in DETAIL_TAX_FIELDS {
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
        .map(|(header, value)| {
            (
                (*header).to_owned(),
                if value == "-" { String::new() } else { value },
            )
        })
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

fn load_annex_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    load_annex_field(data, "name")
}

fn load_annex_rucs(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    load_annex_field(data, "ruc")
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
        if row.get(kind) == Some("P") {
            fields.insert(row[code].to_owned(), row[value].to_owned());
        }
    }
    Ok(fields)
}

fn positive_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    let amount = cents(value).map_err(|error| format!("{label}: {error}"))?;
    if amount <= 0 {
        return Err(format!("{label} must be greater than zero").into());
    }
    Ok(amount)
}

fn nonnegative_amount(value: &str, label: &str) -> Result<i128, Box<dyn Error>> {
    let amount = cents(value).map_err(|error| format!("{label}: {error}"))?;
    if amount < 0 {
        return Err(format!("{label} cannot be negative").into());
    }
    Ok(amount)
}

fn set_required(
    columns: &HashMap<String, usize>,
    row: &mut [String],
    name: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    let index = columns
        .get(name)
        .ok_or_else(|| format!("journal is missing {name} column"))?;
    row[*index] = value.to_owned();
    Ok(())
}

fn set_optional(
    columns: &HashMap<String, usize>,
    row: &mut [String],
    name: &str,
    value: &str,
) -> Result<(), Box<dyn Error>> {
    if let Some(index) = columns.get(name) {
        row[*index] = value.to_owned();
    } else if !value.is_empty() {
        return Err(format!("journal is missing {name} needed by the purchase entry").into());
    }
    Ok(())
}

fn value_from_row<'a>(row: &'a [String], columns: &HashMap<String, usize>, name: &str) -> &'a str {
    columns
        .get(name)
        .map(|index| row[*index].as_str())
        .unwrap_or("")
}

fn preferred_value<'a>(detail: &'a Row, header: &'a Row, field: &str) -> &'a str {
    detail
        .get(field)
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .unwrap_or_else(|| header.get(field).map(String::as_str).unwrap_or(""))
}

fn required_reference<'a>(
    row: &'a [String],
    columns: &HashMap<String, usize>,
    account: &str,
) -> Result<(&'a str, &'a str, &'a str), Box<dyn Error>> {
    let values = (
        value_from_row(row, columns, "document_type"),
        value_from_row(row, columns, "document_number"),
        value_from_row(row, columns, "document_date"),
    );
    if values.0.is_empty() || values.1.is_empty() || values.2.is_empty() {
        return Err(format!("account {account} requires a document reference").into());
    }
    Ok(values)
}
