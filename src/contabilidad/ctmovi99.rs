use crate::{
    contabilidad::{
        balance_comprobacion, comprobantes, consolidacion,
        ctcier01::{ClosingRule, load_accounts, number, read, validate_accounts},
        lado_asiento::LadoAsiento,
        periodos::{self, MesContable},
    },
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub struct OpeningEntryRequest {
    pub journal: PathBuf,
    pub date: String,
    pub subjournal: String,
    pub voucher: String,
}

fn closing_month(value: &str) -> Result<MesContable, Box<dyn Error>> {
    let month = match MesContable::parse(value) {
        Ok(month) => month,
        Err(_) => return Err("closing month must be December in YYYY-12 format".into()),
    };
    if month.month() != 12 {
        return Err("closing month must be December in YYYY-12 format".into());
    }
    Ok(month)
}

pub fn registrar_generado(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    rates: &Path,
    rules: &Path,
    month: &str,
    sequence: &str,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    opening_entries: &[OpeningEntryRequest],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut expected = Vec::new();
    generar(
        periods,
        states,
        journal,
        accounts,
        rates,
        rules,
        month,
        sequence,
        cost_centers,
        annexes,
        document_types,
        opening_entries,
        &mut expected,
    )?;
    if expected.is_empty() {
        return Ok(());
    }
    let actual = fs::read(voucher)?;
    if !csv_content_eq(&expected, &actual)? {
        return Err(
            "closing voucher differs from the current generated sequence; regenerate it before registration"
                .into(),
        );
    }
    comprobantes::registrar_cierre(
        periods,
        states,
        journal,
        voucher,
        accounts,
        journal_output,
        states_output,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        None,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar_y_registrar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    rules: &Path,
    month: &str,
    sequence: &str,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    opening_entries: &[OpeningEntryRequest],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut voucher_template = Vec::new();
    generar(
        periods,
        states,
        journal,
        accounts,
        rates,
        rules,
        month,
        sequence,
        cost_centers,
        annexes,
        document_types,
        opening_entries,
        &mut voucher_template,
    )?;
    if voucher_template.is_empty() {
        return Ok(());
    }

    let mut additional_inputs = vec![rates, rules];
    additional_inputs.extend(opening_entries.iter().map(|entry| entry.journal.as_path()));
    comprobantes::registrar_cierre_desde_datos(
        periods,
        states,
        journal,
        &voucher_template,
        accounts,
        journal_output,
        states_output,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        None,
        &additional_inputs,
        out,
    )
}

pub fn registrar_manual(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts_path: &Path,
    rates: &Path,
    rules_path: &Path,
    sequence: &str,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let sequence = number(sequence, 3, "sequence")?;
    if !matches!(sequence.as_str(), "013" | "014") {
        return Err("manual closing registration supports sequences 013 and 014 only".into());
    }

    let rules = read(rules_path)?;
    let configured = rules
        .iter()
        .filter(|rule| rule.sequence == sequence)
        .collect::<Vec<_>>();
    let selected = configured
        .first()
        .ok_or_else(|| format!("closing sequence {sequence} is not configured"))?;
    if configured.iter().any(|rule| rule.operation == "X") {
        return Err(format!("closing sequence {sequence} is configured as omitted").into());
    }

    let (month, voucher_number) = manual_voucher_identity(voucher)?;
    let month_code = month.code();
    if voucher_number != selected.voucher {
        return Err(format!(
            "sequence {sequence} must use December voucher 99/{}",
            selected.voucher
        )
        .into());
    }

    let required_prior: BTreeMap<_, _> = rules
        .iter()
        .filter(|rule| rule.sequence < sequence && rule.operation != "X")
        .map(|rule| (rule.sequence.clone(), rule.voucher.clone()))
        .collect();
    let later_vouchers: BTreeMap<_, _> = rules
        .iter()
        .filter(|rule| rule.sequence > sequence && rule.operation != "X")
        .map(|rule| (rule.sequence.clone(), rule.voucher.clone()))
        .collect();

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date_column = column(&headers, "date")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let mut existing = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column {
            if vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let row_date = row.get(date_column).unwrap_or_default();
        if !comprobantes::valid_date(row_date) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        if row_date
            .get(..7)
            .and_then(|value| MesContable::parse(value).ok())
            == Some(month)
            && row.get(subjournal_column) == Some("99")
        {
            existing.insert(row[voucher_column].to_owned());
        }
    }

    if let Some((prior_sequence, prior_voucher)) = required_prior
        .iter()
        .find(|(_, voucher)| !existing.contains(*voucher))
    {
        return Err(format!(
            "closing sequence {sequence} must follow sequence {prior_sequence}: December voucher 99/{prior_voucher} is missing"
        )
        .into());
    }
    if existing.contains(&voucher_number) {
        return Err(
            format!("closing voucher 99/{voucher_number} already exists in {month_code}").into(),
        );
    }
    if let Some((later_sequence, later_voucher)) = later_vouchers
        .iter()
        .find(|(_, voucher)| existing.contains(*voucher))
    {
        return Err(format!(
            "closing sequence {sequence} cannot be registered after sequence {later_sequence}: December voucher 99/{later_voucher} already exists"
        )
        .into());
    }

    let is_first_manual = sequence == "013"
        || !rules
            .iter()
            .any(|rule| rule.sequence == "013" && rule.operation != "X");
    if is_first_manual {
        consolidacion::verificar_meses_hasta_mes(
            periods,
            states,
            journal,
            accounts_path,
            rates,
            month,
            cost_centers,
            annexes,
            document_types,
        )?;
        let snapshot = consolidacion::snapshot_sha256(
            states,
            journal,
            accounts_path,
            rates,
            cost_centers,
            annexes,
            document_types,
        )?;
        periodos::validar_snapshot_mes(periods, month, &snapshot)?;
    }

    comprobantes::registrar_cierre(
        periods,
        states,
        journal,
        voucher,
        accounts_path,
        journal_output,
        states_output,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        None,
        &mut out,
    )
}

fn csv_content_eq(left: &[u8], right: &[u8]) -> Result<bool, Box<dyn Error>> {
    fn records(data: &[u8]) -> Result<(csv::StringRecord, Vec<csv::StringRecord>), Box<dyn Error>> {
        let mut reader = csv::Reader::from_reader(data);
        let headers = reader.headers()?.clone();
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        Ok((headers, rows))
    }

    Ok(records(left)? == records(right)?)
}

fn manual_voucher_identity(path: &Path) -> Result<(MesContable, String), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date_column = column(&headers, "date")?;
    let subjournal_column = column(&headers, "subjournal")?;
    let voucher_column = column(&headers, "voucher")?;
    let mut identity: Option<(MesContable, String)> = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let date = row.get(date_column).unwrap_or_default();
        let subjournal = row.get(subjournal_column).unwrap_or_default();
        let voucher = row.get(voucher_column).unwrap_or_default();
        if !comprobantes::valid_date(date) {
            return Err(format!(
                "manual closing voucher row {} must have a valid December date",
                index + 2
            )
            .into());
        }
        let month = MesContable::parse(&date[..7])?;
        if month.month() != 12 {
            return Err(format!(
                "manual closing voucher row {} must have a valid December date",
                index + 2
            )
            .into());
        }
        if subjournal != "99" {
            return Err(format!(
                "manual closing voucher row {} must use subjournal 99",
                index + 2
            )
            .into());
        }
        let current = (month, voucher.to_owned());
        if identity
            .as_ref()
            .is_some_and(|identity| identity != &current)
        {
            return Err("manual closing voucher rows must share a month and voucher number".into());
        }
        identity = Some(current);
    }
    identity.ok_or_else(|| "manual closing voucher has no detail rows".into())
}

