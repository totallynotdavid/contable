use super::{
    asientos_diferencia_cambio::{
        CANDIDATE_HEADERS, Parameters, configured_accounts, parse_parameters,
    },
    comprobantes, plan_de_cuentas,
};
use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::moneda::MonedaAsiento;
use crate::vouchers::column;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub fn generar_asiento(
    candidates_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    parameters_path: &Path,
    posting_date: &str,
    currency: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(posting_date) {
        return Err("posting date must be YYYY-MM-DD".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("regularization currency must be MN or US".into());
    }

    let parameters = parse_parameters(&fs::read(parameters_path)?)?;
    if parameters
        .get("SUB")
        .map(|parameter| parameter.value.as_str())
        != Some("55")
    {
        return Err("table 55 SUB value must be subjournal 55".into());
    }
    let accounts_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&accounts_data)?;
    let configured = configured_accounts(&parameters, &accounts)?;
    let gain_account = posting_account(&parameters, &accounts, "XGA")?;
    let loss_account = posting_account(&parameters, &accounts, "XGP")?;
    validate_regularization_account(&accounts, gain_account)?;
    validate_regularization_account(&accounts, loss_account)?;

    let journal_data = fs::read(journal_path)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let mut journal_columns = HashSet::new();
    if journal_headers
        .iter()
        .any(|header| header.is_empty() || !journal_columns.insert(header))
    {
        return Err("journal has empty or duplicate columns".into());
    }
    for required in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
        "memo",
    ] {
        column(&journal_headers, required)?;
    }
    if journal_headers
        .iter()
        .any(|header| matches!(header, "voucher_description" | "mn_amount" | "us_amount"))
    {
        return Err("journal contains reserved bimonetary voucher columns".into());
    }
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let journal_rows = journal_reader.records().collect::<Result<Vec<_>, _>>()?;

    let mut candidate_reader = csv::Reader::from_path(candidates_path)?;
    let candidate_headers = candidate_reader.headers()?.clone();
    if candidate_headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!("candidate columns must be {}", CANDIDATE_HEADERS.join(",")).into());
    }
    let original_currency = column(&candidate_headers, "original_currency")?;
    let original_balance = column(&candidate_headers, "original_balance")?;
    let other_currency = column(&candidate_headers, "other_currency")?;
    let other_balance = column(&candidate_headers, "other_balance")?;
    let candidate_subjournal = column(&candidate_headers, "subjournal")?;
    let account_column = column(&candidate_headers, "account")?;
    let balance_level = column(&candidate_headers, "balance_level")?;
    let annex_type = column(&candidate_headers, "annex_type")?;
    let annex = column(&candidate_headers, "annex")?;
    let reference_annex = column(&candidate_headers, "reference_annex")?;
    let document_type = column(&candidate_headers, "document_type")?;
    let document_number = column(&candidate_headers, "document_number")?;
    let document_date = column(&candidate_headers, "document_date")?;
    let due_date = column(&candidate_headers, "due_date")?;
    let reference_2_type = column(&candidate_headers, "document_reference_2_type")?;
    let reference_2_number = column(&candidate_headers, "document_reference_2_number")?;
    let reference_2_date = column(&candidate_headers, "document_reference_2_date")?;
    let candidate_identity = [
        candidate_subjournal,
        account_column,
        balance_level,
        annex_type,
        annex,
        reference_annex,
        document_type,
        document_number,
        document_date,
        due_date,
        reference_2_type,
        reference_2_number,
        reference_2_date,
        original_currency,
        other_currency,
    ];
    let mut candidate_keys = HashSet::new();
    let mut source_postings = Vec::new();
    let mut counter_totals = BTreeMap::<(String, String), i128>::new();
    let mut total = 0i128;
    for (index, row) in candidate_reader.records().enumerate() {
        let row = row?;
        if row.len() != candidate_headers.len() {
            return Err(
                format!("candidate row {} has the wrong number of fields", index + 2).into(),
            );
        }
        if row.get(candidate_subjournal) != Some("55") {
            return Err(format!("candidate row {} is not from subjournal 55", index + 2).into());
        }
        if !matches!(&row[original_currency], "MN" | "US")
            || !matches!(&row[other_currency], "MN" | "US")
            || row[original_currency] == row[other_currency]
        {
            return Err(format!("candidate row {} has invalid currency fields", index + 2).into());
        }
        if cents(&row[original_balance])? != 0 {
            return Err(
                format!("candidate row {} has a nonzero original balance", index + 2).into(),
            );
        }
        if row.get(other_currency).unwrap_or_default() != currency {
            continue;
        }
        let residual = cents(&row[other_balance])?;
        if residual == 0 {
            return Err(format!("candidate row {} has no residual balance", index + 2).into());
        }
        let account_code = &row[account_column];
        if !configured.contains_key(account_code) {
            return Err(
                format!("candidate account {account_code} is not configured in table 55").into(),
            );
        }
        let source = accounts.get(account_code).ok_or_else(|| {
            format!(
                "candidate row {} references unknown account {account_code}",
                index + 2
            )
        })?;
        if source.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!(
                "candidate row {} references title account {account_code}",
                index + 2
            )
            .into());
        }
        if row.get(balance_level) != Some(source.balance_level.code())
            || source.annex_type != row[annex_type]
        {
            return Err(format!(
                "candidate row {} no longer matches account {account_code} settings",
                index + 2
            )
            .into());
        }
        if source
            .reference_currency
            .map(MonedaAsiento::code)
            .unwrap_or("")
            != &row[original_currency]
        {
            return Err(format!(
                "candidate row {} has a stale reference currency for {account_code}",
                index + 2
            )
            .into());
        }
        if source.requires_cost_center || source.requires_area {
            return Err(format!("account {account_code} requires a cost center or area that the candidate file does not retain").into());
        }
        if source.requires_payment_method || source.tax_rate_type.is_some() {
            return Err(format!("account {account_code} requires payment or tax data that the candidate file does not retain").into());
        }
        if source.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico {
            return Err(format!(
                "candidate account {account_code} is configured for automatic registration"
            )
            .into());
        }
        if !source.annex_type.is_empty() && row[annex].is_empty() {
            return Err(format!(
                "candidate row {} has no annex for account {account_code}",
                index + 2
            )
            .into());
        }
        if !source.reference_annex_type.is_empty() && row[reference_annex].is_empty() {
            return Err(format!(
                "candidate row {} has no reference annex for account {account_code}",
                index + 2
            )
            .into());
        }
        if source.requires_document_reference {
            if [
                &row[document_type],
                &row[document_number],
                &row[document_date],
            ]
            .iter()
            .any(|value| value.is_empty())
            {
                return Err(format!(
                    "candidate row {} has incomplete document fields for account {account_code}",
                    index + 2
                )
                .into());
            }
            if !comprobantes::valid_date(&row[document_date]) {
                return Err(format!(
                    "candidate row {} has an invalid document date for account {account_code}",
                    index + 2
                )
                .into());
            }
        }
        if source.requires_due_date && row[due_date].is_empty() {
            return Err(format!(
                "candidate row {} has no due date for account {account_code}",
                index + 2
            )
            .into());
        }
        if source.requires_due_date && !comprobantes::valid_date(&row[due_date]) {
            return Err(format!(
                "candidate row {} has an invalid due date for account {account_code}",
                index + 2
            )
            .into());
        }
        if source.requires_document_reference_2 {
            if [
                &row[reference_2_type],
                &row[reference_2_number],
                &row[reference_2_date],
            ]
            .iter()
            .any(|value| value.is_empty())
            {
                return Err(format!("candidate row {} has incomplete secondary document fields for account {account_code}", index + 2).into());
            }
            if !comprobantes::valid_date(&row[reference_2_date]) {
                return Err(format!(
                    "candidate row {} has an invalid secondary document date for account {account_code}",
                    index + 2
                )
                .into());
            }
        }

        let key = candidate_identity
            .iter()
            .map(|column| row.get(*column).unwrap_or_default().to_owned())
            .collect::<Vec<_>>();
        if !candidate_keys.insert(key) {
            return Err(format!("candidate row {} is duplicated", index + 2).into());
        }
        let amount = residual
            .checked_abs()
            .ok_or("regularization amount overflow")?;
        let (source_side, counter_side, counter_account) = if residual > 0 {
            ("H", "D", loss_account)
        } else {
            ("D", "H", gain_account)
        };
        if counter_account == account_code {
            return Err(
                format!("candidate account {account_code} is also its gain/loss account").into(),
            );
        }
        source_postings.push((row.clone(), source_side.to_owned(), amount));
        let counter_total = counter_totals
            .entry((counter_account.to_owned(), counter_side.to_owned()))
            .or_default();
        *counter_total = counter_total
            .checked_add(amount)
            .ok_or("regularization total overflow")?;
        total = total
            .checked_add(amount)
            .ok_or("regularization total overflow")?;
    }
    if source_postings.is_empty() {
        return Err(format!("no {currency} exchange-difference candidates").into());
    }
    if source_postings.iter().any(|(candidate, _, _)| {
        let account = candidate.get(account_column).unwrap_or_default();
        account == gain_account || account == loss_account
    }) {
        return Err("a gain/loss account is also selected as a source account".into());
    }
    let counter_total = counter_totals.values().try_fold(0i128, |sum, amount| {
        sum.checked_add(*amount)
            .ok_or("regularization total overflow")
    })?;
    if total != counter_total {
        return Err("regularization totals do not balance".into());
    }

    let targets = [gain_account, loss_account];
    for target in targets {
        let settings = accounts
            .get(target)
            .ok_or("regularization account not found")?;
        if settings.requires_cost_center
            || settings.requires_area
            || !settings.annex_type.is_empty()
            || !settings.reference_annex_type.is_empty()
            || settings.requires_document_reference
            || settings.requires_due_date
            || settings.requires_document_reference_2
            || settings.requires_payment_method
            || settings.tax_rate_type.is_some()
            || settings.registration_mode == plan_de_cuentas::ModoRegistroCuenta::Automatico
            || !matches!(settings.balance_level.code(), "" | "1")
        {
            return Err(format!(
                "regularization account {target} requires detail dimensions that the gain/loss posting does not provide"
            )
            .into());
        }
    }

    let voucher = format!(
        "{}{}",
        &posting_date[5..7],
        if currency == "US" { "0001" } else { "0002" }
    );
    if journal_rows.iter().any(|row| {
        row.get(journal_subjournal) == Some("55")
            && row.get(journal_voucher) == Some(voucher.as_str())
    }) {
        return Err(
            format!("regularization voucher 55/{voucher} already exists in journal").into(),
        );
    }
    let mut output_headers = Vec::new();
    for header in &journal_headers {
        match header.as_ref() {
            "currency" => {}
            "amount" => {
                output_headers.push("mn_amount".to_owned());
                output_headers.push("us_amount".to_owned());
            }
            _ => output_headers.push(header.to_owned()),
        }
    }
    output_headers.push("voucher_description".to_owned());

    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(&output_headers)?;
    let mut sequence = 0usize;
    for (candidate, side, amount) in &source_postings {
        sequence += 1;
        write_regularization_row(
            &mut writer,
            &output_headers,
            &candidate_headers,
            candidate,
            posting_date,
            &voucher,
            &candidate[account_column],
            side,
            *amount,
            currency,
            sequence,
        )?;
    }
    for ((account, side), amount) in counter_totals {
        sequence += 1;
        write_regularization_row(
            &mut writer,
            &output_headers,
            &candidate_headers,
            &csv::StringRecord::new(),
            posting_date,
            &voucher,
            &account,
            &side,
            amount,
            currency,
            sequence,
        )?;
    }
    writer.flush()?;
    Ok(())
}

