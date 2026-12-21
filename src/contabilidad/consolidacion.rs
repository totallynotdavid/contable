use crate::{
    contabilidad::importes::money,
    contabilidad::{
        comprobantes::{self, EstadoComprobanteTipo, JournalAmounts},
        lado_asiento::LadoAsiento,
        periodos::{self, EstadoPeriodo, MesContable},
        plan_de_cuentas::{self, TipoCuenta},
        tipo_cambio,
    },
    vouchers::{self, column},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const SQL_NUMERIC_14_2_MAX_CENTS: u128 = 99_999_999_999_999;

fn validate_sql_numeric_14_2(field: &str, key: &str, value: i128) -> Result<(), Box<dyn Error>> {
    if value.unsigned_abs() > SQL_NUMERIC_14_2_MAX_CENTS {
        return Err(
            format!("{field} for {key} exceeds the recovered SQL Numeric(14,2) range").into(),
        );
    }
    Ok(())
}

fn accounting_month_from_date(date: &str) -> Result<MesContable, Box<dyn Error>> {
    let month = date.get(..7).ok_or("month must be YYYY-MM")?;
    MesContable::parse(month)
}

fn terminal_currency(
    journal: &Path,
    headers: &csv::StringRecord,
) -> Result<Option<String>, Box<dyn Error>> {
    let Some(currency_column) = headers.iter().position(|header| header == "te_currency") else {
        return Ok(None);
    };
    let amounts = JournalAmounts::from_headers(headers)?;
    if !amounts.has_te_amount() {
        return Err("journal te_currency requires a te_amount column".into());
    }

    let mut currency = None::<String>;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut reader = csv::Reader::from_path(journal)?;
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {line} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, line)? {
            continue;
        }
        let amount = amounts
            .te_amount_if_present(&row, line)?
            .ok_or("journal te_currency requires a te_amount column")?;
        let candidate = row
            .get(currency_column)
            .ok_or_else(|| format!("journal row {line}: te_currency is missing"))?
            .trim();
        if candidate.is_empty() {
            if amount != 0 {
                return Err(format!(
                    "journal row {line}: te_currency is required when te_amount is nonzero"
                )
                .into());
            }
            continue;
        }
        if candidate.eq_ignore_ascii_case("MN") || candidate.eq_ignore_ascii_case("US") {
            return Err(
                format!("journal row {line}: te_currency must be distinct from MN and US").into(),
            );
        }
        if let Some(existing) = &currency {
            if existing != candidate {
                return Err(format!(
                    "journal row {line}: te_currency {candidate} conflicts with {existing}"
                )
                .into());
            }
        } else {
            currency = Some(candidate.to_owned());
        }
    }
    Ok(currency)
}

fn seleccionar_saldo_ctdocu(settings: &plan_de_cuentas::AccountSettings, apet: bool) -> bool {
    settings.balance_level.includes_annex()
        && !settings.annex_type.trim().is_empty()
        && (!apet || matches!(settings.kind, TipoCuenta::A | TipoCuenta::P))
}

pub(crate) fn fecha_contable_de_asiento<'a>(
    row: &'a csv::StringRecord,
    date_column: usize,
    dfeccom2_column: Option<usize>,
    line: usize,
) -> Result<&'a str, Box<dyn Error>> {
    let voucher_date = row.get(date_column).ok_or("journal date is missing")?;
    if !comprobantes::valid_date(voucher_date) {
        return Err(format!("journal row {line}: invalid date").into());
    }
    let balance_date = dfeccom2_column
        .and_then(|column| row.get(column))
        .map(str::trim)
        .filter(|date| !date.is_empty())
        .unwrap_or(voucher_date);
    if !comprobantes::valid_date(balance_date) {
        return Err(format!("journal row {line}: invalid DFECCOM2 date").into());
    }
    Ok(balance_date)
}

pub(crate) fn verificar_meses_hasta(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let cutoff_month = MesContable::parse(month)?;
    verificar_meses_hasta_mes(
        periods,
        states,
        journal,
        accounts,
        rates,
        cutoff_month,
        cost_centers,
        annexes,
        document_types,
    )
}

pub(crate) fn verificar_meses_hasta_mes(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cutoff_month: MesContable,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let states_data = fs::read(states)?;
    comprobantes::translate_journal(&journal_data)?;

    let mut months = BTreeSet::new();
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let row_month = accounting_month_from_date(&row[date])?;
        if row_month <= cutoff_month {
            months.insert(row_month);
        }
    }

    let mut state_reader = csv::Reader::from_reader(states_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    for row in state_reader.records() {
        let row = row?;
        let voucher_date = &row[state_date];
        if !comprobantes::valid_date(voucher_date) {
            return Err("invalid voucher status date".into());
        }
        let row_month = accounting_month_from_date(voucher_date)?;
        if row_month <= cutoff_month {
            months.insert(row_month);
        }
    }

    for row_month in months {
        periodos::validar_consolidado_mes(periods, row_month)?;
        verificar_con_referencias_mes(
            states,
            journal,
            accounts,
            rates,
            row_month,
            cost_centers,
            annexes,
            document_types,
            std::io::sink(),
        )?;
    }
    Ok(())
}

pub(crate) fn verificar_vouchers_hasta_fecha(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cutoff: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(cutoff) {
        return Err("cutoff must be YYYY-MM-DD".into());
    }
    let journal_data = fs::read(journal)?;
    let states_data = fs::read(states)?;
    comprobantes::translate_journal(&journal_data)?;

    let cutoff_month = accounting_month_from_date(cutoff)?;
    let mut months = BTreeSet::new();
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if &row[date] <= cutoff {
            months.insert(accounting_month_from_date(&row[date])?);
        }
    }

    let mut state_reader = csv::Reader::from_reader(states_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    for row in state_reader.records() {
        let row = row?;
        let voucher_date = &row[state_date];
        if !comprobantes::valid_date(voucher_date) {
            return Err("invalid voucher status date".into());
        }
        if voucher_date <= cutoff {
            months.insert(accounting_month_from_date(voucher_date)?);
        }
    }

    for month in months {
        let through_date = (month == cutoff_month).then_some(cutoff);
        verificar_vouchers_con_referencias(
            states,
            journal,
            accounts,
            month,
            cost_centers,
            annexes,
            document_types,
            through_date,
            std::io::sink(),
        )?;
    }
    Ok(())
}

