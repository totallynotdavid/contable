use crate::{
    contabilidad::{importes::money, periodos},
    movements,
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    path::Path,
};

mod adaptador_ledger;
mod almacenamiento;
mod amounts;
pub mod bimoneda;
pub mod carga_csv;
pub mod conversion;
pub(crate) mod ctdocf;
mod cuentas;
mod detalle;
mod estado;
pub mod faltantes;
mod metadata;
mod registro;
pub mod relacion;
pub mod reporte;
mod totales;
pub mod transferencia_csv;

pub(crate) use super::fechas::{date_parts, valid_date};
pub(crate) use adaptador_ledger::{translate_accounts, translate_journal};
pub(crate) use almacenamiento::{write_new_file_with, write_new_files, write_new_files_with};
pub(crate) use amounts::JournalAmounts;
pub(crate) use cuentas::{
    validate_account_types_with_cost_centers, validate_manual_entries,
    validate_payment_method_value,
};
use estado::EstadoComprobante;
pub(crate) use estado::EstadoComprobanteTipo;
pub use estado::{finalizar, finalizar_con_areas, reabrir};
pub(crate) use estado::{finalizar_desde_datos, validar_comprobante_finalizado, voucher_hash};
pub(crate) use metadata::append_csv_columns;
use metadata::{
    prepare_detail_conversion_schema, require_detail_conversion_metadata_for_modify,
    split_voucher_metadata,
};
use registro::{Operacion, guardar_datos, normalize_voucher, optional_cents, validate_edit_status};
pub use registro::{
    PaymentProgramContext, agregar, agregar_automatico, modificar, registrar, registrar_automatico,
};
pub(crate) use registro::{
    fixed_destination_rows, normalize_voucher_preserving_zero_amount, number_voucher,
    prepare_journal_automatic_schema, prepare_journal_fixed_destination_schema,
    registrar_automatico_desde_datos, registrar_secuencia, unique_columns, write_voucher_rows,
};
pub(super) use registro::{registrar_cierre, registrar_cierre_desde_datos};
pub(crate) use totales::conteos_por_comprobante;
pub use totales::reporte_totales;

pub(crate) const AUTOMATIC_ORIGIN_COLUMN: &str = "automatic_origin";
pub(crate) const FIXED_DESTINATION_ORIGIN: &str = "fixed_destination";
pub(crate) const AUTOMATIC_SOURCE_ACCOUNT_COLUMN: &str = "automatic_source_account";
pub(crate) const COST_CENTER_TRANSFER_ORIGIN: &str = "cost_center_transfer";
pub(crate) const AUTOMATIC_SEQUENCE_START: u64 = 8000;

struct VoucherHeaderMetadata {
    description: String,
    conversion: String,
    conversion_type: String,
    exchange_rate: String,
    exchange_date: String,
    rate_selection: String,
    source_currency: String,
}

#[derive(Default)]
pub(crate) struct VoucherDateIndex {
    dates: HashMap<(String, String, String), String>,
}

impl VoucherDateIndex {
    pub(crate) fn record(
        &mut self,
        date: &str,
        subjournal: &str,
        voucher: &str,
    ) -> Result<(), Box<dyn Error>> {
        let year = date.get(..4).ok_or("voucher date must use YYYY-MM-DD")?;
        let key = (year.to_owned(), subjournal.to_owned(), voucher.to_owned());
        if let Some(previous) = self.dates.get(&key) {
            if previous != date {
                return Err(format!(
                    "voucher {subjournal}/{voucher} has different dates within accounting year {year}"
                )
                .into());
            }
        } else {
            self.dates.insert(key, date.to_owned());
        }
        Ok(())
    }
}

const LEGACY_ENTRY_OPERATIONS: &[&str] = &[
    "agregar",
    "agregar-auto",
    "consultar",
    "eliminar",
    "finalizar",
    "modificar",
    "registrar",
    "registrar-auto",
    "reabrir",
];

pub(crate) fn route_legacy_entry(
    args: &mut [OsString],
    module: &str,
    conversion_operation: &str,
) -> bool {
    if args.get(1).is_none_or(|command| command != module) {
        return false;
    }

    let Some(operation) = args.get(2).and_then(|value| value.to_str()) else {
        return false;
    };
    if !LEGACY_ENTRY_OPERATIONS.contains(&operation) && operation != conversion_operation {
        return false;
    }

    args[1] = OsString::from("comprobantes");
    true
}

