use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{
    balance_dimensions::BalanceLevel, comprobantes, consolidacion, ctcier01, ctutil22,
    lado_asiento::LadoAsiento, numeracion_comprobantes, periodos, plan_de_cuentas,
};
use crate::vouchers::{self, column};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

struct PeriodoApertura {
    prior_month: periodos::MesContable,
    current_month: periodos::MesContable,
    subjournal: String,
}

struct SaldosApertura {
    headers: csv::StringRecord,
    detail_fields: Vec<(String, usize)>,
    balances: BTreeMap<Vec<String>, SaldoApertura>,
    totals: [i128; 2],
}

struct SaldoApertura {
    currencies: [i128; 2],
    te_amount: i128,
    details: Vec<Option<String>>,
}

#[derive(Default)]
struct SaldoSnapshotApertura {
    amounts: [i128; 2],
    document_date: Option<String>,
    legacy_dfecven2: Option<String>,
}

pub fn validar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = periodo_apertura(opening_date)?;
    validar_requisitos(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    let prior_month = period.prior_month.code();
    let current_month = period.current_month.code();
    writer.write_record(["opening_date", "prior_month", "current_month", "subjournal"])?;
    writer.write_record([
        opening_date,
        &prior_month,
        &current_month,
        &period.subjournal,
    ])?;
    writer.flush()?;
    Ok(())
}

fn periodo_apertura(opening_date: &str) -> Result<PeriodoApertura, Box<dyn Error>> {
    if !comprobantes::valid_date(opening_date) {
        return Err("invalid opening date".into());
    }
    let year = opening_date[..4].parse::<u16>()?;
    if year < 2 {
        return Err("opening year must be later than 0001".into());
    }
    let current_month = periodos::MesContable::parse(&opening_date[..7])?;
    let prior_month = periodos::MesContable::parse(&format!("{:04}-12", year - 1))?;
    Ok(PeriodoApertura {
        prior_month,
        current_month,
        subjournal: if &opening_date[5..7] == "01" {
            "00".to_owned()
        } else {
            "92".to_owned()
        },
    })
}

fn validar_requisitos(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    period: &PeriodoApertura,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
) -> Result<HashMap<String, plan_de_cuentas::AccountSettings>, Box<dyn Error>> {
    validar_precondiciones(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        closing_rules,
        period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;

    let prior = plan_de_cuentas::load_account_settings(&fs::read(prior_accounts)?)?;
    let current = plan_de_cuentas::load_account_settings(&fs::read(current_accounts)?)?;
    let prior_codes: BTreeSet<_> = prior.keys().collect();
    let current_codes: BTreeSet<_> = current.keys().collect();
    if prior_codes != current_codes {
        return Err("prior and current charts have different account codes".into());
    }
    for code in prior_codes {
        if prior.get(code) != current.get(code) {
            return Err(
                format!("prior and current chart settings differ for account {code}").into(),
            );
        }
    }
    validar_saldos_de_cierre(prior_journal, &prior, period.prior_month)?;
    Ok(prior)
}

fn validar_precondiciones(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    closing_rules: &Path,
    period: &PeriodoApertura,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    validar_cierre_orden(prior_journal, closing_rules, period.prior_month)?;
    periodos::validar_definitivo_mes(prior_periods, period.prior_month)?;
    consolidacion::verificar_meses_hasta_mes(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        period.prior_month,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    periodos::validar_abierto_mes(current_periods, period.current_month)?;
    let prior = plan_de_cuentas::load_account_settings(&fs::read(prior_accounts)?)?;
    validar_saldos_de_cierre(prior_journal, &prior, period.prior_month)
}

fn validar_cierre_orden(
    journal: &Path,
    closing_rules: &Path,
    prior_month: periodos::MesContable,
) -> Result<(), Box<dyn Error>> {
    let (required_vouchers, opening_closing_voucher) = ctcier01::apertura_vouchers(closing_rules)?;
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut closing_vouchers = BTreeSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {line} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, line)? {
            continue;
        }
        if row[date]
            .get(..7)
            .and_then(|month| periodos::MesContable::parse(month).ok())
            == Some(prior_month)
            && row.get(subjournal) == Some("99")
        {
            closing_vouchers.insert(row[voucher].to_owned());
        }
    }
    for (sequence, voucher) in required_vouchers {
        if !closing_vouchers.contains(&voucher) {
            return Err(format!(
                "opening entry requires closing sequence {sequence}: December voucher 99/{voucher} is missing"
            )
            .into());
        }
    }
    if closing_vouchers.contains(&opening_closing_voucher) {
        return Err(format!(
            "opening entry must precede closing sequence 017: December voucher 99/{opening_closing_voucher} already exists"
        )
        .into());
    }
    Ok(())
}

pub fn generar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    opening_date: &str,
    currency: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US" | "AMBAS") {
        return Err("opening currency must be MN, US, or AMBAS".into());
    }
    let period = periodo_apertura(opening_date)?;
    let accounts = validar_requisitos(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    let balances = calcular_saldos_de_apertura(
        prior_journal,
        prior_accounts,
        &accounts,
        period.prior_month,
        currency,
    )?;
    escribir_plantilla(&balances, opening_date, &period.subjournal, currency, out)
}

