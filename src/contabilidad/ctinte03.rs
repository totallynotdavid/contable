use super::{comprobantes, ctutil22, plan_de_cuentas};
use crate::vouchers::{column, journal_row_is_deleted};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

type VoucherKey = (String, String);
type SourceVoucherKey = (String, String, String);

struct Company {
    code: String,
    states_path: PathBuf,
    journal_path: PathBuf,
    accounts_path: Option<PathBuf>,
    account_equivalences_path: Option<PathBuf>,
    account_mappings: Option<HashMap<String, String>>,
}

struct VoucherGroup {
    key: VoucherKey,
    date: String,
    rows: Vec<csv::StringRecord>,
}

struct Mapping {
    target: VoucherKey,
}

pub fn consolidar(
    month: &str,
    companies_manifest: &Path,
    voucher_map: &Path,
    journal_output: &Path,
    states_output: &Path,
    applied_map_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    let companies = load_companies(companies_manifest)?;
    let mappings = load_mappings(voucher_map)?;
    consolidar_loaded(
        month,
        companies_manifest,
        voucher_map,
        companies,
        mappings,
        None,
        journal_output,
        states_output,
        applied_map_output,
        out,
    )
}

pub(crate) fn consolidar_independientes(
    month: &str,
    companies_manifest: &Path,
    target_accounts_path: &Path,
    voucher_map: &Path,
    journal_output: &Path,
    states_output: &Path,
    applied_map_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(month)?;
    let target_accounts_path = fs::canonicalize(target_accounts_path)?;
    let target_accounts_data = fs::read(&target_accounts_path)?;
    let target_accounts = plan_de_cuentas::load_account_settings(&target_accounts_data)?;
    let target_account_names = plan_de_cuentas::load_active_account_names(&target_accounts_data)?;
    let companies = load_independent_companies(
        companies_manifest,
        &target_accounts_path,
        &target_accounts,
        &target_account_names,
    )?;
    let mappings = load_mappings(voucher_map)?;
    consolidar_loaded(
        month,
        companies_manifest,
        voucher_map,
        companies,
        mappings,
        Some(&target_accounts_path),
        journal_output,
        states_output,
        applied_map_output,
        out,
    )
}