pub fn generar_asientos(
    candidates_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    parameters_path: &Path,
    posting_date: &str,
    output_directory: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let templates = voucher_templates(
        candidates_path,
        journal_path,
        accounts_path,
        parameters_path,
        posting_date,
    )?;

    let mut manifest = csv::Writer::from_writer(Vec::new());
    manifest.write_record(["currency", "voucher", "file"])?;
    for (currency, voucher, filename, _) in &templates {
        let path = output_directory.join(filename).display().to_string();
        manifest.write_record([*currency, voucher.as_str(), path.as_str()])?;
    }
    manifest.flush()?;
    let manifest = manifest.into_inner()?;

    let files = templates
        .iter()
        .map(|(_, _, filename, template)| (filename.as_str(), template.as_slice()));
    super::salida::write_new_directory(output_directory, files)?;
    out.write_all(&manifest)?;
    Ok(())
}

pub fn generar_y_registrar(
    candidates_path: &Path,
    periods_path: &Path,
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    parameters_path: &Path,
    subjournals_path: &Path,
    posting_date: &str,
    journal_output: &Path,
    states_output: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let templates = voucher_templates(
        candidates_path,
        journal_path,
        accounts_path,
        parameters_path,
        posting_date,
    )?;
    let voucher_data = templates
        .iter()
        .map(|(_, _, _, data)| data.clone())
        .collect::<Vec<_>>();
    let (journal_data, states_data, registered) = comprobantes::registrar_secuencia(
        periods_path,
        states_path,
        journal_path,
        &voucher_data,
        accounts_path,
        subjournals_path,
        cost_centers,
        annexes,
        document_types,
        areas,
        true,
    )?;

    let mut inputs = vec![
        candidates_path,
        periods_path,
        states_path,
        journal_path,
        accounts_path,
        parameters_path,
        subjournals_path,
    ];
    inputs.extend(cost_centers);
    inputs.extend(annexes);
    inputs.extend(document_types);
    inputs.extend(areas);
    comprobantes::write_new_files(
        &[
            (journal_output, &journal_data),
            (states_output, &states_data),
        ],
        &inputs,
    )?;

    let mut manifest = csv::Writer::from_writer(&mut out);
    manifest.write_record(["subjournal", "voucher", "currency"])?;
    for ((currency, _, _, _), (subjournal, voucher)) in templates.iter().zip(registered) {
        manifest.write_record([subjournal.as_str(), voucher.as_str(), currency])?;
    }
    manifest.flush()?;
    Ok(())
}