#[allow(clippy::too_many_arguments)]
pub fn generar_por_moneda(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    opening_date: &str,
    mn_output: &Path,
    us_output: &Path,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let inputs = apertura_inputs(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    );
    let snapshot = capturar_entradas(&inputs)?;
    let period = periodo_apertura(opening_date)?;
    let accounts = validar_requisitos(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    let mn_balances = calcular_saldos_de_apertura(
        prior_journal,
        prior_accounts,
        &accounts,
        period.prior_month,
        "MN",
    )?;
    let us_balances = calcular_saldos_de_apertura(
        prior_journal,
        prior_accounts,
        &accounts,
        period.prior_month,
        "US",
    )?;
    let templates =
        plantillas_por_moneda(&mn_balances, &us_balances, opening_date, &period.subjournal)?;
    validar_entradas_sin_cambios(&snapshot)?;
    comprobantes::write_new_files(
        &[(mn_output, &templates[0]), (us_output, &templates[1])],
        &inputs,
    )?;
    escribir_resumen_plantillas_por_moneda(&templates, mn_output, us_output, out)
}

#[allow(clippy::too_many_arguments)]
pub fn generar_y_registrar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_states: &Path,
    current_journal: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    numbering: &Path,
    subjournals: &Path,
    opening_date: &str,
    currency: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    current_cost_centers: Option<&Path>,
    current_annexes: Option<&Path>,
    current_document_types: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut voucher_template = Vec::new();
    generar(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        opening_date,
        currency,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        &mut voucher_template,
    )?;

    let mut additional_inputs = vec![
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
    ];
    additional_inputs.extend(prior_cost_centers);
    additional_inputs.extend(prior_annexes);
    additional_inputs.extend(prior_document_types);
    comprobantes::registrar_automatico_desde_datos(
        current_periods,
        current_states,
        current_journal,
        &voucher_template,
        current_accounts,
        numbering,
        journal_output,
        states_output,
        numbering_output,
        subjournals,
        current_cost_centers,
        current_annexes,
        current_document_types,
        None,
        None,
        false,
        None,
        &additional_inputs,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar_y_registrar_por_moneda(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_states: &Path,
    current_journal: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    numbering: &Path,
    subjournals: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    current_cost_centers: Option<&Path>,
    current_annexes: Option<&Path>,
    current_document_types: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let inputs = [
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_states,
        current_journal,
        current_accounts,
        closing_rules,
        numbering,
        subjournals,
    ]
    .into_iter()
    .chain(prior_cost_centers)
    .chain(prior_annexes)
    .chain(prior_document_types)
    .chain(current_cost_centers)
    .chain(current_annexes)
    .chain(current_document_types)
    .collect::<Vec<_>>();
    let snapshot = capturar_entradas(&inputs)?;
    let period = periodo_apertura(opening_date)?;
    let accounts = validar_requisitos(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    let mn_balances = calcular_saldos_de_apertura(
        prior_journal,
        prior_accounts,
        &accounts,
        period.prior_month,
        "MN",
    )?;
    let us_balances = calcular_saldos_de_apertura(
        prior_journal,
        prior_accounts,
        &accounts,
        period.prior_month,
        "US",
    )?;
    let templates =
        plantillas_por_moneda(&mn_balances, &us_balances, opening_date, &period.subjournal)?;
    let mut numbering_data = numeracion_comprobantes::read_or_empty(numbering)?;
    let subjournal_data = fs::read(subjournals)?;
    let mut voucher_templates = Vec::new();
    let mut voucher_currencies = Vec::new();
    for (currency, template) in [
        ("MN", templates[0].as_slice()),
        ("US", templates[1].as_slice()),
    ] {
        if plantilla_tiene_detalles(template)? {
            let (_, numbered, updated_numbering) =
                comprobantes::number_voucher(template, &numbering_data, &subjournal_data)?;
            numbering_data = updated_numbering;
            voucher_templates.push(numbered);
            voucher_currencies.push(currency);
        }
    }
    if voucher_templates.is_empty() {
        return Err("no opening balances for either currency".into());
    }
    let (journal_data, states_data, registered) = comprobantes::registrar_secuencia(
        current_periods,
        current_states,
        current_journal,
        &voucher_templates,
        current_accounts,
        subjournals,
        current_cost_centers,
        current_annexes,
        current_document_types,
        None,
        false,
    )?;
    validar_entradas_sin_cambios(&snapshot)?;
    comprobantes::write_new_files(
        &[
            (journal_output, &journal_data),
            (states_output, &states_data),
            (numbering_output, &numbering_data),
        ],
        &inputs,
    )?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["currency", "subjournal", "voucher"])?;
    for ((subjournal, voucher), currency) in registered.iter().zip(voucher_currencies) {
        writer.write_record([currency, subjournal, voucher])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn validar_con_equivalencias(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let period = periodo_apertura(opening_date)?;
    let (prior, current, mappings) = validar_requisitos_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    validar_mapeos_con_diario(
        prior_journal,
        &prior,
        &current,
        &mappings,
        period.prior_month,
    )?;
    let mut writer = csv::Writer::from_writer(&mut out);
    let prior_month = period.prior_month.code();
    let current_month = period.current_month.code();
    writer.write_record(["opening_date", "prior_month", "current_month", "subjournal"])?;
    writer.write_record([
        opening_date,
        &prior_month,
        &current_month,
        &period.subjournal,
    ])?;
    writer.flush()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn generar_con_equivalencias(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    currency: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US" | "AMBAS") {
        return Err("opening currency must be MN, US, or AMBAS".into());
    }
    let period = periodo_apertura(opening_date)?;
    let (prior, current, mappings) = validar_requisitos_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    validar_mapeos_con_diario(
        prior_journal,
        &prior,
        &current,
        &mappings,
        period.prior_month,
    )?;
    let balances = calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts,
        &prior,
        &current,
        &mappings,
        period.prior_month,
        currency,
    )?;
    escribir_plantilla(&balances, opening_date, &period.subjournal, currency, out)
}

#[allow(clippy::too_many_arguments)]
pub fn generar_con_equivalencias_por_moneda(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    opening_date: &str,
    mn_output: &Path,
    us_output: &Path,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut inputs = apertura_inputs(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    );
    inputs.push(equivalences);
    let snapshot = capturar_entradas(&inputs)?;
    let period = periodo_apertura(opening_date)?;
    let (prior, current, mappings) = validar_requisitos_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    validar_mapeos_con_diario(
        prior_journal,
        &prior,
        &current,
        &mappings,
        period.prior_month,
    )?;
    let mn_balances = calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts,
        &prior,
        &current,
        &mappings,
        period.prior_month,
        "MN",
    )?;
    let us_balances = calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts,
        &prior,
        &current,
        &mappings,
        period.prior_month,
        "US",
    )?;
    let templates =
        plantillas_por_moneda(&mn_balances, &us_balances, opening_date, &period.subjournal)?;
    validar_entradas_sin_cambios(&snapshot)?;
    comprobantes::write_new_files(
        &[(mn_output, &templates[0]), (us_output, &templates[1])],
        &inputs,
    )?;
    escribir_resumen_plantillas_por_moneda(&templates, mn_output, us_output, out)
}

#[allow(clippy::too_many_arguments)]
pub fn generar_con_equivalencias_y_registrar(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_states: &Path,
    current_journal: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    numbering: &Path,
    subjournals: &Path,
    opening_date: &str,
    currency: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    current_cost_centers: Option<&Path>,
    current_annexes: Option<&Path>,
    current_document_types: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut inputs = apertura_inputs(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    );
    inputs.extend([current_states, current_journal, numbering, subjournals]);
    inputs.extend(current_cost_centers);
    inputs.extend(current_annexes);
    inputs.extend(current_document_types);
    inputs.push(equivalences);
    let snapshot = capturar_entradas(&inputs)?;

    let mut template = Vec::new();
    generar_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        opening_date,
        currency,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
        &mut template,
    )?;

    registrar_plantillas_apertura(
        &snapshot,
        &inputs,
        current_periods,
        current_states,
        current_journal,
        current_accounts,
        numbering,
        subjournals,
        current_cost_centers,
        current_annexes,
        current_document_types,
        vec![(currency.to_owned(), template)],
        journal_output,
        states_output,
        numbering_output,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn generar_con_equivalencias_y_registrar_por_moneda(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_states: &Path,
    current_journal: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    numbering: &Path,
    subjournals: &Path,
    opening_date: &str,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
    current_cost_centers: Option<&Path>,
    current_annexes: Option<&Path>,
    current_document_types: Option<&Path>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut inputs = apertura_inputs(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    );
    inputs.extend([current_states, current_journal, numbering, subjournals]);
    inputs.extend(current_cost_centers);
    inputs.extend(current_annexes);
    inputs.extend(current_document_types);
    inputs.push(equivalences);
    let snapshot = capturar_entradas(&inputs)?;

    let period = periodo_apertura(opening_date)?;
    let (prior, current, mappings) = validar_requisitos_con_equivalencias(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
        equivalences,
        &period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    validar_mapeos_con_diario(
        prior_journal,
        &prior,
        &current,
        &mappings,
        period.prior_month,
    )?;
    let mn_balances = calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts,
        &prior,
        &current,
        &mappings,
        period.prior_month,
        "MN",
    )?;
    let us_balances = calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts,
        &prior,
        &current,
        &mappings,
        period.prior_month,
        "US",
    )?;
    let templates =
        plantillas_por_moneda(&mn_balances, &us_balances, opening_date, &period.subjournal)?;

    registrar_plantillas_apertura(
        &snapshot,
        &inputs,
        current_periods,
        current_states,
        current_journal,
        current_accounts,
        numbering,
        subjournals,
        current_cost_centers,
        current_annexes,
        current_document_types,
        vec![
            ("MN".to_owned(), templates[0].clone()),
            ("US".to_owned(), templates[1].clone()),
        ],
        journal_output,
        states_output,
        numbering_output,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn registrar_plantillas_apertura(
    snapshot: &[(PathBuf, Option<Vec<u8>>)],
    inputs: &[&Path],
    current_periods: &Path,
    current_states: &Path,
    current_journal: &Path,
    current_accounts: &Path,
    numbering: &Path,
    subjournals: &Path,
    current_cost_centers: Option<&Path>,
    current_annexes: Option<&Path>,
    current_document_types: Option<&Path>,
    templates: Vec<(String, Vec<u8>)>,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut numbering_data = numeracion_comprobantes::read_or_empty(numbering)?;
    let subjournal_data = fs::read(subjournals)?;
    let mut numbered_templates = Vec::new();
    let mut currencies = Vec::new();
    for (currency, template) in templates {
        if plantilla_tiene_detalles(&template)? {
            let (_, numbered, updated_numbering) =
                comprobantes::number_voucher(&template, &numbering_data, &subjournal_data)?;
            numbering_data = updated_numbering;
            numbered_templates.push(numbered);
            currencies.push(currency);
        }
    }
    if numbered_templates.is_empty() {
        return Err("no opening balances for selected currencies".into());
    }
    let (journal_data, states_data, registered) = comprobantes::registrar_secuencia(
        current_periods,
        current_states,
        current_journal,
        &numbered_templates,
        current_accounts,
        subjournals,
        current_cost_centers,
        current_annexes,
        current_document_types,
        None,
        false,
    )?;
    validar_entradas_sin_cambios(snapshot)?;
    comprobantes::write_new_files(
        &[
            (journal_output, &journal_data),
            (states_output, &states_data),
            (numbering_output, &numbering_data),
        ],
        inputs,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["currency", "subjournal", "voucher"])?;
    for (currency, (subjournal, voucher)) in currencies.iter().zip(registered) {
        writer.write_record([currency, &subjournal, &voucher])?;
    }
    writer.flush()?;
    Ok(())
}

fn validar_requisitos_con_equivalencias(
    prior_periods: &Path,
    prior_states: &Path,
    prior_journal: &Path,
    prior_accounts: &Path,
    prior_rates: &Path,
    current_periods: &Path,
    current_accounts: &Path,
    closing_rules: &Path,
    equivalences: &Path,
    period: &PeriodoApertura,
    prior_cost_centers: Option<&Path>,
    prior_annexes: Option<&Path>,
    prior_document_types: Option<&Path>,
) -> Result<
    (
        HashMap<String, plan_de_cuentas::AccountSettings>,
        HashMap<String, plan_de_cuentas::AccountSettings>,
        HashMap<String, String>,
    ),
    Box<dyn Error>,
> {
    validar_precondiciones(
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        closing_rules,
        period,
        prior_cost_centers,
        prior_annexes,
        prior_document_types,
    )?;
    let prior = plan_de_cuentas::load_account_settings(&fs::read(prior_accounts)?)?;
    let current = plan_de_cuentas::load_account_settings(&fs::read(current_accounts)?)?;
    let mappings = ctutil22::load_equivalences(equivalences, &prior, &current)?;
    Ok((prior, current, mappings))
}

fn validar_mapeos_con_diario(
    journal: &Path,
    prior: &HashMap<String, plan_de_cuentas::AccountSettings>,
    current: &HashMap<String, plan_de_cuentas::AccountSettings>,
    mappings: &HashMap<String, String>,
    prior_month: periodos::MesContable,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let dfeccom2 = headers.iter().position(|header| header == "dfeccom2");
    let account = column(&headers, "account")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {line} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, line)? {
            continue;
        }
        let balance_date = consolidacion::fecha_contable_de_asiento(&row, date, dfeccom2, line)?;
        let row_month = periodos::MesContable::parse(&balance_date[..7])?;
        if row_month > prior_month {
            continue;
        }
        let code = &row[account];
        let settings = prior
            .get(code)
            .ok_or_else(|| format!("row {line}: unknown prior account {code}"))?;
        if !matches!(
            settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) {
            continue;
        }
        let target_code = mappings
            .get(code)
            .ok_or_else(|| format!("account {code} has no PCGE account equivalence"))?;
        let target = current
            .get(target_code)
            .ok_or_else(|| format!("mapped account {target_code} was not found"))?;
        validar_campos_requeridos_mapeados(&headers, &row, target, target_code, line)?;
    }
    Ok(())
}

fn validar_campos_requeridos_mapeados(
    headers: &csv::StringRecord,
    row: &csv::StringRecord,
    account: &plan_de_cuentas::AccountSettings,
    code: &str,
    line: usize,
) -> Result<(), Box<dyn Error>> {
    let fields = campos_de_saldo(headers, account, code)?;
    for index in fields {
        if row[index].trim().is_empty() && headers.get(index) != Some("account") {
            let name = &headers[index];
            return Err(format!("row {line}: account {code} requires journal field {name}").into());
        }
    }
    Ok(())
}

fn calcular_saldos_de_apertura(
    prior_journal: &Path,
    prior_accounts_path: &Path,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    prior_month: periodos::MesContable,
    currency: &str,
) -> Result<SaldosApertura, Box<dyn Error>> {
    let mappings: HashMap<_, _> = accounts
        .keys()
        .map(|code| (code.clone(), code.clone()))
        .collect();
    calcular_saldos_de_apertura_mapeado(
        prior_journal,
        prior_accounts_path,
        accounts,
        accounts,
        &mappings,
        prior_month,
        currency,
    )
}

fn calcular_saldos_de_apertura_mapeado(
    prior_journal: &Path,
    prior_accounts_path: &Path,
    prior_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    current_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    mappings: &HashMap<String, String>,
    prior_month: periodos::MesContable,
    currency: &str,
) -> Result<SaldosApertura, Box<dyn Error>> {
    let journal_data = fs::read(prior_journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let dfeccom2 = headers.iter().position(|header| header == "dfeccom2");
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let detail_fields: Vec<_> = headers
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
                    | "side"
                    | "amount"
                    | "mn_amount"
                    | "us_amount"
                    | "te_amount"
            ))
            .then_some((name.to_owned(), index))
        })
        .collect();
    let mut balances = BTreeMap::<Vec<String>, SaldoApertura>::new();
    let mut totals = [0i128; 2];
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {line} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, line)? {
            continue;
        }
        let balance_date = consolidacion::fecha_contable_de_asiento(&row, date, dfeccom2, line)?;
        let row_month = periodos::MesContable::parse(
            balance_date
                .get(..7)
                .ok_or_else(|| format!("row {line}: invalid journal date"))?,
        )?;
        if row_month > prior_month {
            continue;
        }
        let (mut mn_amount, mut us_amount) = amounts
            .both(&row, line)
            .map_err(|error| format!("journal row {line}: {error}"))?;
        let te_amount = amounts
            .te_amount_if_present(&row, line)?
            .unwrap_or_default();
        if currency == "MN" {
            us_amount = 0;
        } else if currency == "US" {
            mn_amount = 0;
        }
        if mn_amount == 0 && us_amount == 0 && te_amount == 0 {
            continue;
        }
        let account_code = &row[account];
        let source_settings = prior_accounts
            .get(account_code)
            .ok_or_else(|| format!("unknown account {account_code}"))?;
        if !matches!(
            source_settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) {
            continue;
        }
        let target_code = mappings
            .get(account_code)
            .ok_or_else(|| format!("account {account_code} has no PCGE account equivalence"))?;
        let target_settings = current_accounts
            .get(target_code)
            .ok_or_else(|| format!("mapped account {target_code} was not found"))?;
        let account_column = column(&headers, "account")?;
        let group_fields = campos_de_saldo(&headers, target_settings, target_code)?;
        let side = LadoAsiento::from_detail_code(&row[side])
            .ok_or_else(|| format!("journal row {line} has an invalid side"))?;
        let signed = match side {
            LadoAsiento::Debe => [mn_amount, us_amount],
            LadoAsiento::Haber => [
                mn_amount.checked_neg().ok_or("opening balance overflow")?,
                us_amount.checked_neg().ok_or("opening balance overflow")?,
            ],
        };
        let signed_te_amount = match side {
            LadoAsiento::Debe => te_amount,
            LadoAsiento::Haber => te_amount.checked_neg().ok_or("opening balance overflow")?,
        };
        let key: Vec<_> = group_fields
            .iter()
            .map(|index| {
                if *index == account_column {
                    target_code.clone()
                } else {
                    row[*index].to_owned()
                }
            })
            .collect();
        let balance = balances.entry(key).or_insert_with(|| SaldoApertura {
            currencies: [0; 2],
            te_amount: 0,
            details: detail_fields
                .iter()
                .map(|(_, index)| {
                    Some(if *index == account_column {
                        target_code.clone()
                    } else {
                        row[*index].to_owned()
                    })
                })
                .collect(),
        });
        for (value, (_, index)) in balance.details.iter_mut().zip(&detail_fields) {
            let current_value = if *index == account_column {
                target_code.as_str()
            } else {
                &row[*index]
            };
            if value.as_deref() != Some(current_value) {
                *value = None;
            }
        }
        for currency_index in 0..2 {
            balance.currencies[currency_index] = balance.currencies[currency_index]
                .checked_add(signed[currency_index])
                .ok_or("opening balance overflow")?;
            totals[currency_index] = totals[currency_index]
                .checked_add(signed[currency_index])
                .ok_or("opening balance overflow")?;
        }
        balance.te_amount = balance
            .te_amount
            .checked_add(signed_te_amount)
            .ok_or("opening balance overflow")?;
    }

    for (key, balance) in &balances {
        if balance.te_amount != 0 {
            let account = key.first().ok_or("opening balance account is missing")?;
            return Err(format!(
                "opening entry cannot carry net te_amount {} for balance account {account}; terminal currency identity is unavailable",
                money(balance.te_amount)
            )
            .into());
        }
    }

    let snapshot_balances = cargar_saldos_snapshot_apertura(
        prior_journal,
        prior_accounts_path,
        prior_accounts,
        current_accounts,
        mappings,
        prior_month,
    )?;
    for (key, balance) in &mut balances {
        let account_code = key.first().ok_or("opening balance account is missing")?;
        let settings = current_accounts
            .get(account_code)
            .ok_or_else(|| format!("mapped account {account_code} was not found"))?;
        let base_dimensions = match settings.balance_level {
            BalanceLevel::Unspecified | BalanceLevel::Account => 1,
            BalanceLevel::Annex => 2,
            BalanceLevel::Document => 4,
        };
        if key.len() != base_dimensions {
            continue;
        }
        let snapshot = snapshot_balances.get(key).ok_or_else(|| {
            format!("opening balance snapshot is missing for account {account_code}")
        })?;
        let selected = match currency {
            "MN" => [snapshot.amounts[0], 0],
            "US" => [0, snapshot.amounts[1]],
            _ => snapshot.amounts,
        };
        if balance.currencies != selected {
            return Err(format!(
                "opening balance snapshot differs from journal for account {account_code}"
            )
            .into());
        }
        balance.currencies = selected;
        if settings.balance_level == BalanceLevel::Document {
            if let (Some(document_date), Some(position)) = (
                snapshot.document_date.as_ref(),
                detail_fields
                    .iter()
                    .position(|(name, _)| name == "document_date"),
            ) {
                balance.details[position] = Some(document_date.clone());
            }
            if let (Some(document_date), Some(position)) = (
                snapshot.document_date.as_ref(),
                detail_fields
                    .iter()
                    .position(|(name, _)| name == "legacy_dfecdoc2"),
            ) {
                balance.details[position] = Some(document_date.clone());
            }
            if let (Some(legacy_dfecven2), Some(position)) = (
                snapshot.legacy_dfecven2.as_ref(),
                detail_fields
                    .iter()
                    .position(|(name, _)| name == "legacy_dfecven2"),
            ) {
                balance.details[position] = Some(legacy_dfecven2.clone());
            }
        }
    }
    totals = balances
        .values()
        .try_fold([0_i128; 2], |mut totals, balance| {
            for (total, amount) in totals.iter_mut().zip(balance.currencies) {
                *total = total
                    .checked_add(amount)
                    .ok_or("opening balance overflow")?;
            }
            Ok::<_, Box<dyn Error>>(totals)
        })?;
    Ok(SaldosApertura {
        headers,
        detail_fields,
        balances,
        totals,
    })
}

