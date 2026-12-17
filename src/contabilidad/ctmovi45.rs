use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{
    anexos, comprobantes, ctmovi09, plan_de_cuentas, subdiarios, tablas_generales, tipos_documento,
};
use crate::vouchers::column;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const PURCHASE_ACCOUNTS: [&str; 2] = ["account", "currency"];
const PURCHASE_DOCUMENTS: [&str; 3] = ["document_type", "side", "requires_due_date"];
const PURCHASE_SUBJOURNALS: [&str; 4] = [
    "subjournal",
    "purchase_column",
    "pdb_destination",
    "external_purchase",
];
const HEADER_FIELDS: [&str; 18] = [
    "date",
    "voucher",
    "subjournal",
    "currency",
    "cancellation_account",
    "cancellation_annex",
    "cancellation_cost_center",
    "cancellation_area",
    "cancellation_due_date",
    "cancellation_reference_annex",
    "cancellation_document_type",
    "cancellation_document_number",
    "cancellation_document_date",
    "cancellation_document_reference_2_type",
    "cancellation_document_reference_2_number",
    "cancellation_document_reference_2_date",
    "cancellation_payment_method",
    "cancellation_memo",
];
const CASH_PURCHASE_HEADERS: [&str; 35] = [
    "account",
    "unaffected_account",
    "provider",
    "ruc",
    "provider_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "document_currency",
    "purchase_column",
    "taxable_base",
    "unaffected_base",
    "igv_amount",
    "perception_amount",
    "total_paid",
    "igv_rate",
    "account_tax_rate_type",
    "igv_annex",
    "reference_annex",
    "cost_center",
    "area",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "payment_method",
    "memo",
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
    "icbper_account",
    "icbper_amount",
    "other_tax_account",
    "other_tax_amount",
];
const DETAIL_HEADERS: [&str; 17] = [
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
const DETAIL_TAX_HEADERS: [&str; 19] = [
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
    "tax_rate",
    "tax_base",
];
const CASH_PURCHASE_FIELDS: [&str; 16] = [
    "cash_purchase_register_column",
    "cash_purchase_taxable_base",
    "cash_purchase_unaffected_base",
    "cash_purchase_subtotal",
    "cash_purchase_perception",
    "cash_purchase_total_paid",
    "cash_purchase_cost_center",
    "cash_purchase_area",
    "cash_purchase_document_currency",
    "cash_purchase_conversion_type",
    "cash_purchase_exchange_rate",
    "cash_purchase_exchange_date",
    "cash_purchase_rate_selection",
    "cash_purchase_icbper_amount",
    "cash_purchase_other_tax_amount",
    "cash_purchase_provider",
];
const LEGACY_CASH_PURCHASE_FIELD_COUNT: usize = 13;

type Row = HashMap<String, String>;

pub fn preparar_journal(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut prepared = Vec::new();
    ctmovi09::preparar_journal(path, &mut prepared)?;
    let mut reader = csv::Reader::from_reader(prepared.as_slice());
    let mut headers = reader.headers()?.clone();
    let existing: HashSet<_> = headers.iter().map(str::to_owned).collect();
    if CASH_PURCHASE_FIELDS
        .iter()
        .any(|field| existing.contains(*field))
    {
        return Err("journal already has CTMOVI45 purchase-register columns".into());
    }
    let original_len = headers.len();
    for field in CASH_PURCHASE_FIELDS {
        headers.push_field(field);
    }
    let mut writer = csv::Writer::from_writer(&mut out);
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

pub fn generar_con_catalogos_contado(
    purchase_accounts_path: &Path,
    purchase_documents_path: &Path,
    purchase_subjournals_path: &Path,
    unaffected_accounts_path: &Path,
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    cost_centers_path: &Path,
    areas_path: &Path,
    journal_path: &Path,
    header_path: &Path,
    purchases_path: &Path,
    details_path: &Path,
    rates_path: Option<&Path>,
    general_tables_path: Option<&Path>,
    other_tax_accounts_path: Option<&Path>,
    cash_purchase_subjournals_path: Option<&Path>,
    cash_purchase_accounts_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let general_table_codes = general_tables_path
        .map(fs::read)
        .transpose()?
        .map(|data| tablas_generales::load_code_catalog(&data))
        .transpose()?;
    let purchase_accounts = read_catalog(purchase_accounts_path, &PURCHASE_ACCOUNTS)?;
    let purchase_documents = read_catalog(purchase_documents_path, &PURCHASE_DOCUMENTS)?;
    let purchase_subjournals = read_catalog(purchase_subjournals_path, &PURCHASE_SUBJOURNALS)?;
    let cash_purchase_subjournals = cash_purchase_subjournals_path
        .map(read_cash_purchase_subjournals)
        .transpose()?;
    let cash_purchase_accounts = cash_purchase_accounts_path
        .map(|path| read_catalog(path, &["account"]))
        .transpose()?;
    let unaffected_accounts = read_catalog(unaffected_accounts_path, &["account"])?;
    let other_tax_accounts = other_tax_accounts_path
        .map(|path| read_catalog(path, &["account"]))
        .transpose()?
        .unwrap_or_default();
    unique_key(&purchase_accounts, "purchase accounts")?;
    unique_key(&purchase_documents, "purchase document types")?;
    unique_key(&purchase_subjournals, "purchase subjournals")?;
    if let Some(rows) = &cash_purchase_accounts {
        unique_key(rows, "cash-purchase accounts")?;
    }
    unique_key(&unaffected_accounts, "unaffected expense accounts")?;
    unique_key(&other_tax_accounts, "other-tax accounts")?;
    let settings = ctmovi09::read_purchase_settings(settings_path)?;
    let (header, has_voucher_description) = read_cash_purchase_header(header_path)?;
    let purchases = read_cash_purchase_documents(purchases_path)?;
    let details = read_cash_purchase_details(details_path)?;
    if purchases.is_empty() {
        return Err("cash-purchase documents must contain at least one row".into());
    }

    let date = &header["date"];
    let voucher = &header["voucher"];
    let subjournal = &header["subjournal"];
    let currency = &header["currency"];
    if !comprobantes::valid_date(date)
        || voucher.trim().is_empty()
        || !matches!(currency.as_str(), "MN" | "US")
    {
        return Err("cash-purchase date, voucher, and MN/US currency are required".into());
    }
    if header["cancellation_account"].trim().is_empty() {
        return Err("cancellation_account is required".into());
    }
    validate_memo(&header["cancellation_memo"], "cancellation_memo")?;
    let configured_subjournal = purchase_subjournals
        .iter()
        .find(|row| row[0] == *subjournal)
        .ok_or_else(|| format!("subjournal {subjournal} is not configured for purchases"))?;
    if cash_purchase_subjournals
        .as_ref()
        .is_some_and(|subjournals| !subjournals.contains(subjournal))
    {
        return Err(format!("subjournal {subjournal} is not configured for cash purchases").into());
    }
    if configured_subjournal[1].is_empty() {
        return Err(format!("subjournal {subjournal} has no purchase-register column").into());
    }

    let account_data = fs::read(accounts_path)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_data = fs::read(annexes_path)?;
    let annex_keys = anexos::load_keys(&annex_data)?;
    let annex_names = load_annex_field(&annex_data, "name")?;
    let annex_rucs = load_annex_field(&annex_data, "ruc")?;
    let purchase_document_names = tipos_documento::load_names(document_types_path, "06")?;
    let bank_document_names = tipos_documento::load_names(document_types_path, "15")?;
    let subjournal_names = subdiarios::load_names(subjournals_path)?;
    if !subjournal_names.contains_key(subjournal) {
        return Err(format!("subjournal {subjournal} is missing from Table 02").into());
    }
    let cost_centers = super::centros_costo::load_centers(&fs::read(cost_centers_path)?)?;
    let areas = super::areas::load(&fs::read(areas_path)?)?;
    let igv_account = settings["cash_igv_account"].as_str();
    let perception_account = settings["perception_account"].as_str();
    let reference_annex_type = if settings["reference_annex_type"].is_empty() {
        "P"
    } else {
        settings["reference_annex_type"].as_str()
    };
    if settings["generic_supplier"].is_empty()
        || !annex_keys.contains(&("P".to_owned(), settings["generic_supplier"].clone()))
    {
        return Err(
            "purchase settings generic_supplier must identify a provider in annex type P".into(),
        );
    }
    if !settings["reference_annex"].is_empty()
        && !annex_keys.contains(&(
            reference_annex_type.to_owned(),
            settings["reference_annex"].clone(),
        ))
    {
        return Err(format!(
            "purchase settings reference_annex must identify a provider in annex type {reference_annex_type}"
        )
        .into());
    }
    let configured_igv_rate = crate::contabilidad::tipo_cambio::rate_units(&settings["igv_rate"])?;
    if configured_igv_rate > 100 * crate::contabilidad::tipo_cambio::RATE_SCALE {
        return Err("purchase settings igv_rate cannot exceed 100".into());
    }
    for (label, code) in [
        ("cash-purchase IGV", igv_account),
        ("perception", perception_account),
    ] {
        if !code.is_empty() {
            let account = account_settings
                .get(code)
                .ok_or_else(|| format!("unknown {label} account {code}"))?;
            if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
                return Err(format!("{label} account {code} cannot be a title account").into());
            }
        }
    }

    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let mut journal_headers = journal_reader.headers()?.clone();
    let mut journal_columns = HashMap::new();
    for (index, name) in journal_headers.iter().enumerate() {
        if name.is_empty() || journal_columns.insert(name.to_owned(), index).is_some() {
            return Err("journal has empty or duplicate columns".into());
        }
    }
    for field in &CASH_PURCHASE_FIELDS[..LEGACY_CASH_PURCHASE_FIELD_COUNT] {
        column(&journal_headers, field).map_err(|_| {
            format!("journal is missing {field}; run ctmovi45 preparar-journal first")
        })?;
    }
    for field in &CASH_PURCHASE_FIELDS[LEGACY_CASH_PURCHASE_FIELD_COUNT..] {
        if !journal_columns.contains_key(*field) {
            let index = journal_headers.len();
            journal_headers.push_field(field);
            journal_columns.insert((*field).to_owned(), index);
        }
    }
    for field in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ] {
        column(&journal_headers, field)?;
    }
    if journal_columns.contains_key("voucher_description") {
        return Err("voucher_description is reserved for voucher header metadata".into());
    }
    let voucher_description_column = if has_voucher_description {
        let index = journal_headers.len();
        journal_headers.push_field("voucher_description");
        journal_columns.insert("voucher_description".to_owned(), index);
        Some(index)
    } else {
        None
    };

    let mut generated = Vec::new();
    let mut common_side: Option<String> = None;
    let mut total_paid = 0i128;
    let mut first_provider: Option<String> = None;
    let mut providers_are_equal = true;
    for (index, purchase) in purchases.iter().enumerate() {
        let row_number = index + 2;
        let document_type = &purchase["document_type"];
        if document_type == "RH" {
            return Err(format!(
                "row {row_number}: honorarios receipts must use the honorarios workflow"
            )
            .into());
        }
        let document = purchase_documents
            .iter()
            .find(|row| row[0] == *document_type)
            .ok_or_else(|| format!("row {row_number}: document type {document_type} is not configured for purchases"))?;
        if !matches!(document[1].as_str(), "D" | "H") || !matches!(document[2].as_str(), "S" | "N")
        {
            return Err(format!(
                "row {row_number}: purchase document type {document_type} has invalid settings"
            )
            .into());
        }
        if common_side
            .as_deref()
            .is_some_and(|side| side != document[1])
        {
            return Err(
                "all cash-purchase documents in one voucher must have the same accounting side"
                    .into(),
            );
        }
        common_side.get_or_insert_with(|| document[1].clone());
        if !purchase_document_names.contains_key(document_type) {
            return Err(format!(
                "row {row_number}: document type {document_type} is missing from Table 06"
            )
            .into());
        }
        if purchase["document_number"].trim().is_empty()
            || !comprobantes::valid_date(&purchase["document_date"])
        {
            return Err(format!(
                "row {row_number}: document number and valid document date are required"
            )
            .into());
        }
        if !purchase["due_date"].is_empty() && !comprobantes::valid_date(&purchase["due_date"]) {
            return Err(
                format!("row {row_number}: due_date must be a valid YYYY-MM-DD date").into(),
            );
        }
        if document[2] == "S" && purchase["due_date"].is_empty() {
            return Err(format!(
                "row {row_number}: document type {document_type} requires a due date"
            )
            .into());
        }
        if !purchase["document_reference_2_date"].is_empty()
            && !comprobantes::valid_date(&purchase["document_reference_2_date"])
        {
            return Err(format!(
                "row {row_number}: document_reference_2_date must be a valid YYYY-MM-DD date"
            )
            .into());
        }
        validate_memo(&purchase["memo"], &format!("row {row_number}: memo"))?;
        if !purchase["igv_rate"].is_empty() {
            let rate = crate::contabilidad::tipo_cambio::rate_units(&purchase["igv_rate"])?;
            if rate > 100 * crate::contabilidad::tipo_cambio::RATE_SCALE {
                return Err(format!("row {row_number}: igv_rate cannot exceed 100").into());
            }
        }
        if !matches!(purchase["document_currency"].as_str(), "MN" | "US") {
            return Err(format!("row {row_number}: document_currency must be MN or US").into());
        }
        if purchase["purchase_column"] != configured_subjournal[1] {
            return Err(format!("row {row_number}: purchase_column must match subjournal {subjournal} configuration ({})", configured_subjournal[1]).into());
        }

        let expense_code = &purchase["account"];
        if let Some(cash_accounts) = &cash_purchase_accounts {
            if !cash_accounts.iter().any(|row| row[0] == *expense_code) {
                return Err(format!(
                    "row {row_number}: account {expense_code} is not configured for cash purchases"
                )
                .into());
            }
        } else {
            let configured_account = purchase_accounts
                .iter()
                .find(|row| row[0] == *expense_code)
                .ok_or_else(|| {
                    format!(
                        "row {row_number}: account {expense_code} is not configured for purchases"
                    )
                })?;
            if configured_account[1] != *currency {
                return Err(format!("row {row_number}: purchase account {expense_code} currency does not match voucher currency {currency}").into());
            }
        }
        let expense = account_settings
            .get(expense_code)
            .ok_or_else(|| format!("row {row_number}: unknown purchase account {expense_code}"))?;
        if !matches!(
            expense.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::G
        ) {
            return Err(format!("row {row_number}: purchase account {expense_code} must be an asset or expense account").into());
        }

        let provider = purchase["provider"].clone();
        if !annex_keys.contains(&("P".to_owned(), provider.clone())) {
            return Err(format!(
                "row {row_number}: provider {provider} is missing from annex type P"
            )
            .into());
        }
        let (provider_name, ruc) = if provider == settings["generic_supplier"] {
            let name = purchase["provider_name"].trim();
            let ruc = purchase["ruc"].trim_end();
            if name.is_empty() || !anexos::valid_ruc_or_dni(ruc) {
                return Err(format!(
                    "row {row_number}: generic supplier requires a name and an eleven-character RUC or DNI"
                )
                .into());
            }
            (name.to_owned(), ruc.to_owned())
        } else {
            let name = annex_names.get(&provider).ok_or_else(|| {
                format!("row {row_number}: provider {provider} is missing from annexes")
            })?;
            let annex_ruc = annex_rucs.get(&provider).map(String::as_str).unwrap_or("");
            if !purchase["provider_name"].is_empty() && purchase["provider_name"] != *name {
                return Err(format!(
                    "row {row_number}: provider name can only be entered for the generic supplier"
                )
                .into());
            }
            if !purchase["ruc"].is_empty() && purchase["ruc"] != annex_ruc {
                return Err(
                    format!("row {row_number}: provider RUC must match its P annex entry").into(),
                );
            }
            (name.clone(), annex_ruc.to_owned())
        };
        if !anexos::valid_ruc_or_dni(&ruc) {
            return Err(format!(
                "row {row_number}: provider RUC or DNI must contain eleven characters"
            )
            .into());
        }
        if provider_name.chars().count() > 40 || provider_name.chars().any(char::is_control) {
            return Err(format!(
                "row {row_number}: provider name must contain at most forty printable characters"
            )
            .into());
        }
        if let Some(previous) = &first_provider {
            providers_are_equal &= previous == &provider;
        } else {
            first_provider = Some(provider.clone());
        }
        let reference_annex = if purchase["reference_annex"].is_empty() {
            settings["reference_annex"].as_str()
        } else {
            purchase["reference_annex"].as_str()
        };
        if !reference_annex.is_empty()
            && !annex_keys.contains(&(reference_annex_type.to_owned(), reference_annex.to_owned()))
        {
            return Err(format!(
                "row {row_number}: reference_annex {reference_annex} is missing from annex type {reference_annex_type}"
            )
            .into());
        }

        let source_taxable = nonnegative_amount(&purchase["taxable_base"], "taxable_base")?;
        let source_unaffected =
            nonnegative_amount(&purchase["unaffected_base"], "unaffected_base")?;
        let source_igv = nonnegative_amount(&purchase["igv_amount"], "igv_amount")?;
        let source_perception =
            nonnegative_amount(&purchase["perception_amount"], "perception_amount")?;
        let source_icbper = nonnegative_amount(&purchase["icbper_amount"], "icbper_amount")?;
        let source_other_tax =
            nonnegative_amount(&purchase["other_tax_amount"], "other_tax_amount")?;
        let source_subtotal = source_taxable
            .checked_add(source_unaffected)
            .and_then(|value| value.checked_add(source_igv))
            .ok_or("cash-purchase subtotal overflow")?;
        let source_total = positive_amount(&purchase["total_paid"], "total_paid")?;
        let expected_source_total = source_subtotal
            .checked_add(source_perception)
            .and_then(|value| value.checked_add(source_icbper))
            .and_then(|value| value.checked_add(source_other_tax))
            .ok_or("cash-purchase total overflow")?;
        if source_total != expected_source_total {
            return Err(format!("row {row_number}: total_paid must equal taxable_base + unaffected_base + igv_amount + perception_amount + icbper_amount + other_tax_amount").into());
        }
        let mut purchase_input =
            convert_purchase(purchase, currency, date, subjournal, voucher, rates_path)
                .map_err(|error| format!("row {row_number}: {error}"))?;
        let taxable = nonnegative_amount(&purchase_input["taxable_base"], "taxable_base")?;
        let unaffected = nonnegative_amount(&purchase_input["unaffected_base"], "unaffected_base")?;
        let igv = nonnegative_amount(&purchase_input["igv_amount"], "igv_amount")?;
        let perception =
            nonnegative_amount(&purchase_input["perception_amount"], "perception_amount")?;
        let icbper = nonnegative_amount(&purchase_input["icbper_amount"], "icbper_amount")?;
        let other_tax =
            nonnegative_amount(&purchase_input["other_tax_amount"], "other_tax_amount")?;
        for (label, account_code, amount) in [
            ("ICBPER", purchase["icbper_account"].as_str(), source_icbper),
            (
                "other tax",
                purchase["other_tax_account"].as_str(),
                source_other_tax,
            ),
        ] {
            if amount == 0 {
                continue;
            }
            if account_code.is_empty() {
                return Err(format!(
                    "row {row_number}: {label} account is required when its amount is positive"
                )
                .into());
            }
            let account = account_settings.get(account_code).ok_or_else(|| {
                format!("row {row_number}: unknown {label} account {account_code}")
            })?;
            if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
                return Err(format!(
                    "row {row_number}: {label} account {account_code} cannot be a title account"
                )
                .into());
            }
            if label == "other tax" && !other_tax_accounts.iter().any(|row| row[0] == account_code)
            {
                return Err(format!(
                    "row {row_number}: other_tax_account {account_code} is not configured in other-tax accounts"
                )
                .into());
            }
        }
        let entered_subtotal = taxable
            .checked_add(unaffected)
            .and_then(|value| value.checked_add(igv))
            .ok_or("cash-purchase subtotal overflow")?;
        let entered_total = positive_amount(&purchase_input["total_paid"], "total_paid")?;
        total_paid = total_paid
            .checked_add(entered_total)
            .ok_or("cash-purchase total overflow")?;
        let expense_amount = taxable
            .checked_add(unaffected)
            .ok_or("cash-purchase expense amount overflow")?;
        let unaffected_code = &purchase["unaffected_account"];
        if unaffected > 0 {
            if unaffected_code.is_empty()
                || !unaffected_accounts
                    .iter()
                    .any(|row| row[0] == *unaffected_code)
            {
                return Err(format!("row {row_number}: unaffected_account must be selected from the unaffected expense accounts catalog").into());
            }
            let account = account_settings.get(unaffected_code).ok_or_else(|| {
                format!("row {row_number}: unknown unaffected expense account {unaffected_code}")
            })?;
            if !matches!(
                account.kind,
                crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                    | crate::contabilidad::plan_de_cuentas::TipoCuenta::G
            ) {
                return Err(format!("row {row_number}: unaffected expense account {unaffected_code} must be an asset or expense account").into());
            }
        } else if !unaffected_code.is_empty() {
            return Err(format!(
                "row {row_number}: unaffected_account must be empty when unaffected_base is zero"
            )
            .into());
        }
        if purchase_input["igv_rate"].is_empty() {
            purchase_input.insert("igv_rate".to_owned(), settings["igv_rate"].clone());
        }
        let purchase_header = purchase_header(
            date,
            voucher,
            subjournal,
            &purchase_input,
            provider_name,
            ruc,
            reference_annex,
            expense_amount,
            igv,
            entered_subtotal,
        );
        let cash_fields = cash_purchase_fields(&purchase_input, entered_subtotal)?;

        if taxable > 0 {
            let fields = make_generated_detail(
                expense_code,
                &document[1],
                taxable,
                &provider,
                &purchase_header,
            );
            generated.push((
                purchase_header.clone(),
                fields,
                document[1].clone(),
                true,
                false,
                Some(cash_fields.clone()),
            ));
        }
        if unaffected > 0 {
            let fields = make_generated_detail(
                unaffected_code,
                &document[1],
                unaffected,
                &provider,
                &purchase_header,
            );
            generated.push((
                purchase_header.clone(),
                fields,
                document[1].clone(),
                true,
                false,
                Some(cash_fields.clone()),
            ));
        }
        if igv > 0 {
            if igv_account.is_empty() {
                return Err("configure the cash-purchase IGV account before entering IGV".into());
            }
            let igv_annex = if purchase["igv_annex"].is_empty() {
                provider.as_str()
            } else {
                purchase["igv_annex"].as_str()
            };
            let mut fields =
                make_generated_detail(igv_account, &document[1], igv, igv_annex, &purchase_header);
            fields.insert("annex".to_owned(), igv_annex.to_owned());
            generated.push((
                purchase_header.clone(),
                fields,
                document[1].clone(),
                true,
                false,
                Some(cash_fields.clone()),
            ));
        }
        if perception > 0 {
            if perception_account.is_empty() {
                return Err(
                    "configure the purchase perception account before entering perception".into(),
                );
            }
            let fields = make_generated_detail(
                perception_account,
                &document[1],
                perception,
                &provider,
                &purchase_header,
            );
            generated.push((
                purchase_header.clone(),
                fields,
                document[1].clone(),
                true,
                false,
                Some(cash_fields.clone()),
            ));
        }
        for (account, amount) in [
            (purchase["icbper_account"].as_str(), icbper),
            (purchase["other_tax_account"].as_str(), other_tax),
        ] {
            if amount == 0 {
                continue;
            }
            let fields =
                make_generated_detail(account, &document[1], amount, &provider, &purchase_header);
            generated.push((
                purchase_header.clone(),
                fields,
                document[1].clone(),
                true,
                false,
                Some(cash_fields.clone()),
            ));
        }
    }

    let purchase_side =
        common_side.ok_or("cash-purchase documents must contain at least one row")?;
    let cancellation_side = if purchase_side == "D" { "H" } else { "D" };
    let cancellation_account = &header["cancellation_account"];
    let cancellation_header = empty_purchase_header(
        date,
        voucher,
        subjournal,
        if providers_are_equal {
            first_provider.as_deref().unwrap_or("")
        } else {
            ""
        },
    );
    let mut cancellation = Row::new();
    cancellation.insert("account".to_owned(), cancellation_account.clone());
    cancellation.insert("side".to_owned(), cancellation_side.to_owned());
    cancellation.insert("amount".to_owned(), money(total_paid));
    cancellation.insert("annex".to_owned(), header["cancellation_annex"].clone());
    cancellation.insert(
        "cost_center".to_owned(),
        header["cancellation_cost_center"].clone(),
    );
    cancellation.insert("area".to_owned(), header["cancellation_area"].clone());
    cancellation.insert(
        "due_date".to_owned(),
        header["cancellation_due_date"].clone(),
    );
    cancellation.insert(
        "reference_annex".to_owned(),
        header["cancellation_reference_annex"].clone(),
    );
    cancellation.insert(
        "document_type".to_owned(),
        header["cancellation_document_type"].clone(),
    );
    cancellation.insert(
        "document_number".to_owned(),
        header["cancellation_document_number"].clone(),
    );
    cancellation.insert(
        "document_date".to_owned(),
        header["cancellation_document_date"].clone(),
    );
    cancellation.insert(
        "document_reference_2_type".to_owned(),
        header["cancellation_document_reference_2_type"].clone(),
    );
    cancellation.insert(
        "document_reference_2_number".to_owned(),
        header["cancellation_document_reference_2_number"].clone(),
    );
    cancellation.insert(
        "document_reference_2_date".to_owned(),
        header["cancellation_document_reference_2_date"].clone(),
    );
    cancellation.insert(
        "payment_method".to_owned(),
        header["cancellation_payment_method"].clone(),
    );
    cancellation.insert(
        "memo".to_owned(),
        if header["cancellation_memo"].is_empty() {
            "CANCELACION COMPRAS CONTADO".to_owned()
        } else {
            header["cancellation_memo"].clone()
        },
    );
    generated.push((
        cancellation_header,
        cancellation,
        cancellation_side.to_owned(),
        false,
        true,
        None,
    ));

    let blank_header = empty_purchase_header(date, voucher, subjournal, "");
    for detail in details {
        let side = detail["side"].clone();
        if !matches!(side.as_str(), "D" | "H") {
            return Err("detail side must be D or H".into());
        }
        let amount = positive_amount(&detail["amount"], "detail amount")?;
        for field in ["due_date", "document_date", "document_reference_2_date"] {
            if !detail[field].is_empty() && !comprobantes::valid_date(&detail[field]) {
                return Err(format!("detail {field} must be a valid YYYY-MM-DD date").into());
            }
        }
        validate_memo(&detail["memo"], "detail memo")?;
        let mut detail = detail;
        let tax_rate = detail.get("tax_rate").cloned().unwrap_or_default();
        let tax_base = detail.get("tax_base").cloned().unwrap_or_default();
        if tax_rate.is_empty() != tax_base.is_empty() {
            return Err("detail tax_rate and tax_base must be supplied together".into());
        }
        if !tax_rate.is_empty() {
            if detail["account_tax_rate_type"].is_empty() {
                return Err("detail tax_rate and tax_base require account_tax_rate_type".into());
            }
            nonnegative_rate_units(&tax_rate)?;
            let base = nonnegative_amount(&tax_base, "detail tax_base")?;
            detail.insert("tax_base".to_owned(), money(base));
        }
        let mut fields = detail;
        fields.insert("amount".to_owned(), money(amount));
        let mut detail_header = blank_header.clone();
        detail_header.insert("tax_rate".to_owned(), tax_rate);
        detail_header.insert("tax_base".to_owned(), fields["tax_base"].clone());
        generated.push((detail_header, fields, side, false, true, None));
    }

    let mut lines = Vec::new();
    let mut debit = 0i128;
    let mut credit = 0i128;
    for (sequence, (line_header, fields, side, generated_line, allow_bank, cash_fields)) in
        generated.iter().enumerate()
    {
        let amount = cents(fields.get("amount").map(String::as_str).unwrap_or(""))?;
        match side.as_str() {
            "D" => debit = debit.checked_add(amount).ok_or("debit total overflow")?,
            "H" => credit = credit.checked_add(amount).ok_or("credit total overflow")?,
            _ => return Err("journal side must be D or H".into()),
        }
        let mut row = ctmovi09::make_line(
            &journal_columns,
            &journal_headers,
            &account_settings,
            &annex_keys,
            &purchase_document_names,
            &bank_document_names,
            &cost_centers,
            &areas,
            general_table_codes.as_ref(),
            line_header,
            fields,
            date,
            subjournal,
            voucher,
            currency,
            side,
            &(sequence + 1),
            *generated_line,
            *allow_bank,
        )?;
        if let Some(column) = voucher_description_column {
            row[column] = header["voucher_description"].clone();
        }
        if let Some(values) = cash_fields {
            for (name, value) in CASH_PURCHASE_FIELDS.iter().zip(values) {
                row[journal_columns[*name]] = value.clone();
            }
        }
        lines.push(row);
    }
    if debit != credit {
        return Err(format!(
            "cash-purchase journal is out of balance: debit {} versus credit {}",
            money(debit),
            money(credit)
        )
        .into());
    }
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(&journal_headers)?;
    for row in lines {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn purchase_header(
    date: &str,
    voucher: &str,
    subjournal: &str,
    purchase: &Row,
    provider_name: String,
    ruc: String,
    reference_annex: &str,
    net: i128,
    igv: i128,
    total: i128,
) -> Row {
    let mut header = empty_purchase_header(date, voucher, subjournal, &purchase["provider"]);
    for field in [
        "provider",
        "document_type",
        "document_number",
        "document_date",
        "due_date",
        "cost_center",
        "area",
        "document_reference_2_type",
        "document_reference_2_number",
        "document_reference_2_date",
        "payment_method",
        "memo",
        "igv_rate",
        "account_tax_rate_type",
        "igv_annex",
        "tax_rate_type",
        "tax_rate",
        "tax_base",
    ] {
        header.insert(
            field.to_owned(),
            purchase.get(field).cloned().unwrap_or_default(),
        );
    }
    header.insert("provider_name".to_owned(), provider_name);
    header.insert("ruc".to_owned(), ruc);
    header.insert("reference_annex".to_owned(), reference_annex.to_owned());
    header.insert("net_amount".to_owned(), money(net));
    header.insert("igv_amount".to_owned(), money(igv));
    header.insert("isc_amount".to_owned(), "0.00".to_owned());
    header.insert("total_amount".to_owned(), money(total));
    header.insert("igv_rate".to_owned(), purchase["igv_rate"].clone());
    header.insert("igv_annex".to_owned(), purchase["igv_annex"].clone());
    header.insert("reference_annex".to_owned(), reference_annex.to_owned());
    header.insert("deduction_number".to_owned(), String::new());
    header.insert("deduction_date".to_owned(), String::new());
    header.insert("deduction_amount".to_owned(), "0.00".to_owned());
    header
}

fn empty_purchase_header(date: &str, voucher: &str, subjournal: &str, provider: &str) -> Row {
    let mut row = Row::new();
    for field in [
        "payable_account",
        "provider",
        "provider_name",
        "ruc",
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
        "account_tax_rate_type",
        "tax_rate",
        "tax_base",
        "payment_method",
        "memo",
    ] {
        row.insert(field.to_owned(), String::new());
    }
    row.insert("date".to_owned(), date.to_owned());
    row.insert("voucher".to_owned(), voucher.to_owned());
    row.insert("subjournal".to_owned(), subjournal.to_owned());
    row.insert("provider".to_owned(), provider.to_owned());
    row
}

fn make_generated_detail(
    account: &str,
    side: &str,
    amount: i128,
    annex: &str,
    header: &Row,
) -> Row {
    let memo = if header["memo"].is_empty() {
        ctmovi09::automatic_movement_memo(header)
    } else {
        header["memo"].clone()
    };
    let mut row = Row::new();
    for (name, value) in [
        ("account", account.to_owned()),
        ("side", side.to_owned()),
        ("amount", money(amount)),
        ("annex", annex.to_owned()),
        ("cost_center", header["cost_center"].clone()),
        ("area", header["area"].clone()),
        ("due_date", header["due_date"].clone()),
        ("reference_annex", header["reference_annex"].clone()),
        ("document_type", header["document_type"].clone()),
        ("document_number", header["document_number"].clone()),
        ("document_date", header["document_date"].clone()),
        (
            "document_reference_2_type",
            header["document_reference_2_type"].clone(),
        ),
        (
            "document_reference_2_number",
            header["document_reference_2_number"].clone(),
        ),
        (
            "document_reference_2_date",
            header["document_reference_2_date"].clone(),
        ),
        ("payment_method", header["payment_method"].clone()),
        (
            "account_tax_rate_type",
            header["account_tax_rate_type"].clone(),
        ),
        ("memo", memo.chars().take(30).collect()),
    ] {
        row.insert(name.to_owned(), value);
    }
    row
}

fn convert_purchase(
    purchase: &Row,
    voucher_currency: &str,
    voucher_date: &str,
    subjournal: &str,
    voucher: &str,
    rates_path: Option<&Path>,
) -> Result<Row, Box<dyn Error>> {
    let document_currency = purchase["document_currency"].as_str();
    if !matches!(document_currency, "MN" | "US") {
        return Err("document_currency must be MN or US".into());
    }
    let kind = purchase["conversion_type"].as_str();
    let rate_path = matches!(kind, "M" | "V" | "F")
        .then_some(rates_path)
        .flatten();
    let conversion = comprobantes::conversion::seleccionar(
        kind,
        &purchase["rate_date"],
        &purchase["rate_selection"],
        &purchase["custom_rate"],
        rate_path,
    )?;
    if document_currency == voucher_currency {
        if conversion.is_some() {
            return Err(
                "conversion_type is only used when document_currency differs from voucher currency"
                    .into(),
            );
        }
        return Ok(with_conversion_metadata(
            purchase.clone(),
            document_currency,
        ));
    }
    let conversion = conversion.ok_or(
        "conversion_type is required when document_currency differs from voucher currency",
    )?;

    let amount_fields = [
        "taxable_base",
        "unaffected_base",
        "igv_amount",
        "perception_amount",
        "icbper_amount",
        "other_tax_amount",
    ];
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(["date", "subjournal", "voucher", "amount"])?;
    let mut included_fields = Vec::new();
    for field in amount_fields {
        let amount = nonnegative_amount(&purchase[field], field)?;
        if amount > 0 {
            included_fields.push(field);
            writer.write_record([voucher_date, subjournal, voucher, money(amount).as_str()])?;
        }
    }
    if included_fields.is_empty() {
        return Err("cash-purchase document has no positive amount to convert".into());
    }
    let converted = comprobantes::conversion::convertir_bytes(
        &writer.into_inner()?,
        document_currency,
        conversion,
    )?;
    let mut reader = csv::Reader::from_reader(converted.as_slice());
    let headers = reader.headers()?.clone();
    let target = headers
        .iter()
        .position(|field| {
            field
                == if voucher_currency == "MN" {
                    "mn_amount"
                } else {
                    "us_amount"
                }
        })
        .ok_or("converted purchase amounts are missing the voucher currency")?;
    let metadata_columns = [
        ("voucher_conversion_type", "cash_purchase_conversion_type"),
        ("voucher_exchange_rate", "cash_purchase_exchange_rate"),
        ("voucher_exchange_date", "cash_purchase_exchange_date"),
        ("voucher_rate_selection", "cash_purchase_rate_selection"),
    ];
    let metadata_indexes = metadata_columns
        .iter()
        .map(|(name, _)| {
            headers
                .iter()
                .position(|field| field == *name)
                .ok_or_else(|| format!("converted purchase amounts are missing {name}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut output = purchase.clone();
    let mut converted_total = 0i128;
    let mut converted_rows = 0;
    let mut metadata = vec![String::new(); metadata_columns.len()];
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() || index >= included_fields.len() {
            return Err("converted purchase amounts have an unexpected row shape".into());
        }
        converted_rows += 1;
        let amount = cents(&record[target])?;
        converted_total = converted_total
            .checked_add(amount)
            .ok_or("converted cash-purchase total overflow")?;
        output.insert(included_fields[index].to_owned(), money(amount));
        if index == 0 {
            for (metadata_index, column) in metadata_indexes.iter().enumerate() {
                metadata[metadata_index] = record[*column].to_owned();
            }
        }
    }
    if converted_rows != included_fields.len() || metadata[0].is_empty() {
        return Err("converted purchase amounts are incomplete".into());
    }
    if converted_total <= 0 {
        return Err("converted cash-purchase total must be greater than zero".into());
    }
    output.insert("total_paid".to_owned(), money(converted_total));
    for (index, (_, field)) in metadata_columns.iter().enumerate() {
        output.insert((*field).to_owned(), metadata[index].clone());
    }
    output.insert(
        "cash_purchase_document_currency".to_owned(),
        document_currency.to_owned(),
    );
    Ok(output)
}

fn with_conversion_metadata(mut purchase: Row, document_currency: &str) -> Row {
    purchase.insert(
        "cash_purchase_document_currency".to_owned(),
        document_currency.to_owned(),
    );
    for field in [
        "cash_purchase_conversion_type",
        "cash_purchase_exchange_rate",
        "cash_purchase_exchange_date",
        "cash_purchase_rate_selection",
    ] {
        purchase.insert(field.to_owned(), String::new());
    }
    purchase
}

fn cash_purchase_fields(purchase: &Row, subtotal: i128) -> Result<Vec<String>, Box<dyn Error>> {
    Ok([
        purchase["purchase_column"].clone(),
        money(nonnegative_amount(
            &purchase["taxable_base"],
            "taxable_base",
        )?),
        money(nonnegative_amount(
            &purchase["unaffected_base"],
            "unaffected_base",
        )?),
        money(subtotal),
        money(nonnegative_amount(
            &purchase["perception_amount"],
            "perception_amount",
        )?),
        money(positive_amount(&purchase["total_paid"], "total_paid")?),
        purchase["cost_center"].clone(),
        purchase["area"].clone(),
        purchase["cash_purchase_document_currency"].clone(),
        purchase["cash_purchase_conversion_type"].clone(),
        purchase["cash_purchase_exchange_rate"].clone(),
        purchase["cash_purchase_exchange_date"].clone(),
        purchase["cash_purchase_rate_selection"].clone(),
        money(nonnegative_amount(
            &purchase["icbper_amount"],
            "icbper_amount",
        )?),
        money(nonnegative_amount(
            &purchase["other_tax_amount"],
            "other_tax_amount",
        )?),
        purchase["provider"].clone(),
    ]
    .into())
}

fn read_catalog(path: &Path, expected: &[&str]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(expected.iter().copied()) {
        return Err(format!("{} columns must be {}", path.display(), expected.join(",")).into());
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        if record.len() != expected.len() {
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

fn read_cash_purchase_subjournals(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let rows = read_catalog(path, &["subjournal"])?;
    unique_key(&rows, "cash-purchase subjournals")?;
    let mut subjournals = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        if row[0].len() > 2 || !row[0].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Err(format!(
                "cash-purchase subjournals row {} has an invalid code",
                index + 2
            )
            .into());
        }
        subjournals.insert(row[0].clone());
    }
    Ok(subjournals)
}

fn read_cash_purchase_header(path: &Path) -> Result<(Row, bool), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let has_voucher_description = headers.len() == HEADER_FIELDS.len() + 1
        && headers.iter().take(HEADER_FIELDS.len()).eq(HEADER_FIELDS)
        && headers.iter().last() == Some("voucher_description");
    if headers.iter().ne(HEADER_FIELDS) && !has_voucher_description {
        return Err(format!(
            "cash-purchase header columns must be {} with optional voucher_description last",
            HEADER_FIELDS.join(",")
        )
        .into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.len() != 1 {
        return Err("cash-purchase header must contain exactly one row".into());
    }
    if rows[0].len() != headers.len() {
        return Err("cash-purchase header row has the wrong number of fields".into());
    }
    let field_names: Vec<_> = headers.iter().collect();
    let values = rows[0]
        .iter()
        .map(|value| {
            if value == "-" {
                String::new()
            } else {
                value.to_owned()
            }
        })
        .collect();
    let row = map_row(&field_names, values);
    if row
        .get("voucher_description")
        .is_some_and(|description| description.chars().count() > 30)
    {
        return Err("voucher_description must contain at most 30 characters".into());
    }
    Ok((row, has_voucher_description))
}

fn read_cash_purchase_documents(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy_headers = &CASH_PURCHASE_HEADERS[..27];
    let legacy = headers.iter().eq(legacy_headers.iter().copied());
    let with_conversion = headers
        .iter()
        .eq(CASH_PURCHASE_HEADERS[..31].iter().copied());
    let with_taxes = headers.iter().eq(CASH_PURCHASE_HEADERS.iter().copied());
    if !legacy && !with_conversion && !with_taxes {
        return Err(format!(
            "cash-purchase documents columns must be {}, {}, or {}",
            legacy_headers.join(","),
            CASH_PURCHASE_HEADERS[..31].join(","),
            CASH_PURCHASE_HEADERS.join(",")
        )
        .into());
    }
    let expected = if with_taxes {
        &CASH_PURCHASE_HEADERS[..]
    } else if with_conversion {
        &CASH_PURCHASE_HEADERS[..31]
    } else {
        legacy_headers
    };
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != expected.len() {
            return Err(format!(
                "cash-purchase documents row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let mut row = map_row(
            expected,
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
        if !with_taxes {
            for field in &CASH_PURCHASE_HEADERS[expected.len()..] {
                row.insert((*field).to_owned(), String::new());
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn read_cash_purchase_details(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy = headers.iter().eq(DETAIL_HEADERS.iter().copied());
    let extended = headers.iter().eq(DETAIL_TAX_HEADERS.iter().copied());
    if !legacy && !extended {
        return Err(format!(
            "cash-purchase detail columns must be {} or {}",
            DETAIL_HEADERS.join(","),
            DETAIL_TAX_HEADERS.join(",")
        )
        .into());
    }
    let expected = if extended {
        &DETAIL_TAX_HEADERS[..]
    } else {
        &DETAIL_HEADERS[..]
    };
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != expected.len() {
            return Err(format!(
                "cash-purchase detail row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        let mut row = map_row(
            expected,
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
        if legacy {
            row.insert("tax_rate".to_owned(), String::new());
            row.insert("tax_base".to_owned(), String::new());
        }
        rows.push(row);
    }
    Ok(rows)
}

fn map_row(headers: &[&str], values: Vec<String>) -> Row {
    headers
        .iter()
        .zip(values)
        .map(|(header, value)| ((*header).to_owned(), value))
        .collect()
}

fn unique_key(rows: &[Vec<String>], label: &str) -> Result<(), Box<dyn Error>> {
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
    let mut values = HashMap::new();
    for row in reader.records() {
        let row = row?;
        if row.get(kind) == Some("P") {
            values.insert(row[code].to_owned(), row[value].to_owned());
        }
    }
    Ok(values)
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

fn nonnegative_rate_units(value: &str) -> Result<i128, Box<dyn Error>> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 7
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        || value.ends_with('.')
    {
        return Err(
            "detail tax_rate must be a nonnegative decimal with at most seven fractional digits"
                .into(),
        );
    }
    let whole = whole.parse::<i128>()?;
    let fraction = format!("{fraction:0<7}").parse::<i128>()?;
    whole
        .checked_mul(crate::contabilidad::tipo_cambio::RATE_SCALE)
        .and_then(|integer| integer.checked_add(fraction))
        .ok_or_else(|| "detail tax_rate overflow".into())
}

fn validate_memo(value: &str, label: &str) -> Result<(), Box<dyn Error>> {
    if value.chars().count() > 30 || value.chars().any(char::is_control) {
        return Err(format!("{label} must contain at most thirty printable characters").into());
    }
    Ok(())
}
