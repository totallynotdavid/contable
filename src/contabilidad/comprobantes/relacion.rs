use crate::{
    contabilidad::importes::money,
    contabilidad::{lado_asiento::LadoAsiento, moneda::MonedaAsiento},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

use super::{EstadoComprobante, EstadoComprobanteTipo, valid_date, validar_comprobante_finalizado};

type VoucherKey = (String, String, String);

#[derive(Clone, Copy)]
enum Seleccion {
    Todos,
    Pendientes,
    Descuadrados,
}

impl Seleccion {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "todos" => Ok(Self::Todos),
            "pendientes" => Ok(Self::Pendientes),
            "descuadrados" => Ok(Self::Descuadrados),
            _ => Err("selection must be todos, pendientes, or descuadrados".into()),
        }
    }
}

pub fn por_mes(
    states: &Path,
    journal: &Path,
    month: &str,
    selection: &str,
    voucher_start: &str,
    voucher_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selection = Seleccion::parse(selection)?;
    validar_mes(month)?;
    emitir(
        states,
        journal,
        Some(month),
        Some(month),
        None,
        selection,
        voucher_start,
        voucher_end,
        out,
    )
}

pub fn por_rango_meses(
    states: &Path,
    journal: &Path,
    month_start: &str,
    month_end: &str,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month_start)?;
    validar_mes(month_end)?;
    if month_start > month_end {
        return Err("initial month must be on or before final month".into());
    }
    if subjournal.is_empty() {
        return Err("subjournal is required".into());
    }
    emitir(
        states,
        journal,
        Some(month_start),
        Some(month_end),
        Some(subjournal),
        Seleccion::Todos,
        voucher_start,
        voucher_end,
        out,
    )
}

pub fn por_subdiario(
    states: &Path,
    journal: &Path,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty() {
        return Err("subjournal is required".into());
    }
    emitir(
        states,
        journal,
        None,
        None,
        Some(subjournal),
        Seleccion::Todos,
        voucher_start,
        voucher_end,
        out,
    )
}

pub(crate) fn validar_hasta(
    states: &Path,
    journal: &Path,
    date_end: &str,
) -> Result<(), Box<dyn Error>> {
    if !valid_date(date_end) {
        return Err("end date must be YYYY-MM-DD".into());
    }
    let mut state_reader = csv::Reader::from_path(states)?;
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let mut statuses = HashMap::new();
    for row in state_reader.records() {
        let row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let date = row[state_date].to_owned();
        let status = EstadoComprobanteTipo::parse(&row[state_status], &row[state_hash])?;
        let hash = row[state_hash].to_owned();
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&date) {
            return Err("invalid voucher status row".into());
        }
        if statuses
            .insert(key.clone(), EstadoComprobante { date, status, hash })
            .is_some()
        {
            return Err(format!("duplicate voucher status {}/{}", key.0, key.1).into());
        }
    }

    let mut journal_reader = csv::Reader::from_path(journal)?;
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    let subjournal = column(&journal_headers, "subjournal")?;
    let voucher = column(&journal_headers, "voucher")?;
    let mut details = HashMap::<(String, String), Vec<csv::StringRecord>>::new();
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        let row_date = row.get(date).ok_or("missing voucher date")?;
        let subjournal_code = row.get(subjournal).ok_or("missing subjournal")?;
        let voucher_code = row.get(voucher).ok_or("missing voucher number")?;
        if !valid_date(row_date) || subjournal_code.is_empty() || voucher_code.is_empty() {
            return Err(format!("row {row_number}: invalid voucher detail").into());
        }
        if row_date > date_end {
            continue;
        }
        let key = (subjournal_code.to_owned(), voucher_code.to_owned());
        let Some(status) = statuses.get(&key) else {
            return Err(format!("missing status for voucher {}/{}", key.0, key.1).into());
        };
        if status.date != row_date {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        details.entry(key).or_default().push(row);
    }

    for (key, status) in &statuses {
        if status.date.as_str() > date_end || !status.status.is_finalized() {
            continue;
        }
        let rows = details
            .get(key)
            .ok_or_else(|| format!("missing details for voucher {}/{}", key.0, key.1))?;
        validar_comprobante_finalizado(&journal_headers, rows, &status.hash)?;
    }
    Ok(())
}