fn consolidar_loaded(
    month: &str,
    companies_manifest: &Path,
    voucher_map: &Path,
    companies: Vec<Company>,
    mappings: HashMap<SourceVoucherKey, Mapping>,
    target_accounts_path: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    applied_map_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month_prefix = format!("{month}-");
    let mut source_keys = HashSet::new();
    let mut target_keys = HashSet::new();
    let mut journal_headers = None;
    let mut states_headers = None;
    let mut consolidated_journal = Vec::new();
    let mut consolidated_states = Vec::new();
    let mut applied_mappings = Vec::new();
    let mut source_vouchers = 0usize;
    let mut detail_lines = 0usize;

    for company in &companies {
        let journal_data = fs::read(&company.journal_path)?;
        let states_data = fs::read(&company.states_path)?;
        let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
        let current_journal_headers = journal_reader.headers()?.clone();
        comprobantes::unique_columns(&current_journal_headers, "company journal")?;
        let date_column = column(&current_journal_headers, "date")?;
        let subjournal_column = column(&current_journal_headers, "subjournal")?;
        let voucher_column = column(&current_journal_headers, "voucher")?;
        let account_column = if company.account_mappings.is_some() {
            Some(column(&current_journal_headers, "account")?)
        } else {
            None
        };
        let deleted_column = current_journal_headers
            .iter()
            .position(|header| header == "_deleted");
        if let Some(headers) = &journal_headers {
            if headers != &current_journal_headers {
                return Err(
                    "all company journals must have the same columns in the same order".into(),
                );
            }
        } else {
            journal_headers = Some(current_journal_headers.clone());
        }

        let journal_rows = journal_reader.records().collect::<Result<Vec<_>, _>>()?;
        let mut groups = Vec::<VoucherGroup>::new();
        let mut positions = HashMap::<VoucherKey, usize>::new();
        for (index, row) in journal_rows.iter().enumerate() {
            let row_number = index + 2;
            if row.len() != current_journal_headers.len() {
                return Err(format!(
                    "company {} journal row {row_number}: wrong number of columns",
                    company.code
                )
                .into());
            }
            if journal_row_is_deleted(row, deleted_column, row_number)? {
                continue;
            }
            let date = &row[date_column];
            let subjournal = &row[subjournal_column];
            let voucher = &row[voucher_column];
            if !comprobantes::valid_date(date) || subjournal.is_empty() || voucher.is_empty() {
                return Err(format!(
                    "company {} journal row {row_number}: invalid voucher key or date",
                    company.code
                )
                .into());
            }
            if !date.starts_with(&month_prefix) {
                continue;
            }
            let key = (subjournal.to_owned(), voucher.to_owned());
            if let Some(position) = positions.get(&key).copied() {
                let group = &mut groups[position];
                if group.date != *date {
                    return Err(format!(
                        "company {} voucher {}/{} has more than one date",
                        company.code, key.0, key.1
                    )
                    .into());
                }
                group.rows.push(row.clone());
            } else {
                positions.insert(key.clone(), groups.len());
                groups.push(VoucherGroup {
                    key,
                    date: date.to_owned(),
                    rows: vec![row.clone()],
                });
            }
        }

        let mut states_reader = csv::Reader::from_reader(states_data.as_slice());
        let current_states_headers = states_reader.headers()?.clone();
        comprobantes::unique_columns(&current_states_headers, "company states")?;
        if let Some(headers) = &states_headers {
            if headers != &current_states_headers {
                return Err(
                    "all company state files must have the same columns in the same order".into(),
                );
            }
        } else {
            states_headers = Some(current_states_headers.clone());
        }

        let state_date = column(&current_states_headers, "date")?;
        let state_subjournal = column(&current_states_headers, "subjournal")?;
        let state_voucher = column(&current_states_headers, "voucher")?;
        let status_column = column(&current_states_headers, "status")?;
        let hash_column = column(&current_states_headers, "finalized_hash")?;
        let state_rows = states_reader.records().collect::<Result<Vec<_>, _>>()?;
        let group_keys = groups
            .iter()
            .map(|group| (company.code.clone(), group.key.clone()))
            .collect::<HashSet<_>>();
        let mut states_by_key = HashMap::<VoucherKey, csv::StringRecord>::new();
        for (index, row) in state_rows.iter().enumerate() {
            let row_number = index + 2;
            if row.len() != current_states_headers.len() {
                return Err(format!(
                    "company {} states row {row_number}: wrong number of columns",
                    company.code
                )
                .into());
            }
            if !row[state_date].starts_with(&month_prefix) {
                continue;
            }
            let key = (
                row[state_subjournal].to_owned(),
                row[state_voucher].to_owned(),
            );
            if !group_keys.contains(&(company.code.clone(), key.clone())) {
                continue;
            }
            if states_by_key.insert(key.clone(), row.clone()).is_some() {
                return Err(format!(
                    "company {} has duplicate state for voucher {}/{}",
                    company.code, key.0, key.1
                )
                .into());
            }
        }

        for group in &groups {
            let source_key = (
                company.code.clone(),
                group.key.0.clone(),
                group.key.1.clone(),
            );
            source_keys.insert(source_key.clone());

            let mapping = mappings.get(&source_key).ok_or_else(|| {
                format!(
                    "voucher map is missing company {}/{}/{}",
                    company.code, group.key.0, group.key.1
                )
            })?;
            if !target_keys.insert(mapping.target.clone()) {
                return Err(format!(
                    "multiple source vouchers map to target {}/{}",
                    mapping.target.0, mapping.target.1
                )
                .into());
            }
            let mut state = states_by_key.get(&group.key).cloned().ok_or_else(|| {
                format!(
                    "company {} is missing state for voucher {}/{}",
                    company.code, group.key.0, group.key.1
                )
            })?;
            let status = state[status_column].to_owned();
            if state[state_date] != group.date
                || !comprobantes::valid_date(&state[state_date])
                || !matches!(status.as_str(), "P" | "F")
                || (status == "P" && !state[hash_column].is_empty())
                || (status == "F" && state[hash_column].is_empty())
            {
                return Err(format!(
                    "company {} has invalid state for voucher {}/{}",
                    company.code, group.key.0, group.key.1
                )
                .into());
            }
            if status == "F" {
                comprobantes::validar_comprobante_finalizado(
                    &current_journal_headers,
                    &group.rows,
                    &state[hash_column],
                )?;
            }

            let mut converted_rows = Vec::with_capacity(group.rows.len());
            for row in &group.rows {
                let mut values = row.iter().map(str::to_owned).collect::<Vec<_>>();
                values[subjournal_column] = mapping.target.0.clone();
                values[voucher_column] = mapping.target.1.clone();
                if let Some(account_column) = account_column {
                    let source_account = &values[account_column];
                    let target_account = company
                        .account_mappings
                        .as_ref()
                        .and_then(|accounts| accounts.get(source_account))
                        .ok_or_else(|| {
                            format!(
                                "company {} has no target account mapping for {source_account}",
                                company.code
                            )
                        })?;
                    values[account_column] = target_account.clone();
                }
                converted_rows.push(csv::StringRecord::from(values));
            }
            if status == "F" {
                let serialized =
                    comprobantes::write_voucher_rows(&current_journal_headers, &converted_rows)?;
                let mut values = state.iter().map(str::to_owned).collect::<Vec<_>>();
                values[state_subjournal] = mapping.target.0.clone();
                values[state_voucher] = mapping.target.1.clone();
                values[hash_column] = comprobantes::voucher_hash(&serialized);
                state = csv::StringRecord::from(values);
                comprobantes::validar_comprobante_finalizado(
                    &current_journal_headers,
                    &converted_rows,
                    &state[hash_column],
                )?;
            } else {
                let mut values = state.iter().map(str::to_owned).collect::<Vec<_>>();
                values[state_subjournal] = mapping.target.0.clone();
                values[state_voucher] = mapping.target.1.clone();
                state = csv::StringRecord::from(values);
            }

            consolidated_journal.extend(converted_rows.iter().cloned());
            consolidated_states.push(state);
            applied_mappings.push((
                company.code.clone(),
                group.key.0.clone(),
                group.key.1.clone(),
                mapping.target.0.clone(),
                mapping.target.1.clone(),
            ));
            source_vouchers += 1;
            detail_lines += group.rows.len();
        }
    }

    if mappings.keys().any(|key| !source_keys.contains(key)) {
        return Err(
            "voucher map contains a source voucher that is not in the company files".into(),
        );
    }
    if source_vouchers == 0 {
        return Err("no vouchers matched the selected month".into());
    }

    let journal_headers = journal_headers.ok_or("company manifest has no journal files")?;
    let states_headers = states_headers.ok_or("company manifest has no state files")?;
    let mut journal_writer = csv::Writer::from_writer(Vec::new());
    journal_writer.write_record(&journal_headers)?;
    for row in &consolidated_journal {
        journal_writer.write_record(row)?;
    }
    let journal_data = journal_writer.into_inner()?;

    let mut states_writer = csv::Writer::from_writer(Vec::new());
    states_writer.write_record(&states_headers)?;
    for row in &consolidated_states {
        states_writer.write_record(row)?;
    }
    let states_data = states_writer.into_inner()?;

    let mut applied_map = csv::Writer::from_writer(Vec::new());
    applied_map.write_record([
        "company",
        "source_subjournal",
        "source_voucher",
        "target_subjournal",
        "target_voucher",
    ])?;
    for row in &applied_mappings {
        applied_map.write_record([
            row.0.as_str(),
            row.1.as_str(),
            row.2.as_str(),
            row.3.as_str(),
            row.4.as_str(),
        ])?;
    }
    let applied_map_data = applied_map.into_inner()?;

    let mut inputs = vec![companies_manifest, voucher_map];
    if let Some(target_accounts_path) = target_accounts_path {
        inputs.push(target_accounts_path);
    }
    for company in &companies {
        inputs.push(&company.states_path);
        inputs.push(&company.journal_path);
        if let Some(accounts_path) = &company.accounts_path {
            inputs.push(accounts_path);
        }
        if let Some(account_equivalences_path) = &company.account_equivalences_path {
            inputs.push(account_equivalences_path);
        }
    }
    comprobantes::write_new_files(
        &[
            (journal_output, &journal_data),
            (states_output, &states_data),
            (applied_map_output, &applied_map_data),
        ],
        &inputs,
    )?;

    let mut summary = csv::Writer::from_writer(out);
    summary.write_record(["month", "companies", "vouchers", "detail_lines"])?;
    summary.write_record([
        month,
        &companies.len().to_string(),
        &source_vouchers.to_string(),
        &detail_lines.to_string(),
    ])?;
    summary.flush()?;
    Ok(())
}

