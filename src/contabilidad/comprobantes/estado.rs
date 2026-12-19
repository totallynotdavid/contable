use super::metadata::VoucherMetadata;
use super::{
    JournalAmounts, translate_accounts, translate_journal, valid_date,
    validate_finalization_entries,
};
use crate::{
    contabilidad::{lado_asiento::LadoAsiento, periodos},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub fn finalizar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournal: &str,
    voucher: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    finalizar_with_area_policy(
        periods,
        states,
        journal,
        accounts,
        subjournal,
        voucher,
        cost_centers,
        annexes,
        document_types,
        None,
        false,
        out,
    )
}

pub fn finalizar_con_areas(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournal: &str,
    voucher: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    finalizar_with_area_policy(
        periods,
        states,
        journal,
        accounts,
        subjournal,
        voucher,
        cost_centers,
        annexes,
        document_types,
        areas,
        false,
        out,
    )
}

fn finalizar_with_area_policy(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournal: &str,
    voucher: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    require_area_catalog: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let states_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let finalized = finalizar_desde_datos(
        periods,
        &states_data,
        &journal_data,
        &account_data,
        subjournal,
        voucher,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        area_data.as_deref(),
        require_area_catalog,
    )?;
    let mut out = out;
    out.write_all(&finalized)?;
    Ok(())
}

pub(crate) fn finalizar_desde_datos(
    periods: &Path,
    states: &[u8],
    journal: &[u8],
    accounts: &[u8],
    subjournal: &str,
    voucher: &str,
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
    areas: Option<&[u8]>,
    require_area_catalog: bool,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(states);
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let date = column(&headers, "date")?;
    let mut selected_date = None;
    let mut keys = HashSet::new();
    let mut rows = Vec::new();
    let mut found = None;
    for row in reader.records() {
        let row = row?;
        let key = (&row[sub], &row[number]);
        let voucher_status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        if key.0.is_empty() || key.1.is_empty() {
            return Err("invalid voucher status row".into());
        }
        if !keys.insert((key.0.to_owned(), key.1.to_owned())) {
            return Err("duplicate voucher status".into());
        }
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if key == (subjournal, voucher) {
            if voucher_status != EstadoComprobanteTipo::Pendiente {
                return Err("voucher is not pending".into());
            }
            found = Some(rows.len());
            if !valid_date(&row[date]) {
                return Err("invalid voucher status date".into());
            }
            let month = periodos::MesContable::parse(&row[date][..7])?;
            periodos::validar_abierto_mes(periods, month)?;
            selected_date = Some(row[date].to_owned());
            fields[status] = EstadoComprobanteTipo::Finalizado.code().to_owned();
        }
        rows.push(fields);
    }
    let selected_index = found.ok_or("voucher status not found")?;
    let mut selected = csv::Writer::from_writer(Vec::new());
    let mut selected_for_hash = csv::Writer::from_writer(Vec::new());
    let mut journal_reader = csv::Reader::from_reader(journal);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let mut selected_rows = 0;
    selected.write_record(&journal_headers)?;
    selected_for_hash.write_record(&journal_headers)?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        let deleted = vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)?;
        if row.get(journal_subjournal) == Some(subjournal)
            && row.get(journal_voucher) == Some(voucher)
        {
            selected_for_hash.write_record(&row)?;
            if deleted {
                continue;
            }
            selected.write_record(&row)?;
            selected_rows += 1;
        }
    }
    if selected_rows == 0 {
        return Err("voucher not found".into());
    }
    let selected = selected.into_inner()?;
    let selected_for_hash = selected_for_hash.into_inner()?;
    if let Some(expected) = selected_date {
        let mut reader = csv::Reader::from_reader(selected.as_slice());
        let date = column(reader.headers()?, "date")?;
        for row in reader.records() {
            if row?[date] != expected {
                return Err("voucher status date does not match details".into());
            }
        }
    }
    let chart = translate_accounts(accounts)?;
    let details = translate_journal(&selected)?;
    validate_finalization_entries(
        accounts,
        &selected,
        cost_centers,
        annexes,
        document_types,
        areas,
        require_area_catalog,
    )?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher cannot be finalized".into());
    }
    rows[selected_index][hash] = voucher_hash(&selected_for_hash);
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