pub fn generar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts_path: &Path,
    rates: &Path,
    rules_path: &Path,
    month: &str,
    sequence: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    opening_entries: &[OpeningEntryRequest],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month = closing_month(month)?;
    let month_code = month.code();
    let closing_year = month.year();
    let year_code = format!("{closing_year:04}");
    let sequence = number(sequence, 3, "sequence")?;
    let sequence_number = sequence.parse::<u16>()?;
    let configured_rules = read(rules_path)?;
    let rules: Vec<_> = configured_rules
        .iter()
        .filter(|rule| rule.sequence == sequence && !rule.is_header_only())
        .cloned()
        .collect();
    let first = rules.first().ok_or("closing sequence has no rules")?;
    if sequence != "017" && !opening_entries.is_empty() {
        return Err("--opening-entry is only valid for closing sequence 017".into());
    }
    // Manual §4.7.1 defines X as Omitir, so it needs no chart-account match.
    if first.operation == "X" {
        if !opening_entries.is_empty() {
            return Err("--opening-entry cannot be used for an omitted closing sequence".into());
        }
        return Ok(());
    }
    if matches!(sequence.as_str(), "013" | "014") {
        return Err(format!("closing sequence {sequence} must be entered manually").into());
    }
    if sequence == "017" && opening_entries.is_empty() {
        return Err(
            "closing sequence 017 requires at least one registered next-year opening entry".into(),
        );
    }
    let accounts = load_accounts(accounts_path)?;
    validate_accounts(&rules, &accounts)?;

    if sequence == "017" {
        periodos::validar_reapertura_mes(periods, month)?;
        for month_number in 1..=11 {
            let prior_month = MesContable::parse(&format!("{closing_year:04}-{month_number:02}"))?;
            periodos::validar_consolidado_mes(periods, prior_month)?;
        }
        let november = MesContable::parse(&format!("{closing_year:04}-11"))?;
        consolidacion::verificar_meses_hasta_mes(
            periods,
            states,
            journal,
            accounts_path,
            rates,
            november,
            cost_centers,
            annexes,
            document_types,
        )?;
        consolidacion::verificar_con_referencias(
            states,
            journal,
            accounts_path,
            rates,
            &month_code,
            cost_centers,
            annexes,
            document_types,
            std::io::sink(),
        )?;
        verificar_saldos_diario(journal, accounts_path, month)?;
        validar_asientos_apertura(closing_year, opening_entries)?;
    } else {
        if matches!(sequence.as_str(), "015" | "016") {
            periodos::validar_previo_mes(periods, month)?;
        }
        for month_number in 1..=12 {
            let selected_month =
                MesContable::parse(&format!("{closing_year:04}-{month_number:02}"))?;
            periodos::validar_consolidado_mes(periods, selected_month)?;
        }
        consolidacion::verificar_meses_hasta_mes(
            periods,
            states,
            journal,
            accounts_path,
            rates,
            month,
            cost_centers,
            annexes,
            document_types,
        )?;
        if (1..=12).contains(&sequence_number) {
            let snapshot_sha256 = consolidacion::snapshot_sha256(
                states,
                journal,
                accounts_path,
                rates,
                cost_centers,
                annexes,
                document_types,
            )?;
            periodos::validar_snapshot_mes(periods, month, &snapshot_sha256)?;
        }
    }

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let details: Vec<_> = headers
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            (!matches!(
                name,
                "_deleted"
                    | "date"
                    | "subjournal"
                    | "voucher"
                    | "currency"
                    | "account"
                    | "side"
                    | "amount"
                    | "mn_amount"
                    | "us_amount"
            ))
            .then_some(index)
        })
        .collect();

    let mut source_rules = HashMap::<String, &ClosingRule>::new();
    for rule in &rules {
        for (account_code, settings) in &accounts {
            if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
                || !matches_pattern(&rule.account, account_code)
            {
                continue;
            }
            if source_rules.insert(account_code.clone(), rule).is_some() {
                return Err(format!(
                    "closing sequence {sequence} matches account {account_code} more than once"
                )
                .into());
            }
        }
    }
    for rule in &rules {
        if rule.operation == "T" && source_rules.contains_key(&rule.target_account) {
            return Err(format!(
                "closing target {} is also a source in sequence {sequence}",
                rule.target_account
            )
            .into());
        }
    }

    let required_prior_vouchers: BTreeMap<_, _> = configured_rules
        .iter()
        .filter(|rule| rule.sequence < sequence && rule.operation != "X")
        .map(|rule| (rule.sequence.clone(), rule.voucher.clone()))
        .collect();
    let mut output_vouchers = csv::Writer::from_writer(Vec::new());
    let mut existing_closing_vouchers = HashSet::new();
    let mut balances = BTreeMap::<Vec<String>, [i128; 2]>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column {
            if vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        let row_date = row.get(date).unwrap_or_default();
        if row_date.get(..4) != Some(year_code.as_str()) {
            continue;
        }
        let row_month = MesContable::parse(
            row_date
                .get(..7)
                .ok_or_else(|| format!("journal row {} has an invalid date", index + 2))?,
        )?;
        if row_month == month && row.get(subjournal) == Some("99") {
            existing_closing_vouchers.insert(row[voucher].to_owned());
        }
        if !source_rules.contains_key(&row[account]) {
            continue;
        }
        let (mn_amount, us_amount) = amounts
            .both(&row, index + 2)
            .map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let side = LadoAsiento::from_journal_code(&row[side])
            .ok_or_else(|| format!("journal row {} has an invalid side", index + 2))?;
        let signed = match side {
            LadoAsiento::Debe => [mn_amount, us_amount],
            LadoAsiento::Haber => [
                mn_amount.checked_neg().ok_or("closing balance overflow")?,
                us_amount.checked_neg().ok_or("closing balance overflow")?,
            ],
        };
        let mut key = vec![row[account].to_owned()];
        key.extend(details.iter().map(|index| row[*index].to_owned()));
        let balance = balances.entry(key).or_default();
        for currency_index in 0..2 {
            balance[currency_index] = balance[currency_index]
                .checked_add(signed[currency_index])
                .ok_or("closing balance overflow")?;
        }
    }
    if let Some((previous_sequence, previous_voucher)) = required_prior_vouchers
        .iter()
        .find(|(_, voucher)| !existing_closing_vouchers.contains(*voucher))
    {
        return Err(format!(
            "closing sequence {sequence} must follow sequence {previous_sequence}: December voucher 99/{previous_voucher} is missing"
        )
        .into());
    }
    if existing_closing_vouchers.contains(&first.voucher) {
        return Err(format!(
            "closing voucher 99/{} already exists in {month_code}",
            first.voucher
        )
        .into());
    }
    if let Some(later_rule) = configured_rules.iter().find(|rule| {
        rule.sequence > sequence
            && rule.operation != "X"
            && existing_closing_vouchers.contains(&rule.voucher)
    }) {
        return Err(format!(
            "closing sequence {sequence} cannot be generated after sequence {}: December voucher 99/{} already exists",
            later_rule.sequence, later_rule.voucher
        )
        .into());
    }

    let mut postings = BTreeMap::<(String, String, Vec<String>), [i128; 2]>::new();
    for (key, currency_balances) in balances {
        let account_code = &key[0];
        let rule = source_rules
            .get(account_code)
            .ok_or("closing account mapping is missing")?;
        let detail_values = key[1..].to_vec();
        for currency_index in 0..2 {
            let balance = currency_balances[currency_index];
            if balance == 0 {
                continue;
            }
            add_posting(
                &mut postings,
                account_code,
                &detail_values,
                currency_index,
                balance.checked_neg().ok_or("closing posting overflow")?,
            )?;
            if rule.operation == "T" {
                add_posting(
                    &mut postings,
                    &rule.target_account,
                    &detail_values,
                    currency_index,
                    balance,
                )?;
            }
        }
    }
    if postings.is_empty() {
        return Err(format!("no balances match closing sequence {sequence}").into());
    }

    let mut totals = [0i128; 2];
    for ((_, posting_side, _), amounts) in &postings {
        for currency_index in 0..2 {
            let signed = match posting_side.as_str() {
                "D" => amounts[currency_index],
                "H" => amounts[currency_index]
                    .checked_neg()
                    .ok_or("closing total overflow")?,
                _ => return Err("invalid closing posting side".into()),
            };
            totals[currency_index] = totals[currency_index]
                .checked_add(signed)
                .ok_or("closing total overflow")?;
        }
    }
    for (index, currency) in [(0, "MN"), (1, "US")] {
        if totals[index] != 0 {
            return Err(format!(
                "closing sequence {sequence} does not balance in {currency}: {}",
                format_money(totals[index])
            )
            .into());
        }
    }

    let mut output_headers = vec![
        "date".to_owned(),
        "subjournal".to_owned(),
        "voucher".to_owned(),
        "account".to_owned(),
        "side".to_owned(),
        "mn_amount".to_owned(),
        "us_amount".to_owned(),
    ];
    output_headers.extend(details.iter().map(|index| headers[*index].to_owned()));
    output_vouchers.write_record(&output_headers)?;
    for ((account_code, posting_side, detail_values), amounts) in postings {
        let mut row = vec![
            format!("{closing_year:04}-12-31"),
            "99".to_owned(),
            first.voucher.clone(),
            account_code,
            posting_side,
            optional_money(amounts[0]),
            optional_money(amounts[1]),
        ];
        row.extend(detail_values);
        output_vouchers.write_record(row)?;
    }
    out.write_all(&output_vouchers.into_inner()?)?;
    Ok(())
}