fn load_companies(manifest: &Path) -> Result<Vec<Company>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(manifest)?;
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "company manifest")?;
    let company_column = column(&headers, "company")?;
    let states_column = column(&headers, "states")?;
    let journal_column = column(&headers, "journal")?;
    let base = manifest.parent().unwrap_or(Path::new("."));
    let mut companies = Vec::new();
    let mut codes = HashSet::new();
    let mut input_paths = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("company manifest row {line}: wrong number of columns").into());
        }
        let code = row[company_column].trim();
        let states = row[states_column].trim();
        let journal = row[journal_column].trim();
        if code.is_empty() || states.is_empty() || journal.is_empty() {
            return Err(format!("company manifest row {line}: fields cannot be empty").into());
        }
        if !codes.insert(code.to_owned()) {
            return Err(format!("duplicate company code {code}").into());
        }
        let states_path = fs::canonicalize(resolve_path(base, states))?;
        let journal_path = fs::canonicalize(resolve_path(base, journal))?;
        if !input_paths.insert(states_path.clone()) || !input_paths.insert(journal_path.clone()) {
            return Err(format!(
                "company manifest row {line}: input files must be unique across companies"
            )
            .into());
        }
        companies.push(Company {
            code: code.to_owned(),
            states_path,
            journal_path,
            accounts_path: None,
            account_equivalences_path: None,
            account_mappings: None,
        });
    }
    if companies.len() < 2 {
        return Err("common-company consolidation needs at least two companies".into());
    }
    Ok(companies)
}