fn cargar_saldos_snapshot_apertura(
    prior_journal: &Path,
    prior_accounts_path: &Path,
    prior_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    current_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    mappings: &HashMap<String, String>,
    prior_month: periodos::MesContable,
) -> Result<BTreeMap<Vec<String>, SaldoSnapshotApertura>, Box<dyn Error>> {
    let mut account_snapshot = Vec::new();
    consolidacion::escribir_saldos_cuenta_verificados(
        prior_journal,
        prior_accounts_path,
        prior_month,
        &mut account_snapshot,
    )?;
    let mut document_snapshot = Vec::new();
    consolidacion::escribir_saldos_documento_verificados(
        prior_journal,
        prior_accounts_path,
        prior_month,
        &mut document_snapshot,
    )?;

    let mut totals = BTreeMap::new();
    agregar_saldos_snapshot_apertura(
        &account_snapshot,
        prior_month,
        false,
        prior_accounts,
        current_accounts,
        mappings,
        &mut totals,
    )?;
    agregar_saldos_snapshot_apertura(
        &document_snapshot,
        prior_month,
        true,
        prior_accounts,
        current_accounts,
        mappings,
        &mut totals,
    )?;
    Ok(totals)
}

fn agregar_saldos_snapshot_apertura(
    data: &[u8],
    prior_month: periodos::MesContable,
    document_snapshot: bool,
    prior_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    current_accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    mappings: &HashMap<String, String>,
    totals: &mut BTreeMap<Vec<String>, SaldoSnapshotApertura>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let month = column(&headers, "month")?;
    let account = column(&headers, "account")?;
    let annex = column(&headers, "annex")?;
    let document_type = document_snapshot
        .then(|| column(&headers, "document_type"))
        .transpose()?;
    let document_number = document_snapshot
        .then(|| column(&headers, "document_number"))
        .transpose()?;
    let document_date = document_snapshot
        .then(|| column(&headers, "document_date"))
        .transpose()?;
    let document_due_date = document_snapshot
        .then(|| column(&headers, "due_date"))
        .transpose()?;
    let balance_level = (!document_snapshot)
        .then(|| column(&headers, "balance_level"))
        .transpose()?;
    let mn_balance = column(&headers, "mn_balance")?;
    let us_balance = column(&headers, "us_balance")?;
    let expected_month = prior_month.code();

    for (index, result) in reader.records().enumerate() {
        let row = result?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("balance snapshot row {line} has the wrong number of columns").into(),
            );
        }
        if row.get(month) != Some(expected_month.as_str()) {
            return Err(format!(
                "balance snapshot row {line} does not match prior month {}",
                expected_month
            )
            .into());
        }
        let source_code = row
            .get(account)
            .ok_or("balance snapshot account is missing")?;
        let source = prior_accounts
            .get(source_code)
            .ok_or_else(|| format!("balance snapshot contains unknown account {source_code}"))?;
        if !matches!(
            source.kind,
            plan_de_cuentas::TipoCuenta::A | plan_de_cuentas::TipoCuenta::P
        ) {
            continue;
        }
        if document_snapshot != (source.balance_level == BalanceLevel::Document) {
            continue;
        }
        if let Some(level_column) = balance_level {
            let stored_level = row
                .get(level_column)
                .ok_or("balance snapshot level is missing")?;
            if stored_level != source.balance_level.code() {
                return Err(format!(
                    "balance snapshot level differs from chart for account {source_code}"
                )
                .into());
            }
        }
        let Some(target_code) = mappings.get(source_code) else {
            continue;
        };
        let target = current_accounts
            .get(target_code)
            .ok_or_else(|| format!("mapped account {target_code} was not found"))?;
        if target.balance_level != source.balance_level
            || !matches!(
                target.kind,
                plan_de_cuentas::TipoCuenta::A | plan_de_cuentas::TipoCuenta::P
            )
        {
            continue;
        }

        let annex_value = row.get(annex).unwrap_or_default().trim().to_owned();
        let mut key = vec![target_code.clone()];
        match target.balance_level {
            BalanceLevel::Unspecified | BalanceLevel::Account => {}
            BalanceLevel::Annex => key.push(annex_value),
            BalanceLevel::Document => {
                key.push(annex_value);
                key.push(
                    row.get(document_type.ok_or("document type column is missing")?)
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                );
                key.push(
                    row.get(document_number.ok_or("document number column is missing")?)
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                );
            }
        }
        let amount = [
            cents(row.get(mn_balance).ok_or("MN balance is missing")?)?,
            cents(row.get(us_balance).ok_or("US balance is missing")?)?,
        ];
        let balance = totals.entry(key).or_default();
        for (total, value) in balance.amounts.iter_mut().zip(amount) {
            *total = total.checked_add(value).ok_or("opening balance overflow")?;
        }
        if balance.document_date.is_none() {
            if let Some(column) = document_date {
                balance.document_date = Some(
                    row.get(column)
                        .ok_or("balance snapshot document date is missing")?
                        .trim()
                        .to_owned(),
                );
            }
        }
        if balance.legacy_dfecven2.is_none() {
            if let Some(column) = document_due_date {
                balance.legacy_dfecven2 = Some(
                    row.get(column)
                        .ok_or("balance snapshot due date is missing")?
                        .trim()
                        .to_owned(),
                );
            }
        }
    }
    Ok(())
}

