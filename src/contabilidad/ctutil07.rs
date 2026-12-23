use super::{comprobantes, plan_de_cuentas};
use crate::vouchers::{column, deleted, journal_row_is_deleted};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

type VoucherKey = (String, String);

struct VoucherGroup {
    key: VoucherKey,
    date: String,
    rows: Vec<csv::StringRecord>,
    row_indices: Vec<usize>,
}

pub fn preparar(
    states: &Path,
    journal: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    source_annexes: &Path,
    target_annexes: &Path,
    month: &str,
    journal_output: &Path,
    states_output: &Path,
    annexes_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    let month_prefix = format!("{month}-");

    let states_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let source_accounts_data = fs::read(source_accounts)?;
    let target_accounts_data = fs::read(target_accounts)?;
    let source_annexes_data = fs::read(source_annexes)?;
    let target_annexes_data = fs::read(target_annexes)?;
    let source_chart = plan_de_cuentas::load_account_settings(&source_accounts_data)?;
    let target_chart = plan_de_cuentas::load_account_settings(&target_accounts_data)?;
    let source_names = plan_de_cuentas::load_active_account_names(&source_accounts_data)?;
    let target_names = plan_de_cuentas::load_active_account_names(&target_accounts_data)?;
    let account_map = load_external_accounts(
        &source_accounts_data,
        &source_chart,
        &source_names,
        &target_chart,
        &target_names,
    )?;
    let annex_merge = super::ctanex07::merge_data(&source_annexes_data, &target_annexes_data)?;

    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    comprobantes::unique_columns(&journal_headers, "journal")?;
    let date_column = column(&journal_headers, "date")?;
    let subjournal_column = column(&journal_headers, "subjournal")?;
    let voucher_column = column(&journal_headers, "voucher")?;
    let account_column = column(&journal_headers, "account")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let journal_rows = journal_reader.records().collect::<Result<Vec<_>, _>>()?;

    let mut groups = Vec::<VoucherGroup>::new();
    let mut positions = HashMap::<VoucherKey, usize>::new();
    for (index, row) in journal_rows.iter().enumerate() {
        if row.len() != journal_headers.len() {
            return Err(format!("journal row {}: wrong number of columns", index + 2).into());
        }
        let date = &row[date_column];
        let subjournal = &row[subjournal_column];
        let voucher = &row[voucher_column];
        if !comprobantes::valid_date(date) || subjournal.is_empty() || voucher.is_empty() {
            return Err(format!("journal row {}: invalid voucher key or date", index + 2).into());
        }
        if !date.starts_with(&month_prefix) {
            continue;
        }
        let key = (subjournal.to_owned(), voucher.to_owned());
        if let Some(position) = positions.get(&key).copied() {
            let group = &mut groups[position];
            if group.date != *date {
                return Err(format!("voucher {}/{} has more than one date", key.0, key.1).into());
            }
            group.rows.push(row.clone());
            group.row_indices.push(index);
        } else {
            positions.insert(key.clone(), groups.len());
            groups.push(VoucherGroup {
                key,
                date: date.to_owned(),
                rows: vec![row.clone()],
                row_indices: vec![index],
            });
        }
    }

    let selected = groups.iter().collect::<Vec<_>>();
    if selected.is_empty() {
        return Err("no vouchers matched the selected month".into());
    }
    let selected_keys = selected
        .iter()
        .map(|group| group.key.clone())
        .collect::<HashSet<_>>();

    let mut states_reader = csv::Reader::from_reader(states_data.as_slice());
    let states_headers = states_reader.headers()?.clone();
    comprobantes::unique_columns(&states_headers, "states")?;
    let state_date = column(&states_headers, "date")?;
    let state_subjournal = column(&states_headers, "subjournal")?;
    let state_voucher = column(&states_headers, "voucher")?;
    let status = column(&states_headers, "status")?;
    let finalized_hash = column(&states_headers, "finalized_hash")?;

    let state_rows = states_reader.records().collect::<Result<Vec<_>, _>>()?;
    let mut selected_states = HashMap::<VoucherKey, csv::StringRecord>::new();
    for (index, row) in state_rows.iter().enumerate() {
        if row.len() != states_headers.len() {
            return Err(format!("state row {}: wrong number of columns", index + 2).into());
        }
        if !row[state_date].starts_with(&month_prefix) {
            continue;
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        if selected_keys.contains(&key)
            && selected_states.insert(key.clone(), row.clone()).is_some()
        {
            return Err(format!("duplicate state for voucher {}/{}", key.0, key.1).into());
        }
    }

    let mut converted_rows = HashMap::<usize, csv::StringRecord>::new();
    let mut converted_states = HashMap::<VoucherKey, csv::StringRecord>::new();
    let mut summary_rows = Vec::with_capacity(selected.len());
    for group in &selected {
        let mut state = selected_states
            .get(&group.key)
            .cloned()
            .ok_or_else(|| format!("missing state for voucher {}/{}", group.key.0, group.key.1))?;
        let state_status = state[status].to_owned();
        if state[state_date] != group.date
            || !comprobantes::valid_date(&state[state_date])
            || !matches!(state_status.as_str(), "P" | "F")
            || (state_status == "P" && !state[finalized_hash].is_empty())
            || (state_status == "F" && state[finalized_hash].is_empty())
        {
            return Err(
                format!("invalid state for voucher {}/{}", group.key.0, group.key.1).into(),
            );
        }
        if state_status == "F" {
            comprobantes::validar_comprobante_finalizado(
                &journal_headers,
                &group.rows,
                &state[finalized_hash],
            )?;
        }

        let mut active_rows = Vec::new();
        let mut remapped = 0usize;
        for (row, row_index) in group.rows.iter().zip(&group.row_indices) {
            if journal_row_is_deleted(row, deleted_column, row_index + 2)? {
                continue;
            }
            let source_account = &row[account_column];
            let target_account = account_map.get(source_account).ok_or_else(|| {
                format!(
                    "voucher {}/{} uses source account {source_account} without PCTAEXT mapping",
                    group.key.0, group.key.1
                )
            })?;
            let mut converted_fields = row.iter().map(str::to_owned).collect::<Vec<_>>();
            if source_account != target_account {
                remapped += 1;
            }
            converted_fields[account_column] = target_account.clone();
            let converted = csv::StringRecord::from(converted_fields);
            converted_rows.insert(*row_index, converted.clone());
            active_rows.push(converted);
        }
        if active_rows.is_empty() {
            return Err(format!(
                "voucher {}/{} has no active journal details",
                group.key.0, group.key.1
            )
            .into());
        }
        if state_status == "F" {
            let serialized = comprobantes::write_voucher_rows(&journal_headers, &active_rows)?;
            let mut state_fields = state.iter().map(str::to_owned).collect::<Vec<_>>();
            state_fields[finalized_hash] = comprobantes::voucher_hash(&serialized);
            state = csv::StringRecord::from(state_fields);
            comprobantes::validar_comprobante_finalizado(
                &journal_headers,
                &active_rows,
                &state[finalized_hash],
            )?;
        }
        summary_rows.push((
            group.key.clone(),
            group.date.clone(),
            state_status,
            active_rows.len(),
            remapped,
        ));
        converted_states.insert(group.key.clone(), state);
    }

    let mut converted_journal = csv::Writer::from_writer(Vec::new());
    converted_journal.write_record(&journal_headers)?;
    for index in 0..journal_rows.len() {
        if let Some(converted) = converted_rows.get(&index) {
            converted_journal.write_record(converted)?;
        }
    }
    let converted_journal = converted_journal.into_inner()?;

    let mut converted_state_csv = csv::Writer::from_writer(Vec::new());
    converted_state_csv.write_record(&states_headers)?;
    for row in &state_rows {
        if !row[state_date].starts_with(&month_prefix) {
            continue;
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        if let Some(converted) = converted_states.get(&key) {
            converted_state_csv.write_record(converted)?;
        }
    }
    let converted_state_csv = converted_state_csv.into_inner()?;

    comprobantes::write_new_files(
        &[
            (journal_output, &converted_journal),
            (states_output, &converted_state_csv),
            (annexes_output, &annex_merge.data),
        ],
        &[
            states,
            journal,
            source_accounts,
            target_accounts,
            source_annexes,
            target_annexes,
        ],
    )?;

    let mut summary = csv::Writer::from_writer(out);
    summary.write_record([
        "record_type",
        "subjournal",
        "voucher",
        "date",
        "status",
        "detail_lines",
        "accounts_remapped",
        "annexes_added",
        "annexes_already_present",
    ])?;
    for (key, date, status, detail_lines, remapped) in summary_rows {
        summary.write_record([
            "voucher".to_owned(),
            key.0,
            key.1,
            date,
            status,
            detail_lines.to_string(),
            remapped.to_string(),
            String::new(),
            String::new(),
        ])?;
    }
    summary.write_record([
        "annexes".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        annex_merge.added.to_string(),
        annex_merge.already_present.to_string(),
    ])?;
    summary.flush()?;
    Ok(())
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        || !(1..=12).contains(&month[5..7].parse::<u8>().unwrap_or_default())
    {
        return Err("month must use YYYY-MM with a month from 01 to 12".into());
    }
    Ok(())
}

fn load_external_accounts(
    source_data: &[u8],
    source_chart: &HashMap<String, plan_de_cuentas::AccountSettings>,
    source_names: &HashMap<String, String>,
    target_chart: &HashMap<String, plan_de_cuentas::AccountSettings>,
    target_names: &HashMap<String, String>,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(source_data);
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "source accounts")?;
    let code_column = column(&headers, "code")?;
    let external_column = headers
        .iter()
        .position(|header| header == "legacy_PCTAEXT")
        .ok_or("source accounts need legacy_PCTAEXT imported from PCTAEXT")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut mappings = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("source account row {line}: wrong number of columns").into());
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }
        let source = row[code_column].trim();
        if !source_names.contains_key(source) {
            return Err(
                format!("source account row {line}: account {source} is not active").into(),
            );
        }
        let settings = source_chart
            .get(source)
            .ok_or_else(|| format!("source account row {line}: account {source} is missing"))?;
        if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            continue;
        }
        let target = row[external_column].trim();
        if target.is_empty() {
            return Err(format!("Configure la Cuenta de Exterior de la Cuenta {source}").into());
        }
        if !target_names.contains_key(target) {
            return Err(format!(
                "source account {source} maps to target account {target}, which is not active"
            )
            .into());
        }
        if target_chart.get(target).is_some_and(|settings| {
            settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        }) {
            return Err(format!("source account {source} maps to title account {target}").into());
        }
        if mappings
            .insert(source.to_owned(), target.to_owned())
            .is_some()
        {
            return Err(format!("duplicate source account {source}").into());
        }
    }
    Ok(mappings)
}