pub fn verificar_con_referencias(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    verificar_con_referencias_mes(
        states,
        journal,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
        out,
    )
}

fn verificar_con_referencias_mes(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: MesContable,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    tipo_cambio::validar_tasa_cierre_mes(rates, month)?;
    verificar_vouchers_con_referencias(
        states,
        journal,
        accounts,
        month,
        cost_centers,
        annexes,
        document_types,
        None,
        out,
    )
}

fn verificar_vouchers_con_referencias(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    through_date: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if let Some(date) = through_date {
        if !comprobantes::valid_date(date) || accounting_month_from_date(date)? != month {
            return Err("cutoff must be a valid date in the selected month".into());
        }
    }
    let states = fs::read(states)?;
    let journal = fs::read(journal)?;
    let accounts = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    comprobantes::translate_journal(&journal)?;
    let chart = comprobantes::translate_accounts(&accounts)?;
    let mut state_reader = csv::Reader::from_reader(states.as_slice());
    let h = state_reader.headers()?.clone();
    let sub = column(&h, "subjournal")?;
    let number = column(&h, "voucher")?;
    let status = column(&h, "status")?;
    let state_date = column(&h, "date")?;
    let hash = column(&h, "finalized_hash")?;
    let mut statuses = HashMap::new();
    let mut first_pending_voucher = None;
    for row in state_reader.records() {
        let row = row?;
        let key = (row[sub].to_owned(), row[number].to_owned());
        let voucher_status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        if key.0.is_empty() || key.1.is_empty() || !comprobantes::valid_date(&row[state_date]) {
            return Err("invalid voucher status row".into());
        }
        let status_month = accounting_month_from_date(&row[state_date])?;
        if voucher_status == EstadoComprobanteTipo::Pendiente
            && status_month == month
            && through_date.is_none_or(|cutoff| &row[state_date] <= cutoff)
            && first_pending_voucher.is_none()
        {
            first_pending_voucher = Some(key.clone());
        }
        if statuses
            .insert(
                key,
                (
                    voucher_status,
                    row[state_date].to_owned(),
                    row[hash].to_owned(),
                ),
            )
            .is_some()
        {
            return Err("duplicate voucher status".into());
        }
    }
    if let Some((sub, number)) = first_pending_voucher {
        return Err(format!("pending voucher {sub}/{number}").into());
    }
    let mut reader = csv::Reader::from_reader(journal.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let mut selected = csv::Writer::from_writer(Vec::new());
    selected.write_record(&headers)?;
    let mut vouchers_in_month = BTreeMap::new();
    let mut voucher_rows: BTreeMap<(String, String), Vec<csv::StringRecord>> = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if accounting_month_from_date(&row[date])? != month
            || through_date.is_some_and(|cutoff| &row[date] > cutoff)
        {
            continue;
        }
        let key = (row[sub].to_owned(), row[number].to_owned());
        let state = statuses
            .get(&key)
            .ok_or_else(|| format!("missing status for voucher {}/{}", key.0, key.1))?;
        if state.1 != row[date] {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        if state.0 != EstadoComprobanteTipo::Finalizado {
            return Err(format!("pending voucher {}/{}", key.0, key.1).into());
        }
        vouchers_in_month.insert(key.clone(), state.0);
        voucher_rows.entry(key).or_default().push(row.clone());
        selected.write_record(&row)?;
    }
    for ((sub, number), (_, date, _)) in &statuses {
        if accounting_month_from_date(date)? == month
            && through_date.map_or(true, |cutoff| date.as_str() <= cutoff)
            && !vouchers_in_month.contains_key(&(sub.clone(), number.clone()))
        {
            return Err(format!("missing details for voucher {sub}/{number}").into());
        }
    }
    for (key, rows) in voucher_rows {
        let mut voucher = csv::Writer::from_writer(Vec::new());
        voucher.write_record(&headers)?;
        for row in rows {
            voucher.write_record(&row)?;
        }
        let digest = comprobantes::voucher_hash(&voucher.into_inner()?);
        if statuses[&key].2 != digest {
            return Err(format!("voucher {}/{} changed since finalization", key.0, key.1).into());
        }
    }
    if vouchers_in_month.is_empty() {
        return Err("no vouchers in month".into());
    }
    let selected = selected.into_inner()?;
    comprobantes::validate_account_types_with_references(
        &accounts,
        &selected,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
    )?;
    let details = comprobantes::translate_journal(&selected)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher in month".into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["subjournal", "voucher", "status"])?;
    for ((sub, voucher), status) in vouchers_in_month {
        writer.write_record([sub.as_str(), voucher.as_str(), status.code()])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn previo(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    consolidar(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        EstadoPeriodo::Previo,
        cost_centers,
        annexes,
        document_types,
        out,
    )
}

pub fn definitivo(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    consolidar(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        EstadoPeriodo::Definitivo,
        cost_centers,
        annexes,
        document_types,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    kind: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ejecutar_con_transferencias(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        kind,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar_con_transferencias(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    kind: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    transfers: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ejecutar_con_transferencias_distribucion(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        kind,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        transfers,
        false,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar_con_transferencias_distribucion(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    kind: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    transfers: Option<&Path>,
    distribution_enabled: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    ejecutar_con_tablas_generales(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        kind,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        transfers,
        distribution_enabled,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ejecutar_con_tablas_generales(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    kind: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    transfers: Option<&Path>,
    distribution_enabled: bool,
    general_tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let status = match kind {
        "previo" => EstadoPeriodo::Previo,
        "definitivo" => EstadoPeriodo::Definitivo,
        _ => return Err("consolidation type must be previo or definitivo".into()),
    };
    let month_value = MesContable::parse(month)?;
    let general_tables_data = general_tables.map(fs::read).transpose()?;
    let apet_enabled = general_tables
        .map(|path| super::parametros_generales::habilitado(path, "APET"))
        .transpose()?
        .unwrap_or(false);
    let original_periods = fs::read(periods)?;
    let original_inputs_sha256 = snapshot_sha256(
        states,
        journal,
        accounts,
        rates,
        cost_centers,
        annexes,
        document_types,
    )?;
    periodos::validar_abierto_mes(periods, month_value)?;
    verificar_con_referencias_mes(
        states,
        journal,
        accounts,
        rates,
        month_value,
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let original_states = fs::read(states)?;
    let original_journal = fs::read(journal)?;
    validate_finalized_hashes(&original_states, &original_journal)?;
    let account_data = fs::read(accounts)?;
    let transfer_data = transfers.map(fs::read).transpose()?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let (journal_output, fixed_count, transfer_count) = apply_automatic_postings(
        &original_journal,
        &account_data,
        month_value,
        transfer_data.as_deref(),
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        distribution_enabled,
    )?;
    let states_output = update_finalized_hashes(&original_states, &journal_output)?;

    let mut summary_data = Vec::new();
    super::salida::write_new_directory_with(output_dir, |staging| {
        let journal_path = staging.join("journal.csv");
        let states_path = staging.join("states.csv");
        let periods_path = staging.join("periods.csv");
        let balances_path = staging.join("balances.csv");
        let document_balances_path = staging.join("document-balances.csv");
        write_new_file(&journal_path, &journal_output)?;
        write_new_file(&states_path, &states_output)?;
        verificar_con_referencias_mes(
            &states_path,
            &journal_path,
            accounts,
            rates,
            month_value,
            cost_centers,
            annexes,
            document_types,
            std::io::sink(),
        )?;
        let output_snapshot_sha256 = snapshot_sha256(
            &states_path,
            &journal_path,
            accounts,
            rates,
            cost_centers,
            annexes,
            document_types,
        )?;
        let mut period_data = Vec::new();
        periodos::registrar_estado_mes(
            periods,
            month_value,
            status,
            &output_snapshot_sha256,
            &mut period_data,
        )?;
        write_new_file(&periods_path, &period_data)?;

        let mut balances = Vec::new();
        escribir_saldos_cuenta(
            &periods_path,
            &states_path,
            &journal_path,
            accounts,
            rates,
            month_value,
            cost_centers,
            annexes,
            document_types,
            apet_enabled,
            &mut balances,
        )?;
        write_new_file(&balances_path, &balances)?;

        let mut document_balances = Vec::new();
        escribir_saldos_documento_con_apet(
            &journal_path,
            accounts,
            month_value,
            apet_enabled,
            &mut document_balances,
        )?;
        write_new_file(&document_balances_path, &document_balances)?;

        if fs::read(periods)? != original_periods
            || transfers.map(fs::read).transpose()? != transfer_data
            || general_tables.map(fs::read).transpose()? != general_tables_data
            || snapshot_sha256(
                states,
                journal,
                accounts,
                rates,
                cost_centers,
                annexes,
                document_types,
            )? != original_inputs_sha256
        {
            return Err(
                "consolidation inputs differ from the captured snapshot; retry with a stable dataset"
                    .into(),
            );
        }

        let output_journal = output_dir.join("journal.csv");
        let output_states = output_dir.join("states.csv");
        let output_periods = output_dir.join("periods.csv");
        let output_balances = output_dir.join("balances.csv");
        let mut summary = csv::Writer::from_writer(&mut summary_data);
        summary.write_record([
            "month",
            "type",
            "parity_status",
            "fixed_destination_details",
            "cost_center_transfer_details",
            "journal_file",
            "states_file",
            "periods_file",
            "balances_file",
        ])?;
        let month_code = month_value.code();
        summary.write_record([
            month_code.as_str(),
            kind,
            "partial",
            &fixed_count.to_string(),
            &transfer_count.to_string(),
            output_journal.to_string_lossy().as_ref(),
            output_states.to_string_lossy().as_ref(),
            output_periods.to_string_lossy().as_ref(),
            output_balances.to_string_lossy().as_ref(),
        ])?;
        summary.flush()?;
        Ok(())
    })?;
    out.write_all(&summary_data)?;
    Ok(())
}

pub(crate) fn escribir_saldos_documento_verificados(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    escribir_saldos_documento(journal, accounts, month, None, out)
}

fn escribir_saldos_documento_con_apet(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    apet: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    escribir_saldos_documento(journal, accounts, month, Some(apet), out)
}

fn escribir_saldos_documento(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    apet: Option<bool>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    #[derive(Default)]
    struct DocumentBalance {
        amounts: [i128; 3],
        prior_amounts: [i128; 3],
        debit_amounts: [i128; 3],
        credit_amounts: [i128; 3],
        document_date_raw: String,
        first_commit_date: String,
        last_commit_date: String,
        due_date_raw: String,
        first_glosa: String,
        first_detail_currency: String,
        first_area: String,
        first_subjournal: String,
        first_voucher: String,
        first_us_amount: i128,
        first_mn_amount: i128,
        account_annex_type: String,
        first_row: usize,
        metadata_set: bool,
        included: bool,
    }

    struct DocumentColumns {
        annex: usize,
        document_type: usize,
        document_number: usize,
        subjournal: usize,
        voucher: usize,
        side: usize,
        amounts: JournalAmounts,
        deleted: Option<usize>,
        detail_currency: Option<usize>,
        glosa: Option<usize>,
        area: Option<usize>,
    }

    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts)?)?;
    let has_document_accounts = account_settings.values().any(|settings| {
        settings.balance_level.includes_document()
            && apet.is_none_or(|enabled| seleccionar_saldo_ctdocu(settings, enabled))
    });
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let document_commit_date = headers.iter().position(|header| header == "dfeccom2");
    let document_date = headers
        .iter()
        .position(|header| header == "legacy_dfecdoc2");
    let document_due_date = headers
        .iter()
        .position(|header| header == "legacy_dfecven2");
    let account = column(&headers, "account")?;
    let detail_currency = headers.iter().position(|header| header == "legacy_dcodmon");
    let glosa = headers.iter().position(|header| header == "memo");
    let area = headers.iter().position(|header| header == "area");
    let has_te_amount = headers.iter().any(|header| header == "te_amount");
    let terminal_currency = terminal_currency(journal, &headers)?;
    let mut document_columns = None::<DocumentColumns>;
    let mut totals = BTreeMap::<(String, String, String, String), DocumentBalance>::new();
    if has_document_accounts {
        document_columns = Some(DocumentColumns {
            annex: column(&headers, "annex")?,
            document_type: column(&headers, "document_type")?,
            document_number: column(&headers, "document_number")?,
            subjournal: column(&headers, "subjournal")?,
            voucher: column(&headers, "voucher")?,
            side: column(&headers, "side")?,
            amounts: JournalAmounts::from_headers(&headers)?,
            deleted: headers.iter().position(|header| header == "_deleted"),
            detail_currency,
            glosa,
            area,
        });
    }

    if let Some(columns) = document_columns {
        for (index, result) in reader.records().enumerate() {
            let row = result?;
            let line = index + 2;
            if row.len() != headers.len() {
                return Err(format!("journal row {line} has the wrong number of columns").into());
            }
            if vouchers::journal_row_is_deleted(&row, columns.deleted, line)? {
                continue;
            }
            let balance_date = fecha_contable_de_asiento(&row, date, document_commit_date, line)?;
            let row_month = accounting_month_from_date(balance_date)?;
            let outside_month = row_month > month;
            let account_code = row.get(account).ok_or("journal account is missing")?;
            let Some(settings) = account_settings.get(account_code) else {
                if outside_month {
                    continue;
                }
                return Err(format!("journal row {line}: unknown account {account_code}").into());
            };
            if !settings.balance_level.includes_document()
                || apet.is_some_and(|enabled| !seleccionar_saldo_ctdocu(settings, enabled))
            {
                continue;
            }
            let key = (
                account_code.to_owned(),
                row.get(columns.annex).unwrap_or_default().trim().to_owned(),
                row.get(columns.document_type)
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
                row.get(columns.document_number)
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            );
            let balance = totals.entry(key).or_default();
            if !balance.metadata_set {
                let (first_mn_amount, first_us_amount) = columns
                    .amounts
                    .both(&row, line)
                    .map_err(|error| format!("journal row {line}: {error}"))?;
                balance.document_date_raw = document_date
                    .and_then(|column| row.get(column))
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                balance.first_commit_date = balance_date.to_owned();
                balance.due_date_raw = document_due_date
                    .and_then(|column| row.get(column))
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                balance.first_glosa = columns
                    .glosa
                    .and_then(|column| row.get(column))
                    .unwrap_or_default()
                    .to_owned();
                balance.first_detail_currency = columns
                    .detail_currency
                    .and_then(|column| row.get(column))
                    .unwrap_or_default()
                    .to_owned();
                balance.first_area = columns
                    .area
                    .and_then(|column| row.get(column))
                    .unwrap_or_default()
                    .to_owned();
                balance.first_subjournal =
                    row.get(columns.subjournal).unwrap_or_default().to_owned();
                balance.first_voucher = row.get(columns.voucher).unwrap_or_default().to_owned();
                balance.first_us_amount = first_us_amount;
                balance.first_mn_amount = first_mn_amount;
                balance.account_annex_type = settings.annex_type.clone();
                balance.first_row = line;
                balance.metadata_set = true;
            }
            if outside_month {
                continue;
            }
            balance.included = true;
            balance.last_commit_date = balance_date.to_owned();
            let (mn_amount, us_amount) = columns
                .amounts
                .both(&row, line)
                .map_err(|error| format!("journal row {line}: {error}"))?;
            let side_code = row
                .get(columns.side)
                .ok_or("journal debit/credit side is missing")?;
            let accounting_side = LadoAsiento::from_detail_code(side_code).ok_or_else(|| {
                format!("journal row {line}: invalid debit/credit side {side_code}")
            })?;
            let is_opening = row
                .get(columns.subjournal)
                .ok_or("journal subjournal is missing")?
                .starts_with("00");
            let signed = match accounting_side {
                LadoAsiento::Debe => [mn_amount, us_amount, 0],
                LadoAsiento::Haber => [
                    mn_amount.checked_neg().ok_or("document balance overflow")?,
                    us_amount.checked_neg().ok_or("document balance overflow")?,
                    0,
                ],
            };
            let mut signed = signed;
            let te_amount = columns.amounts.te_amount_if_present(&row, line)?;
            if let Some(te_amount) = te_amount {
                signed[2] = match accounting_side {
                    LadoAsiento::Debe => te_amount,
                    LadoAsiento::Haber => {
                        te_amount.checked_neg().ok_or("document balance overflow")?
                    }
                };
            }
            for (total, amount) in balance.amounts.iter_mut().zip(signed) {
                *total = total
                    .checked_add(amount)
                    .ok_or("document balance overflow")?;
            }
            let raw_amounts = [mn_amount, us_amount, te_amount.unwrap_or_default()];
            if row_month < month || is_opening {
                for (total, amount) in balance.prior_amounts.iter_mut().zip(signed) {
                    *total = total
                        .checked_add(amount)
                        .ok_or("document balance overflow")?;
                }
            } else {
                let movement = match accounting_side {
                    LadoAsiento::Debe => &mut balance.debit_amounts,
                    LadoAsiento::Haber => &mut balance.credit_amounts,
                };
                for (total, amount) in movement.iter_mut().zip(raw_amounts) {
                    *total = total
                        .checked_add(amount)
                        .ok_or("document balance overflow")?;
                }
            }
        }
    }

    let month_code = month.code();
    let mut writer = csv::Writer::from_writer(out);
    let mut output_headers = vec![
        "month",
        "account",
        "annex",
        "document_type",
        "document_number",
        "document_date",
        "first_commit_date",
        "last_commit_date",
        "due_date",
        "first_glosa",
        "first_detail_currency",
        "first_area",
        "account_annex_type",
        "first_subjournal",
        "first_voucher",
        "first_us_amount",
        "first_mn_amount",
        "mn_prior_balance",
        "mn_debit",
        "mn_credit",
        "mn_balance",
        "us_prior_balance",
        "us_debit",
        "us_credit",
        "us_balance",
    ];
    if has_te_amount {
        // CreaCTDOCUTE omits A1TEIMPO1, so the temporary table's default is zero.
        output_headers.extend([
            "te_currency",
            "legacy_te_initial_amount",
            "te_prior_balance",
            "te_debit",
            "te_credit",
            "te_balance",
        ]);
    }
    output_headers.push("parity_status");
    writer.write_record(output_headers)?;
    for ((account, annex, document_type, document_number), balance) in totals {
        if !balance.included {
            continue;
        }
        let key = format!("account {account}, document {annex}/{document_type}/{document_number}");
        for (field, value) in [
            ("A1USIMPO1", balance.first_us_amount),
            ("A1MNIMPO1", balance.first_mn_amount),
            ("A1USSALDO", balance.amounts[1]),
            ("A1MNSALDO", balance.amounts[0]),
            ("A1USDEBE", balance.debit_amounts[1]),
            ("A1USHABER", balance.credit_amounts[1]),
            ("A1MNDEBE", balance.debit_amounts[0]),
            ("A1MNHABER", balance.credit_amounts[0]),
            ("A1TESALDO", balance.amounts[2]),
            ("A1TEDEBE", balance.debit_amounts[2]),
            ("A1TEHABER", balance.credit_amounts[2]),
        ] {
            validate_sql_numeric_14_2(field, &key, value)?;
        }
        let normalized_document_date = normalize_optional_legacy_date(
            Some(&balance.document_date_raw),
            "DFECDOC2",
            balance.first_row,
        )?;
        let normalized_due_date = normalize_optional_legacy_date(
            Some(&balance.due_date_raw),
            "DFECVEN2",
            balance.first_row,
        )?
        .or(normalized_document_date.clone())
        .unwrap_or_default();
        let mut output = vec![
            month_code.clone(),
            account,
            annex,
            document_type,
            document_number,
            normalized_document_date.unwrap_or_default(),
            balance.first_commit_date,
            balance.last_commit_date,
            normalized_due_date,
            balance.first_glosa,
            balance.first_detail_currency,
            balance.first_area,
            balance.account_annex_type,
            balance.first_subjournal,
            balance.first_voucher,
            money(balance.first_us_amount),
            money(balance.first_mn_amount),
            money(balance.prior_amounts[0]),
            money(balance.debit_amounts[0]),
            money(balance.credit_amounts[0]),
            money(balance.amounts[0]),
            money(balance.prior_amounts[1]),
            money(balance.debit_amounts[1]),
            money(balance.credit_amounts[1]),
            money(balance.amounts[1]),
        ];
        if has_te_amount {
            output.extend([
                terminal_currency.clone().unwrap_or_default(),
                money(0),
                money(balance.prior_amounts[2]),
                money(balance.debit_amounts[2]),
                money(balance.credit_amounts[2]),
                money(balance.amounts[2]),
            ]);
        }
        output.push("partial".to_owned());
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

fn normalize_optional_legacy_date(
    value: Option<&str>,
    field: &str,
    row: usize,
) -> Result<Option<String>, Box<dyn Error>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let date_value = value.get(..10).unwrap_or(value);
    let iso = time::format_description::parse_borrowed::<3>("[year]-[month]-[day]")?;
    let dmy = time::format_description::parse_borrowed::<3>("[day]/[month]/[year]")?;
    let parsed = time::Date::parse(date_value, &iso)
        .or_else(|_| time::Date::parse(date_value, &dmy))
        .map_err(|_| format!("journal row {row}: invalid {field} date"))?;
    let output = time::format_description::parse_borrowed::<3>("[year]-[month]-[day]")?;
    Ok(Some(parsed.format(&output)?))
}

#[allow(clippy::too_many_arguments)]
fn escribir_saldos_cuenta(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: MesContable,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    apet: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    verificar_meses_hasta_mes(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
    )?;
    escribir_saldos_cuenta_verificada(journal, accounts, month, Some(apet), out)
}

pub(crate) fn escribir_saldos_cuenta_verificados(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    escribir_saldos_cuenta_verificada(journal, accounts, month, None, out)
}

fn escribir_saldos_cuenta_verificada(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
    apet: Option<bool>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_settings = plan_de_cuentas::load_account_settings(&fs::read(accounts)?)?;

    #[derive(Default)]
    struct Balances {
        mn_opening: i128,
        mn_prior: i128,
        mn_current: i128,
        us_opening: i128,
        us_prior: i128,
        us_current: i128,
        te_opening: i128,
        te_prior: i128,
        te_current: i128,
    }

    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let balance_date_column = headers.iter().position(|header| header == "dfeccom2");
    let account = column(&headers, "account")?;
    let subjournal = column(&headers, "subjournal")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let has_te_amount = amounts.has_te_amount();
    let terminal_currency = terminal_currency(journal, &headers)?;
    let annex = headers.iter().position(|header| header == "annex");
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String, String), Balances>::new();

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if vouchers::journal_row_is_deleted(&row, deleted, index + 2)? {
            continue;
        }
        let balance_date = fecha_contable_de_asiento(&row, date, balance_date_column, index + 2)?;
        let row_month = accounting_month_from_date(balance_date)?;
        if row_month > month {
            continue;
        }
        let account_code = row.get(account).ok_or("journal account is missing")?;
        let is_opening = row
            .get(subjournal)
            .ok_or("journal subjournal is missing")?
            .starts_with("00");
        if account_code.is_empty() {
            return Err(format!("journal row {}: account is required", index + 2).into());
        }
        let account_settings = account_settings
            .get(account_code)
            .ok_or_else(|| format!("journal row {}: unknown account {account_code}", index + 2))?;
        if apet.is_some_and(|enabled| !seleccionar_saldo_ctdocu(account_settings, enabled)) {
            continue;
        }
        let (mn_amount, us_amount) = amounts
            .both(&row, index + 2)
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let side_code = row
            .get(side)
            .ok_or("journal debit/credit side is missing")?;
        let accounting_side = LadoAsiento::from_detail_code(side_code).ok_or_else(|| {
            format!(
                "journal row {}: invalid debit/credit side {side_code}",
                index + 2
            )
        })?;
        let sign = |amount: i128| match accounting_side {
            LadoAsiento::Debe => Ok(amount),
            LadoAsiento::Haber => amount.checked_neg().ok_or("account balance overflow"),
        };
        let te_amount = amounts
            .te_amount_if_present(&row, index + 2)?
            .map(sign)
            .transpose()?;
        let mn_amount = sign(mn_amount)?;
        let us_amount = sign(us_amount)?;
        let key = (
            account_code.to_owned(),
            account_settings.annex_type.clone(),
            annex
                .and_then(|column| row.get(column))
                .unwrap_or_default()
                .trim()
                .to_owned(),
        );
        let balance = totals.entry(key).or_default();
        balance.mn_current = balance
            .mn_current
            .checked_add(mn_amount)
            .ok_or("account balance overflow")?;
        balance.us_current = balance
            .us_current
            .checked_add(us_amount)
            .ok_or("account balance overflow")?;
        if let Some(te_amount) = te_amount {
            balance.te_current = balance
                .te_current
                .checked_add(te_amount)
                .ok_or("account balance overflow")?;
        }
        if is_opening {
            balance.mn_opening = balance
                .mn_opening
                .checked_add(mn_amount)
                .ok_or("account balance overflow")?;
            balance.us_opening = balance
                .us_opening
                .checked_add(us_amount)
                .ok_or("account balance overflow")?;
            if let Some(te_amount) = te_amount {
                balance.te_opening = balance
                    .te_opening
                    .checked_add(te_amount)
                    .ok_or("account balance overflow")?;
            }
        }
        if row_month < month || is_opening {
            balance.mn_prior = balance
                .mn_prior
                .checked_add(mn_amount)
                .ok_or("account balance overflow")?;
            balance.us_prior = balance
                .us_prior
                .checked_add(us_amount)
                .ok_or("account balance overflow")?;
            if let Some(te_amount) = te_amount {
                balance.te_prior = balance
                    .te_prior
                    .checked_add(te_amount)
                    .ok_or("account balance overflow")?;
            }
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    let month_code = month.code();
    let mut output_headers = vec![
        "month",
        "account",
        "annex_type",
        "balance_level",
        "annex",
        "mn_opening_balance",
        "mn_prior_balance",
        "mn_balance",
        "us_opening_balance",
        "us_prior_balance",
        "us_balance",
    ];
    if has_te_amount {
        output_headers.extend([
            "te_currency",
            "te_opening_balance",
            "te_prior_balance",
            "te_balance",
        ]);
    }
    output_headers.push("parity_status");
    writer.write_record(output_headers)?;
    for ((account, annex_type, annex), balance) in totals {
        let key = format!("account {account}, annex {annex}");
        for (field, value) in [
            ("AAMNSALI", balance.mn_opening),
            ("AAMNSALAN", balance.mn_prior),
            ("AAMNSALDO", balance.mn_current),
            ("AAUSSALI", balance.us_opening),
            ("AAUSSALAN", balance.us_prior),
            ("AAUSSALDO", balance.us_current),
            ("AATESALI", balance.te_opening),
            ("AATESALAN", balance.te_prior),
            ("AATESALDO", balance.te_current),
        ] {
            validate_sql_numeric_14_2(field, &key, value)?;
        }
        let balance_level = account_settings
            .get(&account)
            .ok_or_else(|| format!("balance account {account} is missing from the chart"))?
            .balance_level
            .code();
        let mut output = vec![
            month_code.clone(),
            account,
            annex_type,
            balance_level.to_owned(),
            annex,
            money(balance.mn_opening),
            money(balance.mn_prior),
            money(balance.mn_current),
            money(balance.us_opening),
            money(balance.us_prior),
            money(balance.us_current),
        ];
        if has_te_amount {
            output.extend([
                terminal_currency.clone().unwrap_or_default(),
                money(balance.te_opening),
                money(balance.te_prior),
                money(balance.te_current),
            ]);
        }
        output.push("partial".to_owned());
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn reconstruir_saldos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cutoff: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    reconstruir_saldos_con_tablas_generales(
        periods,
        states,
        journal,
        accounts,
        rates,
        cutoff,
        output_dir,
        cost_centers,
        annexes,
        document_types,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn reconstruir_saldos_con_tablas_generales(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cutoff: &str,
    output_dir: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    general_tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let cutoff = MesContable::parse(cutoff)?;
    let general_tables_data = general_tables.map(fs::read).transpose()?;
    let apet_enabled = general_tables
        .map(|path| super::parametros_generales::habilitado(path, "APET"))
        .transpose()?
        .unwrap_or(false);
    let original_periods = fs::read(periods)?;
    let original_inputs_sha256 = snapshot_sha256(
        states,
        journal,
        accounts,
        rates,
        cost_centers,
        annexes,
        document_types,
    )?;
    let mut reader = csv::Reader::from_reader(original_periods.as_slice());
    let headers = reader.headers()?.clone();
    let month_column = column(&headers, "month")?;
    let mut months = BTreeSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("period row {} has the wrong number of fields", index + 2).into());
        }
        let month = MesContable::parse(&row[month_column])?;
        if month <= cutoff {
            periodos::validar_consolidado_mes(periods, month)?;
            months.insert(month);
        }
    }
    if !months.contains(&cutoff) {
        return Err(format!(
            "cutoff month {} has no recorded consolidation",
            cutoff.code()
        )
        .into());
    }

    verificar_meses_hasta_mes(
        periods,
        states,
        journal,
        accounts,
        rates,
        cutoff,
        cost_centers,
        annexes,
        document_types,
    )?;

    let mut manifest_data = Vec::new();
    super::salida::write_new_directory_with(output_dir, |staging| {
        let mut manifest = csv::Writer::from_writer(Vec::new());
        manifest.write_record(["month", "file", "parity_status"])?;
        for month in &months {
            let month_code = month.code();
            let file_name = format!("balances-{month_code}.csv");
            let document_file_name = format!("document-balances-{month_code}.csv");
            let mut balances = Vec::new();
            escribir_saldos_cuenta_verificada(
                journal,
                accounts,
                *month,
                Some(apet_enabled),
                &mut balances,
            )?;
            write_new_file(&staging.join(&file_name), &balances)?;
            manifest.write_record([month_code.as_str(), file_name.as_str(), "partial"])?;
            let mut document_balances = Vec::new();
            escribir_saldos_documento_con_apet(
                journal,
                accounts,
                *month,
                apet_enabled,
                &mut document_balances,
            )?;
            write_new_file(&staging.join(&document_file_name), &document_balances)?;
            manifest.write_record([month_code.as_str(), document_file_name.as_str(), "partial"])?;
            if *month == cutoff {
                write_new_file(&staging.join("balances.csv"), &balances)?;
                manifest.write_record([month_code.as_str(), "balances.csv", "partial"])?;
                write_new_file(&staging.join("document-balances.csv"), &document_balances)?;
                manifest.write_record([month_code.as_str(), "document-balances.csv", "partial"])?;
            }
        }
        manifest_data = manifest.into_inner()?;
        if fs::read(periods)? != original_periods
            || general_tables.map(fs::read).transpose()? != general_tables_data
            || snapshot_sha256(
                states,
                journal,
                accounts,
                rates,
                cost_centers,
                annexes,
                document_types,
            )? != original_inputs_sha256
        {
            return Err(
                "balance rebuild inputs differ from the captured snapshot; retry with a stable dataset"
                    .into(),
            );
        }
        write_new_file(&staging.join("rebuild.csv"), &manifest_data)?;
        Ok(())
    })?;
    out.write_all(&manifest_data)?;
    Ok(())
}

fn apply_automatic_postings(
    journal_data: &[u8],
    account_data: &[u8],
    month: MesContable,
    transfer_data: Option<&[u8]>,
    cost_center_data: Option<&[u8]>,
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
    distribution_enabled: bool,
) -> Result<(Vec<u8>, usize, usize), Box<dyn Error>> {
    let mut journal_data =
        comprobantes::prepare_journal_fixed_destination_schema(journal_data, account_data)?;
    if transfer_data.is_some() {
        journal_data = comprobantes::prepare_journal_automatic_schema(&journal_data)?;
    }
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let origin = headers
        .iter()
        .position(|header| header == comprobantes::AUTOMATIC_ORIGIN_COLUMN);
    let deleted = headers.iter().position(|header| header == "_deleted");
    let mut source_rows = Vec::new();
    let mut kept_rows = Vec::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of fields", index + 2).into());
        }
        let selected_month = accounting_month_from_date(&row[date])? == month;
        let automatic = origin.map(|column| row[column].as_ref()).unwrap_or("");
        if selected_month && automatic == comprobantes::FIXED_DESTINATION_ORIGIN {
            continue;
        }
        if selected_month
            && transfer_data.is_some()
            && automatic == comprobantes::COST_CENTER_TRANSFER_ORIGIN
        {
            continue;
        }
        if !automatic.is_empty()
            && automatic != comprobantes::FIXED_DESTINATION_ORIGIN
            && automatic != comprobantes::COST_CENTER_TRANSFER_ORIGIN
        {
            return Err(format!(
                "journal row {} has unknown automatic origin {automatic}",
                index + 2
            )
            .into());
        }
        let is_deleted = if let Some(column) = deleted {
            crate::vouchers::deleted(&row[column])
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
        } else {
            false
        };
        if selected_month && !is_deleted && automatic.is_empty() {
            source_rows.push(row.clone());
        }
        kept_rows.push(row);
    }
    let fixed_generated =
        comprobantes::fixed_destination_rows(&headers, &source_rows, account_data)?;
    let transfer_generated = match transfer_data {
        Some(transfer_data) => crate::contabilidad::transferencias::posting_rows(
            &headers,
            &source_rows,
            &fixed_generated,
            transfer_data,
            cost_center_data,
            account_data,
            distribution_enabled,
        )?,
        None => Vec::new(),
    };
    let generated_rows: Vec<_> = fixed_generated
        .iter()
        .chain(&transfer_generated)
        .cloned()
        .collect();
    if !generated_rows.is_empty() {
        let generated = comprobantes::write_voucher_rows(&headers, &generated_rows)?;
        comprobantes::validate_new_voucher_details(
            account_data,
            &generated,
            annex_data,
            document_type_data,
        )?;
    }
    let fixed_count = fixed_generated.len();
    let transfer_count = transfer_generated.len();
    let generated_count = fixed_count + transfer_count;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut generated_by_voucher = BTreeMap::<(String, String), Vec<csv::StringRecord>>::new();
    for row in fixed_generated.into_iter().chain(transfer_generated) {
        generated_by_voucher
            .entry((row[subjournal].to_owned(), row[voucher].to_owned()))
            .or_default()
            .push(row);
    }
    let mut last_row_by_voucher = HashMap::new();
    for (index, row) in kept_rows.iter().enumerate() {
        last_row_by_voucher.insert((row[subjournal].to_owned(), row[voucher].to_owned()), index);
    }
    let mut output_rows = Vec::with_capacity(kept_rows.len() + generated_count);
    for (index, row) in kept_rows.into_iter().enumerate() {
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        output_rows.push(row);
        if last_row_by_voucher.get(&key) == Some(&index) {
            if let Some(mut details) = generated_by_voucher.remove(&key) {
                output_rows.append(&mut details);
            }
        }
    }
    if !generated_by_voucher.is_empty() {
        return Err("generated fixed destination details have no source voucher".into());
    }
    Ok((
        comprobantes::write_voucher_rows(&headers, &output_rows)?,
        fixed_count,
        transfer_count,
    ))
}

fn grouped_journal_rows(
    journal_data: &[u8],
) -> Result<
    (
        csv::StringRecord,
        BTreeMap<(String, String), Vec<csv::StringRecord>>,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut groups = BTreeMap::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        if row.len() != headers.len() {
            return Err(format!("journal row {} has the wrong number of fields", index + 2).into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("journal row {} has an empty voucher key", index + 2).into());
        }
        groups.entry(key).or_insert_with(Vec::new).push(row);
    }
    Ok((headers, groups))
}

fn validate_finalized_hashes(state_data: &[u8], journal_data: &[u8]) -> Result<(), Box<dyn Error>> {
    let (journal_headers, groups) = grouped_journal_rows(journal_data)?;
    let mut reader = csv::Reader::from_reader(state_data);
    let state_headers = reader.headers()?.clone();
    let subjournal = column(&state_headers, "subjournal")?;
    let voucher = column(&state_headers, "voucher")?;
    let status = column(&state_headers, "status")?;
    let hash = column(&state_headers, "finalized_hash")?;
    let mut seen = BTreeSet::new();
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() || !seen.insert(key.clone()) {
            return Err(format!(
                "voucher status row {} has an empty or duplicate key",
                index + 2
            )
            .into());
        }
        let voucher_status = EstadoComprobanteTipo::parse_code(&row[status])
            .map_err(|_| format!("voucher status row {} has an invalid status", index + 2))?;
        match voucher_status {
            EstadoComprobanteTipo::Pendiente if row[hash].is_empty() => {}
            EstadoComprobanteTipo::Pendiente => {
                return Err(
                    format!("pending voucher {}/{} has a finalized hash", key.0, key.1).into(),
                );
            }
            EstadoComprobanteTipo::Finalizado => {
                let details = groups.get(&key).ok_or_else(|| {
                    format!("finalized voucher {}/{} has no details", key.0, key.1)
                })?;
                let actual = comprobantes::voucher_hash(&comprobantes::write_voucher_rows(
                    &journal_headers,
                    details,
                )?);
                if actual != row[hash] {
                    return Err(
                        format!("voucher {}/{} changed since finalization", key.0, key.1).into(),
                    );
                }
            }
        }
    }
    Ok(())
}

fn update_finalized_hashes(
    state_data: &[u8],
    journal_data: &[u8],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let (journal_headers, groups) = grouped_journal_rows(journal_data)?;
    let mut reader = csv::Reader::from_reader(state_data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let voucher_status = EstadoComprobanteTipo::parse_code(&row[status])
            .map_err(|_| format!("voucher status row {} has an invalid status", index + 2))?;
        match voucher_status {
            EstadoComprobanteTipo::Pendiente if row[hash].is_empty() => {}
            EstadoComprobanteTipo::Finalizado => {
                let details = groups.get(&key).ok_or_else(|| {
                    format!("finalized voucher {}/{} has no details", key.0, key.1)
                })?;
                fields[hash] = comprobantes::voucher_hash(&comprobantes::write_voucher_rows(
                    &journal_headers,
                    details,
                )?);
            }
            EstadoComprobanteTipo::Pendiente => {
                return Err(
                    format!("pending voucher {}/{} has a finalized hash", key.0, key.1).into(),
                );
            }
        }
        writer.write_record(fields)?;
    }
    Ok(writer.into_inner()?)
}

fn write_new_file(path: &Path, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    if let Err(error) = file.write_all(data).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error.into());
    }
    Ok(())
}

fn consolidar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    status: EstadoPeriodo,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    periodos::validar_abierto_mes(periods, month)?;
    verificar_con_referencias_mes(
        states,
        journal,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;
    let snapshot_sha256 = snapshot_sha256(
        states,
        journal,
        accounts,
        rates,
        cost_centers,
        annexes,
        document_types,
    )?;
    periodos::registrar_estado_mes(periods, month, status, &snapshot_sha256, out)
}

pub(crate) fn snapshot_sha256(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
) -> Result<String, Box<dyn Error>> {
    let mut hasher = Sha256::new();
    for (name, path) in [
        ("states", Some(states)),
        ("journal", Some(journal)),
        ("accounts", Some(accounts)),
        ("rates", Some(rates)),
        ("cost_centers", cost_centers),
        ("annexes", annexes),
        ("document_types", document_types),
    ] {
        hash_snapshot_input(&mut hasher, name, path)?;
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn hash_snapshot_input(
    hasher: &mut Sha256,
    name: &str,
    path: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    hasher.update(u64::try_from(name.len())?.to_be_bytes());
    hasher.update(name.as_bytes());
    if let Some(path) = path {
        let data = fs::read(path)?;
        hasher.update([1]);
        hasher.update(u64::try_from(data.len())?.to_be_bytes());
        hasher.update(data);
    } else {
        hasher.update([0]);
    }
    Ok(())
}

pub fn reabrir(periods: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    periodos::reabrir(periods, month, out)
}
