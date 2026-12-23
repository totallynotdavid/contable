use super::{
    EstadoComprobanteTipo, Operacion, guardar_datos, unique_columns, valid_date,
    validar_comprobante_finalizado, write_new_files,
};
use crate::vouchers::column;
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
}

pub fn por_mes(
    states: &Path,
    journal: &Path,
    month: &str,
    journal_output: &Path,
    states_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_mes(month)?;
    transferir(
        states,
        journal,
        Seleccion::Mes(month),
        journal_output,
        states_output,
        out,
    )
}

pub fn por_subdiario(
    states: &Path,
    journal: &Path,
    year: &str,
    subjournal: &str,
    voucher_start: &str,
    voucher_end: &str,
    journal_output: &Path,
    states_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_year(year)?;
    if subjournal.is_empty() {
        return Err("subjournal is required".into());
    }
    if voucher_start.is_empty() || voucher_end.is_empty() || voucher_start > voucher_end {
        return Err("voucher range must be non-empty and start at or before end".into());
    }
    transferir(
        states,
        journal,
        Seleccion::Subdiario {
            year,
            subjournal,
            voucher_start,
            voucher_end,
        },
        journal_output,
        states_output,
        out,
    )
}

pub fn cargar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    transfer_journal: &Path,
    transfer_states: &Path,
    journal_output: &Path,
    states_output: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    cargar_con_politica(
        periods,
        states,
        journal,
        accounts,
        subjournals,
        transfer_journal,
        transfer_states,
        journal_output,
        states_output,
        cost_centers,
        annexes,
        document_types,
        areas,
        false,
        out,
    )
}

pub(crate) fn cargar_reemplazando(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    transfer_journal: &Path,
    transfer_states: &Path,
    journal_output: &Path,
    states_output: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    cargar_con_politica(
        periods,
        states,
        journal,
        accounts,
        subjournals,
        transfer_journal,
        transfer_states,
        journal_output,
        states_output,
        cost_centers,
        annexes,
        document_types,
        areas,
        true,
        out,
    )
}