fn escribir_plantilla(
    saldos: &SaldosApertura,
    opening_date: &str,
    subjournal: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    for (index, code) in [(0, "MN"), (1, "US")] {
        if includes_currency(currency, code) && saldos.totals[index] != 0 {
            return Err(format!(
                "opening balances for {code} are not balanced: {}",
                money(saldos.totals[index])
            )
            .into());
        }
    }
    if !saldos.balances.values().any(|balances| {
        [(0, "MN"), (1, "US")].iter().any(|(index, code)| {
            includes_currency(currency, code) && balances.currencies[*index] != 0
        })
    }) {
        return Err(format!("no opening balances for {currency}").into());
    }

    let grouped_positions: HashMap<_, _> = saldos
        .detail_fields
        .iter()
        .enumerate()
        .map(|(position, (name, _))| (name.as_str(), position))
        .collect();
    let output_headers = encabezados_plantilla(saldos);
    let mut output_rows = Vec::new();
    for balances in saldos.balances.values() {
        let mn_balance = if includes_currency(currency, "MN") {
            balances.currencies[0]
        } else {
            0
        };
        let us_balance = if includes_currency(currency, "US") {
            balances.currencies[1]
        } else {
            0
        };
        for (side, mn, us) in [
            ("D", mn_balance.max(0), us_balance.max(0)),
            (
                "H",
                mn_balance
                    .checked_neg()
                    .ok_or("opening balance overflow")?
                    .max(0),
                us_balance
                    .checked_neg()
                    .ok_or("opening balance overflow")?
                    .max(0),
            ),
        ] {
            if mn == 0 && us == 0 {
                continue;
            }
            let mn_amount = if mn == 0 { String::new() } else { money(mn) };
            let us_amount = if us == 0 { String::new() } else { money(us) };
            let row: Result<Vec<_>, Box<dyn Error>> = output_headers
                .iter()
                .map(|name| {
                    Ok(match name.as_str() {
                        "date" => opening_date.to_owned(),
                        "subjournal" => subjournal.to_owned(),
                        "voucher" => "AUTO".to_owned(),
                        "side" => side.to_owned(),
                        "mn_amount" => mn_amount.clone(),
                        "us_amount" => us_amount.clone(),
                        "te_amount" => String::new(),
                        "_deleted" => "false".to_owned(),
                        field => {
                            let position = grouped_positions
                                .get(field)
                                .ok_or_else(|| format!("unsupported opening field {field}"))?;
                            balances.details[*position].clone().unwrap_or_default()
                        }
                    })
                })
                .collect();
            output_rows.push(row?);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&output_headers)?;
    for row in output_rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn encabezados_plantilla(saldos: &SaldosApertura) -> Vec<String> {
    let mut output_headers = Vec::new();
    let mut amount_columns_written = false;
    for name in &saldos.headers {
        match name.as_ref() {
            "currency" => {}
            "amount" | "mn_amount" | "us_amount" if !amount_columns_written => {
                output_headers.push("mn_amount".to_owned());
                output_headers.push("us_amount".to_owned());
                amount_columns_written = true;
            }
            "amount" | "mn_amount" | "us_amount" => {}
            _ => output_headers.push(name.to_owned()),
        }
    }
    output_headers
}

fn plantillas_por_moneda(
    mn_saldos: &SaldosApertura,
    us_saldos: &SaldosApertura,
    opening_date: &str,
    subjournal: &str,
) -> Result<[Vec<u8>; 2], Box<dyn Error>> {
    Ok([
        plantilla_por_moneda(mn_saldos, opening_date, subjournal, "MN")?,
        plantilla_por_moneda(us_saldos, opening_date, subjournal, "US")?,
    ])
}

fn plantilla_por_moneda(
    saldos: &SaldosApertura,
    opening_date: &str,
    subjournal: &str,
    currency: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let has_balance = saldos.balances.values().any(|balance| match currency {
        "MN" => balance.currencies[0] != 0,
        "US" => balance.currencies[1] != 0,
        _ => false,
    });
    let mut template = Vec::new();
    if has_balance {
        escribir_plantilla(saldos, opening_date, subjournal, currency, &mut template)?;
    } else {
        let mut writer = csv::Writer::from_writer(&mut template);
        writer.write_record(encabezados_plantilla(saldos))?;
        writer.flush()?;
    }
    Ok(template)
}

fn plantilla_tiene_detalles(template: &[u8]) -> Result<bool, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(template);
    Ok(reader.records().next().transpose()?.is_some())
}

fn apertura_inputs<'a>(
    prior_periods: &'a Path,
    prior_states: &'a Path,
    prior_journal: &'a Path,
    prior_accounts: &'a Path,
    prior_rates: &'a Path,
    current_periods: &'a Path,
    current_accounts: &'a Path,
    closing_rules: &'a Path,
    prior_cost_centers: Option<&'a Path>,
    prior_annexes: Option<&'a Path>,
    prior_document_types: Option<&'a Path>,
) -> Vec<&'a Path> {
    [
        prior_periods,
        prior_states,
        prior_journal,
        prior_accounts,
        prior_rates,
        current_periods,
        current_accounts,
        closing_rules,
    ]
    .into_iter()
    .chain(prior_cost_centers)
    .chain(prior_annexes)
    .chain(prior_document_types)
    .collect()
}