pub fn run(
    journal: &Path,
    accounts: &Path,
    totals: bool,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<bool, Box<dyn Error>> {
    let accounts = fs::read(accounts)?;
    let journal = fs::read(journal)?;
    let cost_centers = cost_centers.map(fs::read).transpose()?;
    let annexes = annexes.map(fs::read).transpose()?;
    let document_types = document_types.map(fs::read).transpose()?;
    let areas = areas.map(fs::read).transpose()?;
    let legacy_accounts = translate_accounts(&accounts)?;
    let legacy_journal = translate_journal(&journal)?;
    validate_account_types_with_area_references(
        &accounts,
        &journal,
        cost_centers.as_deref(),
        annexes.as_deref(),
        document_types.as_deref(),
        areas.as_deref(),
    )?;
    if totals {
        movements::summarize_bytes(&legacy_journal, &legacy_accounts, out)?;
        Ok(true)
    } else {
        vouchers::check_bytes(&legacy_journal, &legacy_accounts, out)
    }
}

pub(crate) fn validate_account_types_with_references(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_types_with_area_references(
        accounts,
        journal,
        cost_centers,
        annexes,
        document_types,
        None,
    )
}

pub(crate) fn validate_account_types_with_area_references(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
    areas: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    cuentas::validate_account_types_with_areas(accounts, journal, cost_centers, areas)?;
    detalle::validar(accounts, journal, annexes, document_types)
}

pub(crate) fn validate_finalization_entries(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
    areas: Option<&[u8]>,
    require_area_catalog: bool,
) -> Result<(), Box<dyn Error>> {
    cuentas::validate_account_types_for_finalization(
        accounts,
        journal,
        cost_centers,
        areas,
        require_area_catalog,
    )?;
    detalle::validar(accounts, journal, annexes, document_types)
}

pub(crate) fn validate_new_voucher_details(
    accounts: &[u8],
    journal: &[u8],
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    detalle::validar_nuevo_comprobante(accounts, journal, annexes, document_types)
}

pub(crate) fn validar_referencias_voucher_editables(
    periods: &Path,
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    detail_sequence: &str,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let sequence_column = column(&headers, "sequence")?;
    let date_column = column(&headers, "date")?;
    let mut voucher_rows = Vec::new();
    let mut selected_detail = false;
    let mut voucher_date = None;
    let mut sequences = HashSet::new();
    for row in reader.records() {
        let row = row?;
        if &row[subjournal_column] != subjournal || &row[voucher_column] != voucher {
            continue;
        }
        if !valid_date(&row[date_column]) {
            return Err("voucher has an invalid date".into());
        }
        if voucher_date
            .as_ref()
            .is_some_and(|date: &String| date != &row[date_column])
        {
            return Err("voucher detail dates do not agree".into());
        }
        voucher_date = Some(row[date_column].to_owned());
        if !sequences.insert(row[sequence_column].to_owned()) {
            return Err("voucher has duplicate detail sequences".into());
        }
        selected_detail |= row[sequence_column].trim() == detail_sequence;
        voucher_rows.push(row);
    }
    let date = voucher_date.ok_or("voucher was not found in the journal")?;
    if !selected_detail {
        return Err("voucher detail was not found in the journal".into());
    }
    let month = periodos::MesContable::parse(&date[..7])?;
    periodos::validar_abierto_mes(periods, month)?;
    validate_edit_status(states, subjournal, voucher, &headers, &voucher_rows)
}

pub fn consultar(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    seleccionar(journal, subjournal, voucher, out)
}

pub fn copiar(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctcopi07::emitir(
        journal,
        subjournal,
        voucher,
        source_date,
        new_date,
        voucher_description,
        out,
    )
}

pub fn copiar_con_estado(
    journal: &Path,
    states: &Path,
    subjournal: &str,
    voucher: &str,
    source_date: &str,
    new_date: &str,
    voucher_description: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctcopi07::emitir_con_estado(
        journal,
        states,
        subjournal,
        voucher,
        source_date,
        new_date,
        voucher_description,
        out,
    )
}

pub fn situacion(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    search: Option<(&str, &str)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    situacion_con_estado(states, journal, year, month, search, None, out)
}

pub fn situacion_con_estado(
    states: &Path,
    journal: &Path,
    year: &str,
    month: &str,
    search: Option<(&str, &str)>,
    status_filter: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || !valid_date(&format!("{year}-01-01"))
    {
        return Err("year must be YYYY".into());
    }
    if month.len() != 2
        || !month.bytes().all(|byte| byte.is_ascii_digit())
        || !(month == "00" || (1..=12).any(|value| month == format!("{value:02}")))
    {
        return Err("month must be 00 or 01 through 12".into());
    }
    if search.is_some_and(|(subjournal, voucher)| subjournal.is_empty() || voucher.is_empty()) {
        return Err("subjournal and voucher are required together".into());
    }
    let status_filter = status_filter
        .map(|status| {
            EstadoComprobanteTipo::parse_code(status)
                .map_err(|_| "status filter must be pending (P) or finalized (F)")
        })
        .transpose()?;

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let state_description = state_headers
        .iter()
        .position(|header| header == "description");
    let state_conversion = state_headers
        .iter()
        .position(|header| header == "conversion");
    let state_conversion_type = state_headers
        .iter()
        .position(|header| header == "conversion_type");
    let state_exchange_rate = state_headers
        .iter()
        .position(|header| header == "exchange_rate");
    let state_exchange_date = state_headers
        .iter()
        .position(|header| header == "exchange_date");
    let state_rate_selection = state_headers
        .iter()
        .position(|header| header == "rate_selection");
    let state_source_currency = state_headers
        .iter()
        .position(|header| header == "source_currency");
    let mut statuses = HashMap::new();
    let mut metadata = HashMap::new();
    for row in state_reader.records() {
        let row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let description = state_description
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        let conversion = state_conversion
            .map(|index| row[index].to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "N".to_owned());
        let source_currency = state_source_currency
            .map(|index| row[index].to_owned())
            .unwrap_or_default();
        if !source_currency.is_empty() && !matches!(source_currency.as_str(), "MN" | "US") {
            return Err(format!("invalid source currency for voucher {}/{}", key.0, key.1).into());
        }
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&row[state_date]) {
            return Err("invalid voucher status row".into());
        }
        let status = EstadoComprobanteTipo::parse(&row[state_status], &row[state_hash])?;
        let hash = row[state_hash].to_owned();
        if statuses
            .insert(
                key.clone(),
                EstadoComprobante {
                    date: row[state_date].to_owned(),
                    status,
                    hash,
                },
            )
            .is_some()
        {
            return Err("duplicate voucher status".into());
        }
        metadata.insert(
            key,
            VoucherHeaderMetadata {
                description,
                conversion,
                conversion_type: state_conversion_type
                    .map(|index| row[index].to_owned())
                    .unwrap_or_default(),
                exchange_rate: state_exchange_rate
                    .map(|index| row[index].to_owned())
                    .unwrap_or_default(),
                exchange_date: state_exchange_date
                    .map(|index| row[index].to_owned())
                    .unwrap_or_default(),
                rate_selection: state_rate_selection
                    .map(|index| row[index].to_owned())
                    .unwrap_or_default(),
                source_currency,
            },
        );
    }

    let selected: BTreeMap<_, _> = statuses
        .iter()
        .filter(|((subjournal, voucher), estado)| {
            estado.date.starts_with(&format!("{year}-"))
                && (month == "00" || estado.date.starts_with(&format!("{year}-{month}-")))
                && status_filter.is_none_or(|status| estado.status == status)
                && search.is_none_or(|(wanted_subjournal, wanted_voucher)| {
                    subjournal == wanted_subjournal && voucher == wanted_voucher
                })
        })
        .map(|(key, estado)| (key.clone(), estado.clone()))
        .collect();
    if let Some((subjournal, voucher)) = search {
        if !selected.contains_key(&(subjournal.to_owned(), voucher.to_owned())) {
            return Err("voucher status not found".into());
        }
    }

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let side = column(&headers, "side")?;
    let amounts = JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut voucher_dates = HashMap::new();
    let mut voucher_rows: HashMap<(String, String), Vec<csv::StringRecord>> = HashMap::new();
    let mut totals: BTreeMap<(String, String, String), (i128, i128)> = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("row {}: invalid voucher detail", index + 2).into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if voucher_dates
            .insert(key.clone(), row[date].to_owned())
            .is_some_and(|previous| previous != row[date])
        {
            return Err(format!("row {}: voucher has different dates", index + 2).into());
        }
        if let Some(estado) = statuses.get(&key) {
            if estado.date != row[date] {
                return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
            }
        } else if row[date].starts_with(&format!("{year}-"))
            && (month == "00" || row[date].starts_with(&format!("{year}-{month}-")))
            && search.is_none_or(|(wanted_subjournal, wanted_voucher)| {
                key.0 == wanted_subjournal && key.1 == wanted_voucher
            })
        {
            return Err(format!("missing status for voucher {}/{}", key.0, key.1).into());
        }

        if !selected.contains_key(&key) {
            continue;
        }
        let row_number = index + 2;
        let deleted = vouchers::journal_row_is_deleted(&row, deleted_column, row_number)?;
        voucher_rows
            .entry(key.clone())
            .or_default()
            .push(row.clone());
        if deleted {
            continue;
        }
        let entries = amounts.entries_by_currency(&row, row_number)?;
        if entries.is_empty() {
            return Err(format!("row {row_number}: missing currency amount").into());
        }
        let debit = match &row[side] {
            "D" | "+" => true,
            "H" | "-" => false,
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        for (currency, value) in entries {
            if currency.is_empty() {
                return Err(format!("row {row_number}: missing currency").into());
            }
            let totals = totals
                .entry((key.0.clone(), key.1.clone(), currency))
                .or_default();
            let total = if debit { &mut totals.0 } else { &mut totals.1 };
            *total = total.checked_add(value).ok_or("amount total overflow")?;
        }
    }

    for (key, estado) in &selected {
        let rows = voucher_rows.get(key);
        if estado.status.is_finalized() {
            let rows =
                rows.ok_or_else(|| format!("missing details for voucher {}/{}", key.0, key.1))?;
            validar_comprobante_finalizado(&headers, rows, &estado.hash)?;
        }
    }

    let mut ordered: Vec<_> = selected.iter().collect();
    ordered.sort_by(|(left_key, left), (right_key, right)| {
        (&left.date, &left_key.0, &left_key.1).cmp(&(&right.date, &right_key.0, &right_key.1))
    });
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "subjournal",
        "voucher",
        "date",
        "currency",
        "debit_total",
        "credit_total",
        "description",
        "conversion",
        "status",
        "conversion_type",
        "exchange_rate",
        "exchange_date",
        "rate_selection",
        "source_currency",
    ])?;
    for (key, estado) in ordered {
        let metadata = metadata.get(key).ok_or("missing voucher status metadata")?;
        let mut currencies: Vec<_> = totals
            .iter()
            .filter(|((sub, number, _), _)| sub == &key.0 && number == &key.1)
            .collect();
        if currencies.is_empty() {
            writer.write_record([
                &key.0,
                &key.1,
                &estado.date,
                "",
                "",
                "",
                &metadata.description,
                &metadata.conversion,
                estado.status.code(),
                &metadata.conversion_type,
                &metadata.exchange_rate,
                &metadata.exchange_date,
                &metadata.rate_selection,
                &metadata.source_currency,
            ])?;
            continue;
        }
        currencies.sort_by(|((_, _, left), _), ((_, _, right), _)| left.cmp(right));
        for ((_, _, currency), (debit, credit)) in currencies {
            writer.write_record([
                &key.0,
                &key.1,
                &estado.date,
                currency,
                &money(*debit),
                &money(*credit),
                &metadata.description,
                &metadata.conversion,
                estado.status.code(),
                &metadata.conversion_type,
                &metadata.exchange_rate,
                &metadata.exchange_date,
                &metadata.rate_selection,
                &metadata.source_currency,
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn eliminar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    journal_output: &Path,
    states_output: &Path,
) -> Result<(), Box<dyn Error>> {
    let (journal_output_bytes, states_output_bytes) =
        preparar_eliminacion(periods, states, journal, subjournal, voucher)?;
    write_new_files(
        &[
            (journal_output, &journal_output_bytes),
            (states_output, &states_output_bytes),
        ],
        &[periods, states, journal],
    )
}

pub(crate) fn preparar_eliminacion(
    periods: &Path,
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher: &str,
) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    if subjournal.is_empty() || voucher.is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    let selected = [(subjournal.to_owned(), voucher.to_owned())];
    let (journal, states, _) = preparar_eliminaciones(periods, states, journal, &selected)?;
    Ok((journal, states))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComprobanteEliminado {
    pub(crate) date: String,
    pub(crate) subjournal: String,
    pub(crate) voucher: String,
    pub(crate) status: String,
    pub(crate) detail_count: usize,
    pub(crate) journal_hash: String,
}

pub(crate) fn voucher_fingerprints(
    journal: &Path,
    selected: &[(String, String)],
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let selected_keys = selected.iter().cloned().collect::<HashSet<_>>();
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let mut rows: HashMap<(String, String), Vec<csv::StringRecord>> = HashMap::new();
    for row in reader.records() {
        let row = row?;
        let key = (
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
        );
        if selected_keys.contains(&key) {
            rows.entry(key).or_default().push(row);
        }
    }

    let mut fingerprints = HashMap::new();
    for key in selected {
        let mut details = csv::Writer::from_writer(Vec::new());
        details.write_record(&headers)?;
        for row in rows.get(key).into_iter().flatten() {
            details.write_record(row)?;
        }
        fingerprints.insert(key.clone(), voucher_hash(&details.into_inner()?));
    }
    Ok(fingerprints)
}

pub(crate) fn preparar_eliminaciones(
    periods: &Path,
    states: &Path,
    journal: &Path,
    selected: &[(String, String)],
) -> Result<(Vec<u8>, Vec<u8>, Vec<ComprobanteEliminado>), Box<dyn Error>> {
    if selected.is_empty() {
        return Err("at least one voucher is required".into());
    }
    let mut selected_keys = HashSet::new();
    for (subjournal, voucher) in selected {
        if subjournal.is_empty() || voucher.is_empty() {
            return Err("subjournal and voucher are required".into());
        }
        if !selected_keys.insert((subjournal.clone(), voucher.clone())) {
            return Err(format!("duplicate voucher selection {subjournal}/{voucher}").into());
        }
    }

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let mut states_seen = HashSet::new();
    let mut state_rows = Vec::new();
    let mut selected_states = HashMap::new();
    for row in state_reader.records() {
        let row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let status = EstadoComprobanteTipo::parse(&row[state_status], &row[state_hash])?;
        let hash = row[state_hash].to_owned();
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&row[state_date]) {
            return Err("invalid voucher status row".into());
        }
        if !states_seen.insert(key.clone()) {
            return Err("duplicate voucher status".into());
        }
        if selected_keys.contains(&key) {
            selected_states.insert(
                key.clone(),
                (state_rows.len(), row[state_date].to_owned(), status, hash),
            );
        }
        state_rows.push(row);
    }
    for key in &selected_keys {
        if !selected_states.contains_key(key) {
            if selected.len() == 1 {
                return Err("voucher status not found".into());
            }
            return Err(format!("voucher status not found for {}/{}", key.0, key.1).into());
        }
    }
    for key in selected {
        let date = &selected_states[key].1;
        let selected_month = periodos::MesContable::parse(&date[..7])?;
        periodos::validar_abierto_mes(periods, selected_month)?;
    }
    let selected_state_rows = selected_states
        .values()
        .map(|(index, _, _, _)| *index)
        .collect::<HashSet<_>>();

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let journal_date = column(&journal_headers, "date")?;
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let mut removed_rows = HashMap::<(String, String), Vec<csv::StringRecord>>::new();
    let mut journal_output_data = csv::Writer::from_writer(Vec::new());
    journal_output_data.write_record(&journal_headers)?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        let key = (
            row[journal_subjournal].to_owned(),
            row[journal_voucher].to_owned(),
        );
        if selected_keys.contains(&key) {
            let selected_date = &selected_states[&key].1;
            if !valid_date(&row[journal_date]) || row[journal_date] != *selected_date {
                return Err(
                    format!("row {}: voucher date does not match its status", index + 2).into(),
                );
            }
            removed_rows.entry(key).or_default().push(row);
        } else {
            journal_output_data.write_record(&row)?;
        }
    }

    let mut deletions = Vec::with_capacity(selected.len());
    for key in selected {
        let (_, date, status, hash) = &selected_states[key];
        let rows = removed_rows.remove(key).unwrap_or_default();
        if status.is_finalized() {
            validar_comprobante_finalizado(&journal_headers, &rows, hash)?;
        }
        let mut details = csv::Writer::from_writer(Vec::new());
        details.write_record(&journal_headers)?;
        for row in &rows {
            details.write_record(row)?;
        }
        deletions.push(ComprobanteEliminado {
            date: date.clone(),
            subjournal: key.0.clone(),
            voucher: key.1.clone(),
            status: status.code().to_owned(),
            detail_count: rows.len(),
            journal_hash: voucher_hash(&details.into_inner()?),
        });
    }

    let mut states_output_data = csv::Writer::from_writer(Vec::new());
    states_output_data.write_record(&state_headers)?;
    for (index, row) in state_rows.iter().enumerate() {
        if !selected_state_rows.contains(&index) {
            states_output_data.write_record(row)?;
        }
    }
    let journal_output_bytes = journal_output_data.into_inner()?;
    let states_output_bytes = states_output_data.into_inner()?;
    Ok((journal_output_bytes, states_output_bytes, deletions))
}

fn seleccionar(
    journal: &Path,
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty() || voucher.is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let mut matches = Vec::new();
    for row in reader.records() {
        let row = row?;
        if &row[sub] == subjournal && &row[number] == voucher {
            matches.push(row);
        }
    }
    if matches.is_empty() {
        return Err("voucher not found".into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in matches {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}