pub(crate) fn voucher_hash(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn validar_comprobante_finalizado(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
    expected_hash: &str,
) -> Result<(), Box<dyn Error>> {
    if rows.is_empty() {
        return Err("finalized voucher has no details".into());
    }
    let mut details = csv::Writer::from_writer(Vec::new());
    details.write_record(headers)?;
    for row in rows {
        details.write_record(row)?;
    }
    if voucher_hash(&details.into_inner()?) != expected_hash {
        return Err("voucher changed since finalization".into());
    }

    let amounts = JournalAmounts::from_headers(headers)?;
    let side = column(headers, "side")?;
    let currency_column = headers.iter().position(|header| header == "currency");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        if vouchers::journal_row_is_deleted(row, deleted_column, index + 2)? {
            continue;
        }
        if !amounts.uses_bimonetary_amounts(row)
            && currency_column.is_some_and(|column| row[column].is_empty())
        {
            return Err("voucher detail has no currency".into());
        }
        let entries = amounts.entries_by_currency(row, index + 2)?;
        if entries.is_empty() || entries.iter().any(|(currency, _)| currency.is_empty()) {
            return Err("voucher detail has no currency".into());
        }
        let accounting_side = LadoAsiento::from_detail_code(&row[side])
            .ok_or("voucher detail has an invalid debit/credit side")?;
        for (currency, value) in entries {
            let total = totals.entry(currency).or_default();
            let side_total = accounting_side.total_mut(total);
            *side_total = side_total
                .checked_add(value)
                .ok_or("amount total overflow")?;
        }
    }
    if totals.values().any(|(debit, credit)| debit != credit) {
        return Err("finalized voucher is unbalanced".into());
    }
    Ok(())
}

pub fn reabrir(
    periods: &Path,
    states: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(states)?;
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let date = column(&headers, "date")?;
    let mut keys = HashSet::new();
    let mut found = false;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row?;
        let key = (&row[sub], &row[number]);
        let voucher_status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        if key.0.is_empty() || key.1.is_empty() {
            return Err("invalid voucher status row".into());
        }
        if !keys.insert((key.0.to_owned(), key.1.to_owned())) {
            return Err("duplicate voucher status".into());
        }
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if key == (subjournal, voucher) {
            if voucher_status != EstadoComprobanteTipo::Finalizado {
                return Err("voucher is not finalized".into());
            }
            if !valid_date(&row[date]) {
                return Err("invalid voucher status date".into());
            }
            let month = periodos::MesContable::parse(&row[date][..7])?;
            periodos::validar_abierto_mes(periods, month)?;
            found = true;
            fields[status] = EstadoComprobanteTipo::Pendiente.code().to_owned();
            fields[hash].clear();
        }
        rows.push(fields);
    }
    if !found {
        return Err("voucher status not found".into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[derive(Clone)]
pub(super) struct EstadoComprobante {
    pub(super) date: String,
    pub(super) status: EstadoComprobanteTipo,
    pub(super) hash: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EstadoComprobanteTipo {
    Pendiente,
    Finalizado,
}

impl EstadoComprobanteTipo {
    pub(crate) fn parse_code(status: &str) -> Result<Self, &'static str> {
        match status {
            "P" => Ok(Self::Pendiente),
            "F" => Ok(Self::Finalizado),
            _ => Err("invalid voucher status row"),
        }
    }

    pub(crate) fn parse(status: &str, finalized_hash: &str) -> Result<Self, &'static str> {
        let parsed = Self::parse_code(status)?;
        match (parsed, finalized_hash.is_empty()) {
            (Self::Pendiente, true) | (Self::Finalizado, false) => Ok(parsed),
            _ => Err("invalid voucher status row"),
        }
    }

    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Pendiente => "P",
            Self::Finalizado => "F",
        }
    }

    pub(super) fn is_finalized(self) -> bool {
        matches!(self, Self::Finalizado)
    }
}