fn validar_asientos_apertura(
    closing_year: u16,
    entries: &[OpeningEntryRequest],
) -> Result<(), Box<dyn Error>> {
    let next_year = closing_year.checked_add(1).ok_or("opening year overflow")?;
    let expected_year = format!("{next_year:04}");
    let mut requested_by_journal = BTreeMap::<PathBuf, BTreeSet<(String, String, String)>>::new();
    for entry in entries {
        if !comprobantes::valid_date(&entry.date)
            || entry.date.get(..4) != Some(expected_year.as_str())
        {
            return Err(format!(
                "opening entry date {} must be in the year after {closing_year:04}",
                entry.date
            )
            .into());
        }
        let expected_subjournal = if &entry.date[5..7] == "01" {
            "00"
        } else {
            "92"
        };
        if entry.subjournal != expected_subjournal {
            return Err(format!(
                "opening entry {} must use subjournal {expected_subjournal} for date {}",
                entry.voucher, entry.date
            )
            .into());
        }
        if entry.voucher.is_empty() {
            return Err("opening entry voucher must not be empty".into());
        }
        let identity = (
            entry.date.clone(),
            entry.subjournal.clone(),
            entry.voucher.clone(),
        );
        if !requested_by_journal
            .entry(entry.journal.clone())
            .or_default()
            .insert(identity)
        {
            return Err(format!(
                "opening entry {}/{}/{} was specified more than once",
                entry.date, entry.subjournal, entry.voucher
            )
            .into());
        }
    }

    for (journal, mut requested) in requested_by_journal {
        let data = fs::read(&journal)?;
        let mut reader = csv::Reader::from_reader(data.as_slice());
        let headers = reader.headers()?.clone();
        let date = column(&headers, "date")?;
        let subjournal = column(&headers, "subjournal")?;
        let voucher = column(&headers, "voucher")?;
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        for (index, row) in reader.records().enumerate() {
            let row = row?;
            if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
                continue;
            }
            if let Some(identity) = requested
                .iter()
                .find(|(entry_date, entry_subjournal, entry_voucher)| {
                    row.get(date) == Some(entry_date.as_str())
                        && row.get(subjournal) == Some(entry_subjournal.as_str())
                        && row.get(voucher) == Some(entry_voucher.as_str())
                })
                .cloned()
            {
                requested.remove(&identity);
                if requested.is_empty() {
                    break;
                }
            }
        }
        if let Some((date, subjournal, voucher)) = requested.into_iter().next() {
            return Err(format!(
                "registered next-year opening entry {}/{}/{} is missing from {}",
                date,
                subjournal,
                voucher,
                journal.display()
            )
            .into());
        }
    }
    Ok(())
}