fn capturar_entradas(inputs: &[&Path]) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>, Box<dyn Error>> {
    inputs
        .iter()
        .map(|path| Ok(((*path).to_owned(), leer_entrada_opcional(path)?)))
        .collect()
}

fn validar_entradas_sin_cambios(
    snapshot: &[(PathBuf, Option<Vec<u8>>)],
) -> Result<(), Box<dyn Error>> {
    for (path, original) in snapshot {
        if &leer_entrada_opcional(path)? != original {
            return Err(format!(
                "opening inputs changed during generation: {}; retry with a stable dataset",
                path.display()
            )
            .into());
        }
    }
    Ok(())
}

fn leer_entrada_opcional(path: &Path) -> Result<Option<Vec<u8>>, io::Error> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn escribir_resumen_plantillas_por_moneda(
    templates: &[Vec<u8>; 2],
    mn_output: &Path,
    us_output: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["currency", "output", "detail_rows"])?;
    for (currency, template, path) in [
        ("MN", templates[0].as_slice(), mn_output),
        ("US", templates[1].as_slice(), us_output),
    ] {
        let mut reader = csv::Reader::from_reader(template);
        let rows = reader.records().count();
        writer.write_record([currency, &path.display().to_string(), &rows.to_string()])?;
    }
    writer.flush()?;
    Ok(())
}