pub(super) fn agregar_estado_pendiente(
    state_data: &[u8],
    voucher_data: &[u8],
    metadata: &VoucherMetadata,
) -> Result<(Vec<u8>, String, String), Box<dyn Error>> {
    let mut state_reader = csv::Reader::from_reader(state_data);
    let mut state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let mut state_description = state_headers
        .iter()
        .position(|header| header == "description");
    let mut state_conversion = state_headers
        .iter()
        .position(|header| header == "conversion");
    if metadata.description.is_some() && state_description.is_none() {
        state_headers.push_field("description");
        state_description = Some(state_headers.len() - 1);
    }
    if (metadata.conversion.is_some() || metadata.conversion_type.is_some())
        && state_conversion.is_none()
    {
        state_headers.push_field("conversion");
        state_conversion = Some(state_headers.len() - 1);
    }
    let mut state_conversion_type = state_headers
        .iter()
        .position(|header| header == "conversion_type");
    let mut state_exchange_rate = state_headers
        .iter()
        .position(|header| header == "exchange_rate");
    let mut state_exchange_date = state_headers
        .iter()
        .position(|header| header == "exchange_date");
    let mut state_rate_selection = state_headers
        .iter()
        .position(|header| header == "rate_selection");
    let mut state_source_currency = state_headers
        .iter()
        .position(|header| header == "source_currency");
    if metadata.conversion_type.is_some() {
        for (column, name) in [
            (&mut state_conversion_type, "conversion_type"),
            (&mut state_exchange_rate, "exchange_rate"),
            (&mut state_exchange_date, "exchange_date"),
            (&mut state_rate_selection, "rate_selection"),
        ] {
            if column.is_none() {
                state_headers.push_field(name);
                *column = Some(state_headers.len() - 1);
            }
        }
    }
    if metadata.source_currency.is_some() && state_source_currency.is_none() {
        state_headers.push_field("source_currency");
        state_source_currency = Some(state_headers.len() - 1);
    }
    let mut keys = HashSet::new();
    let mut state_rows = Vec::new();
    for row in state_reader.records() {
        let mut row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let state = &row[state_status];
        let finalized_hash = &row[state_hash];
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&row[state_date]) {
            return Err("invalid voucher status row".into());
        }
        EstadoComprobanteTipo::parse(state, finalized_hash)?;
        if !keys.insert(key) {
            return Err("duplicate voucher status".into());
        }
        while row.len() < state_headers.len() {
            row.push_field("");
        }
        state_rows.push(row);
    }

    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let voucher_date_column = column(&voucher_headers, "date")?;
    let voucher_subjournal = column(&voucher_headers, "subjournal")?;
    let voucher_number = column(&voucher_headers, "voucher")?;
    let mut identity = None;
    for row in voucher_reader.records() {
        let row = row?;
        let current = (
            row[voucher_date_column].to_owned(),
            row[voucher_subjournal].to_owned(),
            row[voucher_number].to_owned(),
        );
        if !valid_date(&current.0) || current.1.is_empty() || current.2.is_empty() {
            return Err("invalid voucher detail".into());
        }
        if identity.as_ref().is_some_and(|first| first != &current) {
            return Err("input must contain one voucher".into());
        }
        identity = Some(current);
    }
    let (date_value, subjournal_value, voucher_value) = identity.ok_or("voucher has no lines")?;
    let key = (subjournal_value.clone(), voucher_value.clone());
    if keys.contains(&key) {
        return Err("voucher status already exists".into());
    }

    let mut pending = vec![String::new(); state_headers.len()];
    pending[state_date] = date_value;
    pending[state_subjournal] = subjournal_value.clone();
    pending[state_voucher] = voucher_value.clone();
    pending[state_status] = "P".to_owned();
    pending[state_hash] = String::new();
    if let (Some(index), Some(value)) = (state_description, metadata.description.as_deref()) {
        pending[index] = value.to_owned();
    }
    if let Some(index) = state_conversion {
        pending[index] = metadata
            .conversion
            .as_deref()
            .unwrap_or(if metadata.conversion_type.is_some() {
                "S"
            } else {
                "N"
            })
            .to_owned();
    }
    for (column, value) in [
        (state_conversion_type, metadata.conversion_type.as_deref()),
        (state_exchange_rate, metadata.exchange_rate.as_deref()),
        (state_exchange_date, metadata.exchange_date.as_deref()),
        (state_rate_selection, metadata.rate_selection.as_deref()),
    ] {
        if let (Some(column), Some(value)) = (column, value) {
            pending[column] = value.to_owned();
        }
    }
    if let (Some(column), Some(value)) =
        (state_source_currency, metadata.source_currency.as_deref())
    {
        pending[column] = value.to_owned();
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&state_headers)?;
    for row in state_rows {
        writer.write_record(&row)?;
    }
    writer.write_record(&pending)?;
    Ok((writer.into_inner()?, subjournal_value, voucher_value))
}