fn emitir(
    states: &Path,
    journal: &Path,
    month_start: Option<&str>,
    month_end: Option<&str>,
    selected_subjournal: Option<&str>,
    selection: Seleccion,
    voucher_start: &str,
    voucher_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if voucher_start.is_empty() || voucher_end.is_empty() || voucher_start > voucher_end {
        return Err("invalid voucher range".into());
    }

    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
    let state_headers = state_reader.headers()?.clone();
    let state_date = column(&state_headers, "date")?;
    let state_subjournal = column(&state_headers, "subjournal")?;
    let state_voucher = column(&state_headers, "voucher")?;
    let state_status = column(&state_headers, "status")?;
    let state_hash = column(&state_headers, "finalized_hash")?;
    let mut statuses = HashMap::<VoucherKey, EstadoComprobante>::new();
    let mut status_dates = super::VoucherDateIndex::default();
    for row in state_reader.records() {
        let row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
            row[state_date].to_owned(),
        );
        let status = EstadoComprobanteTipo::parse(&row[state_status], &row[state_hash])?;
        let hash = row[state_hash].to_owned();
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&key.2) {
            return Err("invalid voucher status row".into());
        }
        status_dates.record(&key.2, &key.0, &key.1)?;
        if statuses
            .insert(
                key,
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
    }

    let mut selected: BTreeMap<_, _> = statuses
        .iter()
        .filter(|((subjournal, voucher, date), status)| {
            in_scope(
                date,
                subjournal,
                month_start,
                month_end,
                selected_subjournal,
            ) && voucher.as_str() >= voucher_start
                && voucher.as_str() <= voucher_end
                && (!matches!(selection, Seleccion::Pendientes)
                    || status.status == EstadoComprobanteTipo::Pendiente)
        })
        .map(|(key, status)| (key.clone(), status.clone()))
        .collect();

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    let subjournal = column(&journal_headers, "subjournal")?;
    let voucher = column(&journal_headers, "voucher")?;
    let side = column(&journal_headers, "side")?;
    let amounts = super::JournalAmounts::from_headers(&journal_headers)?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let mut details: HashMap<_, Vec<csv::StringRecord>> = HashMap::new();
    let mut totals: BTreeMap<(String, String, String, String), (i128, i128)> = BTreeMap::new();
    let mut journal_dates = super::VoucherDateIndex::default();
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("row {}: invalid voucher detail", index + 2).into());
        }
        let key = (
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
            row[date].to_owned(),
        );
        journal_dates.record(&key.2, &key.0, &key.1)?;
        if !statuses.contains_key(&key)
            && in_scope(&key.2, &key.0, month_start, month_end, selected_subjournal)
            && key.1.as_str() >= voucher_start
            && key.1.as_str() <= voucher_end
        {
            return Err(format!("missing status for voucher {}/{}", key.0, key.1).into());
        }

        if !selected.contains_key(&key) {
            continue;
        }
        let row_number = index + 2;
        let deleted = vouchers::journal_row_is_deleted(&row, deleted_column, row_number)?;
        details.entry(key.clone()).or_default().push(row.clone());
        if deleted {
            continue;
        }
        let entries = amounts.entries_by_currency(&row, row_number)?;
        if entries.is_empty() {
            return Err(format!("row {row_number}: missing currency amount").into());
        }
        let side = LadoAsiento::from_detail_code(&row[side])
            .ok_or_else(|| format!("row {row_number}: invalid debit/credit side"))?;
        for (currency, value) in entries {
            let currency_code = MonedaAsiento::from_code(&currency)
                .ok_or_else(|| format!("row {row_number}: invalid currency"))?
                .code();
            let totals = totals
                .entry((
                    key.0.clone(),
                    key.1.clone(),
                    currency_code.to_owned(),
                    key.2.clone(),
                ))
                .or_default();
            let total = side.total_mut(totals);
            *total = total.checked_add(value).ok_or("amount total overflow")?;
        }
    }

    for (key, status) in &selected {
        if status.status.is_finalized() {
            let rows = details
                .get(key)
                .ok_or_else(|| format!("missing details for voucher {}/{}", key.0, key.1))?;
            validar_comprobante_finalizado(&journal_headers, rows, &status.hash)?;
        }
    }

    if matches!(selection, Seleccion::Descuadrados) {
        selected.retain(|key, _| {
            totals
                .iter()
                .any(|((subjournal, voucher, _, date), (debit, credit))| {
                    subjournal == &key.0 && voucher == &key.1 && date == &key.2 && debit != credit
                })
        });
    }

    let mut csv = csv::Writer::from_writer(Vec::new());
    csv.write_record([
        "date",
        "subjournal",
        "voucher",
        "currency",
        "debit_total",
        "credit_total",
        "status",
        "balance",
    ])?;
    for (key, status) in selected {
        let mut currencies: Vec<_> = totals
            .iter()
            .filter(|((sub, number, _, date), _)| {
                sub == &key.0 && number == &key.1 && date == &key.2
            })
            .collect();
        if currencies.is_empty() {
            csv.write_record([
                status.date.as_str(),
                key.0.as_str(),
                key.1.as_str(),
                "",
                "",
                "",
                status.status.code(),
                "no_details",
            ])?;
            continue;
        }
        currencies.sort_by(|((_, _, left, _), _), ((_, _, right, _), _)| left.cmp(right));
        for ((_, _, currency, _), (debit, credit)) in currencies {
            let debit = money(*debit);
            let credit = money(*credit);
            csv.write_record([
                status.date.as_str(),
                key.0.as_str(),
                key.1.as_str(),
                currency.as_str(),
                debit.as_str(),
                credit.as_str(),
                status.status.code(),
                if debit == credit {
                    "balanced"
                } else {
                    "unbalanced"
                },
            ])?;
        }
    }
    let mut out = out;
    out.write_all(&csv.into_inner()?)?;
    Ok(())
}

fn in_scope(
    date: &str,
    subjournal: &str,
    month_start: Option<&str>,
    month_end: Option<&str>,
    selected_subjournal: Option<&str>,
) -> bool {
    month_start.is_none_or(|month| date.get(..7).is_some_and(|value| value >= month))
        && month_end.is_none_or(|month| date.get(..7).is_some_and(|value| value <= month))
        && selected_subjournal.is_none_or(|selected| subjournal == selected)
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    if !valid_date(&format!("{month}-01")) {
        return Err("month must use YYYY-MM".into());
    }
    Ok(())
}