fn campos_de_saldo(
    headers: &csv::StringRecord,
    settings: &plan_de_cuentas::AccountSettings,
    account: &str,
) -> Result<Vec<usize>, Box<dyn Error>> {
    let mut fields = vec![column(headers, "account")?];
    let mut add = |name: &str| -> Result<(), Box<dyn Error>> {
        let index = column(headers, name)
            .map_err(|_| format!("account {account} requires journal field {name}"))?;
        if !fields.contains(&index) {
            fields.push(index);
        }
        Ok(())
    };

    match settings.balance_level {
        BalanceLevel::Unspecified | BalanceLevel::Account => {}
        BalanceLevel::Annex => add("annex")?,
        BalanceLevel::Document => {
            add("annex")?;
            add("document_type")?;
            add("document_number")?;
        }
    }
    if settings.requires_cost_center {
        add("cost_center")?;
    }
    if settings.requires_area {
        add("area")?;
    }
    if settings.requires_document_reference {
        add("document_type")?;
        add("document_number")?;
        add("document_date")?;
    }
    if settings.requires_due_date {
        add("due_date")?;
    }
    if settings.requires_document_reference_2 {
        add("document_reference_2_type")?;
        add("document_reference_2_number")?;
        add("document_reference_2_date")?;
    }
    if settings.requires_payment_method {
        add("payment_method")?;
    }
    Ok(fields)
}