pub fn verificar_saldos(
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
    let month = closing_month(month)?;
    let month_code = month.code();
    periodos::validar_definitivo_mes(periods, month)?;

    let mut balance_report = Vec::new();
    balance_comprobacion::emitir_monedas(
        periods,
        states,
        journal,
        accounts,
        rates,
        &month_code,
        Some("60"),
        Some("99999999"),
        false,
        cost_centers,
        annexes,
        document_types,
        &mut balance_report,
    )?;

    escribir_verificacion_saldos(&balance_report, out)
}

fn verificar_saldos_diario(
    journal: &Path,
    accounts: &Path,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    let month_code = month.code();
    let mut balance_report = Vec::new();
    balance_comprobacion::emitir_monedas_diario(
        journal,
        accounts,
        &month_code,
        Some("60"),
        Some("99999999"),
        &mut balance_report,
    )?;
    let findings = saldos_no_cero(&balance_report)?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "December closing leaves {} account(s) with nonzero balances from account 60 onward",
            findings.len()
        )
        .into())
    }
}

fn escribir_verificacion_saldos(
    balance_report: &[u8],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let findings = saldos_no_cero(balance_report)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "type",
        "mn_debit_balance",
        "mn_credit_balance",
        "us_debit_balance",
        "us_credit_balance",
    ])?;
    for finding in &findings {
        writer.write_record(finding)?;
    }
    writer.flush()?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "December closing leaves {} account(s) with nonzero balances from account 60 onward",
            findings.len()
        )
        .into())
    }
}