fn cargar_con_politica(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    transfer_journal: &Path,
    transfer_states: &Path,
    journal_output: &Path,
    states_output: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    reemplazar_existentes: bool,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let accounts_data = fs::read(accounts)?;
    let subjournals_data = fs::read(subjournals)?;
    let cost_centers_data = cost_centers.map(fs::read).transpose()?;
    let annexes_data = annexes.map(fs::read).transpose()?;
    let document_types_data = document_types.map(fs::read).transpose()?;
    let areas_data = areas.map(fs::read).transpose()?;

    let mut journal_data = fs::read(journal)?;
    let mut target_journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let target_journal_headers = target_journal_reader.headers()?.clone();
    unique_columns(&target_journal_headers, "journal")?;
    let transfer_journal_data = fs::read(transfer_journal)?;
    let mut transfer_journal_reader = csv::Reader::from_reader(transfer_journal_data.as_slice());
    let transfer_journal_headers = transfer_journal_reader.headers()?.clone();
    unique_columns(&transfer_journal_headers, "transfer journal")?;
    if target_journal_headers != transfer_journal_headers {
        return Err("target and transfer journal schemas must match".into());
    }
    let date_column = column(&transfer_journal_headers, "date")?;
    let subjournal_column = column(&transfer_journal_headers, "subjournal")?;
    let voucher_column = column(&transfer_journal_headers, "voucher")?;
    let transfer_rows = transfer_journal_reader
        .records()
        .collect::<Result<Vec<_>, _>>()?;
    let target_journal_rows = target_journal_reader
        .records()
        .collect::<Result<Vec<_>, _>>()?;
    if reemplazar_existentes
        && target_journal_rows
            .iter()
            .any(|row| row.len() != target_journal_headers.len())
    {
        return Err("target journal has a row with the wrong number of columns".into());
    }
    let mut groups = Vec::<VoucherGroup>::new();
    let mut positions = HashMap::<VoucherKey, usize>::new();
    for (index, row) in transfer_rows.iter().enumerate() {
        if row.len() != transfer_journal_headers.len() {
            return Err(format!(
                "transfer journal row {}: wrong number of columns",
                index + 2
            )
            .into());
        }
        let date = &row[date_column];
        let subjournal = &row[subjournal_column];
        let voucher = &row[voucher_column];
        if !valid_date(date) || subjournal.is_empty() || voucher.is_empty() {
            return Err(format!(
                "transfer journal row {}: invalid voucher key or date",
                index + 2
            )
            .into());
        }
        let key = (subjournal.to_owned(), voucher.to_owned());
        if let Some(position) = positions.get(&key).copied() {
            let group = &mut groups[position];
            if group.date != *date {
                return Err(format!("voucher {}/{} has more than one date", key.0, key.1).into());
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
    if groups.is_empty() {
        return Err("transfer journal has no vouchers".into());
    }

    let mut target_states_reader = csv::Reader::from_path(states)?;
    let target_states_headers = target_states_reader.headers()?.clone();
    unique_columns(&target_states_headers, "states")?;
    let mut transfer_states_reader = csv::Reader::from_path(transfer_states)?;
    let transfer_states_headers = transfer_states_reader.headers()?.clone();
    unique_columns(&transfer_states_headers, "transfer states")?;
    if target_states_headers != transfer_states_headers {
        return Err("target and transfer state schemas must match".into());
    }
    let state_date = column(&transfer_states_headers, "date")?;
    let state_subjournal = column(&transfer_states_headers, "subjournal")?;
    let state_voucher = column(&transfer_states_headers, "voucher")?;
    let status = column(&transfer_states_headers, "status")?;
    let finalized_hash = column(&transfer_states_headers, "finalized_hash")?;

    let mut existing_states = Vec::new();
    let mut occupied_keys = HashSet::new();
    for row in target_states_reader.records() {
        let row = row?;
        if row.len() != target_states_headers.len() {
            return Err("target states have a row with the wrong number of columns".into());
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() || !occupied_keys.insert(key) {
            return Err("target states contain an empty or duplicate voucher key".into());
        }
        existing_states.push(row);
    }

    let group_keys = groups
        .iter()
        .map(|group| group.key.clone())
        .collect::<HashSet<_>>();
    let target_journal_keys = if reemplazar_existentes {
        target_journal_rows
            .iter()
            .map(|row| {
                (
                    row[subjournal_column].to_owned(),
                    row[voucher_column].to_owned(),
                )
            })
            .collect::<HashSet<_>>()
    } else {
        HashSet::new()
    };
    let replaced_keys = if reemplazar_existentes {
        group_keys
            .iter()
            .filter(|key| occupied_keys.contains(*key) || target_journal_keys.contains(*key))
            .cloned()
            .collect::<HashSet<_>>()
    } else {
        HashSet::new()
    };
    let mut imported_states = HashMap::<VoucherKey, csv::StringRecord>::new();
    let mut imported_state_order = Vec::new();
    for (index, row) in transfer_states_reader.records().enumerate() {
        let row = row?;
        if row.len() != transfer_states_headers.len() {
            return Err(
                format!("transfer state row {}: wrong number of columns", index + 2).into(),
            );
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        if !group_keys.contains(&key) {
            return Err(format!(
                "transfer state has no journal details for {}/{}",
                key.0, key.1
            )
            .into());
        }
        if imported_states.contains_key(&key)
            || (occupied_keys.contains(&key) && !reemplazar_existentes)
        {
            return Err(format!("voucher {}/{} already exists", key.0, key.1).into());
        }
        EstadoComprobanteTipo::parse(&row[status], &row[finalized_hash])
            .map_err(|_| format!("invalid transfer state for voucher {}/{}", key.0, key.1))?;
        if !valid_date(&row[state_date]) {
            return Err(format!("invalid transfer state for voucher {}/{}", key.0, key.1).into());
        }
        imported_states.insert(key.clone(), row.clone());
        imported_state_order.push(key);
    }
    if imported_states.len() != groups.len() {
        return Err("every transferred voucher must have exactly one state row".into());
    }

    if reemplazar_existentes {
        let mut retained_journal = csv::Writer::from_writer(Vec::new());
        retained_journal.write_record(&target_journal_headers)?;
        for row in &target_journal_rows {
            let key = (
                row[subjournal_column].to_owned(),
                row[voucher_column].to_owned(),
            );
            if !group_keys.contains(&key) {
                retained_journal.write_record(row)?;
            }
        }
        journal_data = retained_journal.into_inner()?;
        existing_states.retain(|row| {
            !group_keys.contains(&(
                row[state_subjournal].to_owned(),
                row[state_voucher].to_owned(),
            ))
        });
    }

    let mut summaries = Vec::with_capacity(groups.len());
    for group in &groups {
        let state = imported_states.get(&group.key).ok_or_else(|| {
            format!(
                "missing transfer state for voucher {}/{}",
                group.key.0, group.key.1
            )
        })?;
        if state[state_date] != group.date {
            return Err(
                format!("date mismatch for voucher {}/{}", group.key.0, group.key.1).into(),
            );
        }
        let state_status = EstadoComprobanteTipo::parse(&state[status], &state[finalized_hash])
            .map_err(|_| {
                format!(
                    "invalid transfer state for voucher {}/{}",
                    group.key.0, group.key.1
                )
            })?;
        if state_status.is_finalized() {
            validar_comprobante_finalizado(
                &transfer_journal_headers,
                &group.rows,
                &state[finalized_hash],
            )?;
        }
        let mut voucher_writer = csv::Writer::from_writer(Vec::new());
        voucher_writer.write_record(&transfer_journal_headers)?;
        for row in &group.rows {
            voucher_writer.write_record(row)?;
        }
        journal_data = guardar_datos(
            &journal_data,
            &voucher_writer.into_inner()?,
            &accounts_data,
            &subjournals_data,
            cost_centers_data.as_deref(),
            annexes_data.as_deref(),
            document_types_data.as_deref(),
            areas_data.as_deref(),
            true,
            None,
            Operacion::Agregar {
                periods,
                permitir_asiento_cierre: false,
            },
        )?;
        summaries.push((group, state));
    }

    let mut states_writer = csv::Writer::from_writer(Vec::new());
    states_writer.write_record(&target_states_headers)?;
    for row in &existing_states {
        states_writer.write_record(row)?;
    }
    for key in imported_state_order {
        states_writer.write_record(&imported_states[&key])?;
    }
    let states_data = states_writer.into_inner()?;

    let mut inputs = vec![
        periods,
        states,
        journal,
        accounts,
        subjournals,
        transfer_journal,
        transfer_states,
    ];
    inputs.extend(cost_centers);
    inputs.extend(annexes);
    inputs.extend(document_types);
    inputs.extend(areas);
    write_new_files(
        &[
            (journal_output, &journal_data),
            (states_output, &states_data),
        ],
        &inputs,
    )?;

    let mut summary = csv::Writer::from_writer(Vec::new());
    if reemplazar_existentes {
        summary.write_record([
            "subjournal",
            "voucher",
            "date",
            "status",
            "detail_lines",
            "replaced_existing",
        ])?;
    } else {
        summary.write_record(["subjournal", "voucher", "date", "status", "detail_lines"])?;
    }
    for (group, state) in summaries {
        if reemplazar_existentes {
            summary.write_record([
                group.key.0.as_str(),
                group.key.1.as_str(),
                group.date.as_str(),
                &state[status],
                &group.rows.len().to_string(),
                if replaced_keys.contains(&group.key) {
                    "true"
                } else {
                    "false"
                },
            ])?;
        } else {
            summary.write_record([
                group.key.0.as_str(),
                group.key.1.as_str(),
                group.date.as_str(),
                &state[status],
                &group.rows.len().to_string(),
            ])?;
        }
    }
    out.write_all(&summary.into_inner()?)?;
    Ok(())
}

enum Seleccion<'a> {
    Mes(&'a str),
    Subdiario {
        year: &'a str,
        subjournal: &'a str,
        voucher_start: &'a str,
        voucher_end: &'a str,
    },
}

fn transferir(
    states_path: &Path,
    journal_path: &Path,
    selection: Seleccion<'_>,
    journal_output: &Path,
    states_output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal_path)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date_column = column(&journal_headers, "date")?;
    let subjournal_column = column(&journal_headers, "subjournal")?;
    let voucher_column = column(&journal_headers, "voucher")?;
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
        if !valid_date(date) || subjournal.is_empty() || voucher.is_empty() {
            return Err(format!("journal row {}: invalid voucher key or date", index + 2).into());
        }
        if !selection.includes(date, subjournal, voucher) {
            continue;
        }
        let key = (subjournal.to_owned(), voucher.to_owned());
        if let Some(position) = positions.get(&key).copied() {
            let group = &mut groups[position];
            if group.date != *date {
                return Err(format!("voucher {}/{} has more than one date", key.0, key.1).into());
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

    let selected = groups.iter().collect::<Vec<_>>();
    if selected.is_empty() {
        return Err("no vouchers matched the transfer selection".into());
    }
    let selected_keys = selected
        .iter()
        .map(|group| group.key.clone())
        .collect::<HashSet<_>>();

    let states_data = fs::read(states_path)?;
    let mut states_reader = csv::Reader::from_reader(states_data.as_slice());
    let states_headers = states_reader.headers()?.clone();
    let state_date = column(&states_headers, "date")?;
    let state_subjournal = column(&states_headers, "subjournal")?;
    let state_voucher = column(&states_headers, "voucher")?;
    let status = column(&states_headers, "status")?;
    let finalized_hash = column(&states_headers, "finalized_hash")?;
    let mut selected_states = HashMap::<VoucherKey, csv::StringRecord>::new();
    let mut transferred_states = Vec::new();

    for (index, row) in states_reader.records().enumerate() {
        let row = row?;
        if row.len() != states_headers.len() {
            return Err(format!("state row {}: wrong number of columns", index + 2).into());
        }
        if !selection.includes(
            &row[state_date],
            &row[state_subjournal],
            &row[state_voucher],
        ) {
            continue;
        }
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        if !selected_keys.contains(&key) {
            continue;
        }
        if selected_states.insert(key.clone(), row.clone()).is_some() {
            return Err(format!("duplicate state for voucher {}/{}", key.0, key.1).into());
        }
        transferred_states.push(row);
    }

    for group in &selected {
        let state = selected_states
            .get(&group.key)
            .ok_or_else(|| format!("missing state for voucher {}/{}", group.key.0, group.key.1))?;
        let state_status = EstadoComprobanteTipo::parse(&state[status], &state[finalized_hash])
            .map_err(|_| format!("invalid state for voucher {}/{}", group.key.0, group.key.1))?;
        if state[state_date] != group.date || !valid_date(&state[state_date]) {
            return Err(
                format!("invalid state for voucher {}/{}", group.key.0, group.key.1).into(),
            );
        }
        if state_status.is_finalized() {
            validar_comprobante_finalizado(&journal_headers, &group.rows, &state[finalized_hash])?;
        }
    }

    let journal_output_rows = journal_rows
        .iter()
        .filter(|row| {
            selection.includes(
                &row[date_column],
                &row[subjournal_column],
                &row[voucher_column],
            ) && selected_keys.contains(&(
                row[subjournal_column].to_owned(),
                row[voucher_column].to_owned(),
            ))
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut journal_writer = csv::Writer::from_writer(Vec::new());
    journal_writer.write_record(&journal_headers)?;
    for row in &journal_output_rows {
        journal_writer.write_record(row)?;
    }
    let journal_output_data = journal_writer.into_inner()?;

    let mut states_writer = csv::Writer::from_writer(Vec::new());
    states_writer.write_record(&states_headers)?;
    for row in &transferred_states {
        states_writer.write_record(row)?;
    }
    let states_output_data = states_writer.into_inner()?;

    let inputs = [states_path, journal_path];
    write_new_files(
        &[
            (journal_output, &journal_output_data),
            (states_output, &states_output_data),
        ],
        &inputs,
    )?;

    let mut summary = csv::Writer::from_writer(Vec::new());
    summary.write_record(["subjournal", "voucher", "date", "status", "detail_lines"])?;
    for group in &selected {
        let state = &selected_states[&group.key];
        summary.write_record([
            group.key.0.as_str(),
            group.key.1.as_str(),
            group.date.as_str(),
            &state[status],
            &group.rows.len().to_string(),
        ])?;
    }
    out.write_all(&summary.into_inner()?)?;
    Ok(())
}

impl Seleccion<'_> {
    fn includes(&self, date: &str, subjournal: &str, voucher: &str) -> bool {
        match self {
            Self::Mes(month) => date.starts_with(&format!("{month}-")),
            Self::Subdiario {
                year,
                subjournal: selected_subjournal,
                voucher_start,
                voucher_end,
            } => {
                date.starts_with(&format!("{year}-"))
                    && subjournal == *selected_subjournal
                    && voucher >= *voucher_start
                    && voucher <= *voucher_end
            }
        }
    }
}

fn validar_mes(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    Ok(())
}

fn validar_year(year: &str) -> Result<(), Box<dyn Error>> {
    if year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
        || !valid_date(&format!("{year}-01-01"))
    {
        return Err("year must be a valid YYYY value".into());
    }
    Ok(())
}