fn includes_currency(selection: &str, currency: &str) -> bool {
    selection == "AMBAS" || selection == currency
}

fn validar_saldos_de_cierre(
    journal: &Path,
    accounts: &std::collections::HashMap<String, plan_de_cuentas::AccountSettings>,
    prior_month: periodos::MesContable,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let dfeccom2 = headers.iter().position(|header| header == "dfeccom2");
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut balances = BTreeMap::new();
    let prior_year = prior_month.year();
    let mut has_prior_year_data = false;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {line} has the wrong number of columns").into());
        }
        if vouchers::journal_row_is_deleted(&row, deleted_column, line)? {
            continue;
        }
        let balance_date = consolidacion::fecha_contable_de_asiento(&row, date, dfeccom2, line)?;
        let row_month = periodos::MesContable::parse(&balance_date[..7])?;
        if row_month.year() == prior_year {
            has_prior_year_data = true;
        }
        if row_month > prior_month {
            continue;
        }
        let account_code = &row[account];
        let (mn_amount, us_amount) = amounts
            .both(&row, line)
            .map_err(|error| format!("journal row {line}: {error}"))?;
        let side = LadoAsiento::from_detail_code(&row[side])
            .ok_or_else(|| format!("journal row {line} has an invalid side"))?;
        let signed = match side {
            LadoAsiento::Debe => [mn_amount, us_amount],
            LadoAsiento::Haber => [
                mn_amount.checked_neg().ok_or("opening balance overflow")?,
                us_amount.checked_neg().ok_or("opening balance overflow")?,
            ],
        };
        for (currency, amount) in [("MN", signed[0]), ("US", signed[1])] {
            let balance = balances
                .entry((account_code.to_owned(), currency.to_owned()))
                .or_insert(0i128);
            *balance = balance
                .checked_add(amount)
                .ok_or("opening balance overflow")?;
        }
    }
    if !has_prior_year_data {
        return Err(format!("prior year {prior_year} has no journal entries").into());
    }
    for ((account, currency), balance) in balances {
        if balance == 0 {
            continue;
        }
        let settings = accounts
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        if !matches!(
            settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) {
            return Err(format!(
                "account {account} of type {} has a nonzero closing balance of {} in {currency}",
                settings.kind.code(),
                money(balance)
            )
            .into());
        }
    }
    Ok(())
}
