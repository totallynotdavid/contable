use crate::{
    contabilidad::{comprobantes, periodos, tipo_cambio},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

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
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    let journal_data = fs::read(journal)?;
    let states_data = fs::read(states)?;
    comprobantes::translate_journal(&journal_data)?;

    let mut months = BTreeSet::new();
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    for row in journal_reader.records() {
        let row = row?;
        let row_month = &row[date][..7];
        if row_month <= month {
            months.insert(row_month.to_owned());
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
        let row_month = &voucher_date[..7];
        if row_month <= month {
            months.insert(row_month.to_owned());
        }
    }

    for row_month in months {
        periodos::validar_consolidado(periods, &row_month)?;
        verificar_con_referencias(
            states,
            journal,
            accounts,
            rates,
            &row_month,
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

    let mut months = BTreeSet::new();
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let date = column(&journal_headers, "date")?;
    for row in journal_reader.records() {
        let row = row?;
        if &row[date] <= cutoff {
            months.insert(row[date][..7].to_owned());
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
            months.insert(voucher_date[..7].to_owned());
        }
    }

    for month in months {
        let through_date = (month == cutoff[..7]).then_some(cutoff);
        verificar_vouchers_con_referencias(
            states,
            journal,
            accounts,
            &month,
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
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    tipo_cambio::validar_tasa_cierre(rates, month)?;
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
    month: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    through_date: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    if through_date
        .is_some_and(|date| !comprobantes::valid_date(date) || date.get(..7) != Some(month))
    {
        return Err("cutoff must be a valid date in the selected month".into());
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
    for row in state_reader.records() {
        let row = row?;
        let key = (row[sub].to_owned(), row[number].to_owned());
        if key.0.is_empty()
            || key.1.is_empty()
            || !matches!(&row[status], "P" | "F")
            || !comprobantes::valid_date(&row[state_date])
        {
            return Err("invalid voucher status row".into());
        }
        if statuses
            .insert(
                key,
                (
                    row[status].to_owned(),
                    row[state_date].to_owned(),
                    row[hash].to_owned(),
                ),
            )
            .is_some()
        {
            return Err("duplicate voucher status".into());
        }
    }
    for ((sub, number), (status, date, _)) in &statuses {
        if &date[..7] == month
            && through_date.map_or(true, |cutoff| date.as_str() <= cutoff)
            && status == "P"
        {
            return Err(format!("pending voucher {sub}/{number}").into());
        }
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
        if &row[date][..7] != month || through_date.is_some_and(|cutoff| &row[date] > cutoff) {
            continue;
        }
        let key = (row[sub].to_owned(), row[number].to_owned());
        let state = statuses
            .get(&key)
            .ok_or_else(|| format!("missing status for voucher {}/{}", key.0, key.1))?;
        if state.1 != row[date] {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        if state.0 != "F" {
            return Err(format!("pending voucher {}/{}", key.0, key.1).into());
        }
        vouchers_in_month.insert(key.clone(), state.0.clone());
        voucher_rows.entry(key).or_default().push(row.clone());
        selected.write_record(&row)?;
    }
    for ((sub, number), (_, date, _)) in &statuses {
        if &date[..7] == month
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
        writer.write_record([sub, voucher, status])?;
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
        "P",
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
        "D",
        cost_centers,
        annexes,
        document_types,
        out,
    )
}

fn consolidar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    status: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    periodos::validar_abierto(periods, month)?;
    verificar_con_referencias(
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
    periodos::registrar(periods, month, status, out)
}

pub fn reabrir(periods: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    periodos::reabrir(periods, month, out)
}