fn voucher_templates(
    candidates_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    parameters_path: &Path,
    posting_date: &str,
) -> Result<Vec<(&'static str, String, String, Vec<u8>)>, Box<dyn Error>> {
    if !comprobantes::valid_date(posting_date) {
        return Err("posting date must be YYYY-MM-DD".into());
    }
    let candidates_data = fs::read(candidates_path)?;
    let mut candidates_reader = csv::Reader::from_reader(candidates_data.as_slice());
    let candidate_headers = candidates_reader.headers()?.clone();
    if candidate_headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!("candidate columns must be {}", CANDIDATE_HEADERS.join(",")).into());
    }
    let other_currency = column(&candidate_headers, "other_currency")?;
    let mut currencies = HashSet::new();
    for (index, row) in candidates_reader.records().enumerate() {
        let row = row?;
        if row.len() != candidate_headers.len() {
            return Err(
                format!("candidate row {} has the wrong number of fields", index + 2).into(),
            );
        }
        match row.get(other_currency) {
            Some("US") => {
                currencies.insert("US");
            }
            Some("MN") => {
                currencies.insert("MN");
            }
            _ => {
                return Err(
                    format!("candidate row {} has an invalid other currency", index + 2).into(),
                );
            }
        }
    }
    if currencies.is_empty() {
        return Err("no exchange-difference candidates".into());
    }

    let mut templates = Vec::new();
    for currency in ["US", "MN"] {
        if !currencies.contains(currency) {
            continue;
        }
        let mut template = Vec::new();
        generar_asiento(
            candidates_path,
            journal_path,
            accounts_path,
            parameters_path,
            posting_date,
            currency,
            &mut template,
        )?;
        let voucher = format!(
            "{}{}",
            &posting_date[5..7],
            if currency == "US" { "0001" } else { "0002" }
        );
        let filename = format!("{voucher}-{}.csv", currency.to_ascii_lowercase());
        templates.push((currency, voucher, filename, template));
    }
    Ok(templates)
}