fn saldos_no_cero(balance_report: &[u8]) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(balance_report);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let balances = [
        column(&headers, "mn_debit_balance")?,
        column(&headers, "mn_credit_balance")?,
        column(&headers, "us_debit_balance")?,
        column(&headers, "us_credit_balance")?,
    ];
    let fields = [
        account,
        name,
        kind,
        balances[0],
        balances[1],
        balances[2],
        balances[3],
    ];
    let mut findings = Vec::new();
    for row in reader.records() {
        let row = row?;
        let mut nonzero = false;
        for index in balances {
            nonzero |= crate::contabilidad::importes::cents(&row[index])? != 0;
        }
        if nonzero {
            findings.push(
                fields
                    .iter()
                    .map(|index| row[*index].to_owned())
                    .collect::<Vec<_>>(),
            );
        }
    }

    Ok(findings)
}

fn matches_pattern(pattern: &str, account: &str) -> bool {
    pattern
        .strip_suffix('X')
        .map_or(pattern == account, |prefix| account.starts_with(prefix))
}

fn add_posting(
    postings: &mut BTreeMap<(String, String, Vec<String>), [i128; 2]>,
    account: &str,
    details: &[String],
    currency_index: usize,
    signed: i128,
) -> Result<(), Box<dyn Error>> {
    if signed == 0 {
        return Ok(());
    }
    let side = if signed > 0 { "D" } else { "H" };
    let amount = signed.checked_abs().ok_or("closing posting overflow")?;
    let total = &mut postings
        .entry((account.to_owned(), side.to_owned(), details.to_vec()))
        .or_default()[currency_index];
    *total = total
        .checked_add(amount)
        .ok_or("closing posting overflow")?;
    Ok(())
}

fn format_money(value: i128) -> String {
    let negative = value < 0;
    let amount = value.unsigned_abs();
    format!(
        "{}{whole}.{cents:02}",
        if negative { "-" } else { "" },
        whole = amount / 100,
        cents = amount % 100,
    )
}

fn optional_money(value: i128) -> String {
    if value == 0 {
        String::new()
    } else {
        let amount = value as u128;
        format!("{}.{:02}", amount / 100, amount % 100)
    }
}