fn load_independent_companies(
    manifest: &Path,
    target_accounts_path: &Path,
    target_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    target_account_names: &HashMap<String, String>,
) -> Result<Vec<Company>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(manifest)?;
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "independent company manifest")?;
    let company_column = column(&headers, "company")?;
    let states_column = column(&headers, "states")?;
    let journal_column = column(&headers, "journal")?;
    let accounts_column = column(&headers, "accounts")?;
    let equivalences_column = column(&headers, "account_equivalences")?;
    let base = manifest.parent().unwrap_or(Path::new("."));
    let mut companies = Vec::new();
    let mut codes = HashSet::new();
    let mut data_paths = HashSet::new();
    let mut catalog_paths = HashMap::from([(target_accounts_path.to_path_buf(), "account chart")]);
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "independent company manifest row {line}: wrong number of columns"
            )
            .into());
        }
        let code = row[company_column].trim();
        let states = row[states_column].trim();
        let journal = row[journal_column].trim();
        let accounts = row[accounts_column].trim();
        let account_equivalences = row[equivalences_column].trim();
        if code.is_empty()
            || states.is_empty()
            || journal.is_empty()
            || accounts.is_empty()
            || account_equivalences.is_empty()
        {
            return Err(
                format!("independent company manifest row {line}: fields cannot be empty").into(),
            );
        }
        if !codes.insert(code.to_owned()) {
            return Err(format!("duplicate company code {code}").into());
        }
        let states_path = fs::canonicalize(resolve_path(base, states))?;
        let journal_path = fs::canonicalize(resolve_path(base, journal))?;
        for data_path in [&states_path, &journal_path] {
            if data_paths.contains(data_path) || catalog_paths.contains_key(data_path) {
                return Err(format!(
                    "independent company manifest row {line}: state and journal files must be distinct from all company catalogs"
                )
                .into());
            }
        }
        if !data_paths.insert(states_path.clone()) || !data_paths.insert(journal_path.clone()) {
            return Err(format!(
                "independent company manifest row {line}: state and journal files must be unique"
            )
            .into());
        }
        let accounts_path = fs::canonicalize(resolve_path(base, accounts))?;
        let account_equivalences_path = fs::canonicalize(resolve_path(base, account_equivalences))?;
        if accounts_path == account_equivalences_path {
            return Err(format!(
                "independent company manifest row {line}: account chart and equivalences must be different files"
            )
            .into());
        }
        for (catalog_path, kind) in [
            (&accounts_path, "account chart"),
            (&account_equivalences_path, "account equivalences"),
        ] {
            if data_paths.contains(catalog_path) {
                return Err(format!(
                    "independent company manifest row {line}: catalogs must be distinct from all company journal and state files"
                )
                .into());
            }
            if catalog_paths
                .insert(catalog_path.clone(), kind)
                .is_some_and(|existing| existing != kind)
            {
                return Err(format!(
                    "independent company manifest row {line}: a file cannot be both an account chart and an equivalence file"
                )
                .into());
            }
        }
        let source_accounts_data = fs::read(&accounts_path)?;
        let source_accounts = plan_de_cuentas::load_account_settings(&source_accounts_data)?;
        let source_account_names =
            plan_de_cuentas::load_active_account_names(&source_accounts_data)?;
        let account_mappings = ctutil22::load_equivalences(
            &account_equivalences_path,
            &source_accounts,
            target_accounts,
        )?;
        for (source, target) in &account_mappings {
            if !source_account_names.contains_key(source) {
                return Err(format!("company {code} source account {source} is not active").into());
            }
            if !target_account_names.contains_key(target) {
                return Err(format!("target account {target} is not active").into());
            }
        }
        companies.push(Company {
            code: code.to_owned(),
            states_path,
            journal_path,
            accounts_path: Some(accounts_path),
            account_equivalences_path: Some(account_equivalences_path),
            account_mappings: Some(account_mappings),
        });
    }
    if companies.len() < 2 {
        return Err("independent-company consolidation needs at least two companies".into());
    }
    Ok(companies)
}

fn load_mappings(path: &Path) -> Result<HashMap<SourceVoucherKey, Mapping>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "voucher map")?;
    let company = column(&headers, "company")?;
    let source_subjournal = column(&headers, "source_subjournal")?;
    let source_voucher = column(&headers, "source_voucher")?;
    let target_subjournal = column(&headers, "target_subjournal")?;
    let target_voucher = column(&headers, "target_voucher")?;
    let mut mappings = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("voucher map row {row_number}: wrong number of columns").into());
        }
        let key = (
            row[company].trim().to_owned(),
            row[source_subjournal].trim().to_owned(),
            row[source_voucher].trim().to_owned(),
        );
        let target = (
            row[target_subjournal].trim().to_owned(),
            row[target_voucher].trim().to_owned(),
        );
        if key.0.is_empty()
            || key.1.is_empty()
            || key.2.is_empty()
            || target.0.is_empty()
            || target.1.is_empty()
        {
            return Err(format!("voucher map row {row_number}: fields cannot be empty").into());
        }
        if mappings.insert(key, Mapping { target }).is_some() {
            return Err(format!("voucher map row {row_number}: duplicate source mapping").into());
        }
    }
    Ok(mappings)
}

fn resolve_path(base: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    }
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}