fn posting_account<'a>(
    parameters: &'a Parameters,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    key: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let account = parameters
        .get(key)
        .ok_or_else(|| format!("table 55 is missing required key {key}"))?
        .value
        .as_str();
    if !accounts.contains_key(account) {
        return Err(format!("table 55 references unknown account {account}").into());
    }
    Ok(account)
}

fn validate_regularization_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
) -> Result<(), Box<dyn Error>> {
    if accounts.get(account).is_some_and(|settings| {
        settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
    }) {
        return Err(format!("regularization account {account} is a title account").into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_regularization_row<W: Write>(
    writer: &mut csv::Writer<W>,
    output_headers: &[String],
    candidate_headers: &csv::StringRecord,
    candidate: &csv::StringRecord,
    date: &str,
    voucher: &str,
    account: &str,
    side: &str,
    amount: i128,
    currency: &str,
    sequence: usize,
) -> Result<(), Box<dyn Error>> {
    let candidate_value = |name: &str| {
        candidate_headers
            .iter()
            .position(|header| header == name)
            .and_then(|index| candidate.get(index))
            .unwrap_or_default()
    };
    let mut row = Vec::with_capacity(output_headers.len());
    for header in output_headers {
        row.push(match header.as_str() {
            "date" => date.to_owned(),
            "subjournal" => "55".to_owned(),
            "voucher" => voucher.to_owned(),
            "account" => account.to_owned(),
            "side" => side.to_owned(),
            "mn_amount" if currency == "MN" => money(amount),
            "us_amount" if currency == "US" => money(amount),
            "mn_amount" | "us_amount" => String::new(),
            "memo" => "Diferencia de cambio".to_owned(),
            "sequence" => sequence.to_string(),
            "annex" => candidate_value("annex").to_owned(),
            "reference_annex" => candidate_value("reference_annex").to_owned(),
            "document_type" => candidate_value("document_type").to_owned(),
            "document_number" => candidate_value("document_number").to_owned(),
            "document_date" => candidate_value("document_date").to_owned(),
            "due_date" => candidate_value("due_date").to_owned(),
            "document_reference_2_type" => candidate_value("document_reference_2_type").to_owned(),
            "document_reference_2_number" => {
                candidate_value("document_reference_2_number").to_owned()
            }
            "document_reference_2_date" => candidate_value("document_reference_2_date").to_owned(),
            "voucher_description" => "Regularización diferencia de cambio".to_owned(),
            _ => String::new(),
        });
    }
    writer.write_record(row)?;
    Ok(())
}
