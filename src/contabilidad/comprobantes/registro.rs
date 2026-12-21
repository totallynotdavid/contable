use super::{
    AUTOMATIC_ORIGIN_COLUMN, AUTOMATIC_SEQUENCE_START, AUTOMATIC_SOURCE_ACCOUNT_COLUMN,
    COST_CENTER_TRANSFER_ORIGIN, EstadoComprobanteTipo, FIXED_DESTINATION_ORIGIN, JournalAmounts,
    append_csv_columns, estado, prepare_detail_conversion_schema,
    require_detail_conversion_metadata_for_modify, split_voucher_metadata, translate_accounts,
    translate_journal, valid_date, validate_account_types_with_area_references,
    validate_manual_entries, validate_new_voucher_details, write_new_files,
};
use crate::{
    contabilidad::{
        importes::{cents, money},
        lado_asiento::LadoAsiento,
        moneda::MonedaAsiento,
        numeracion_comprobantes, periodos, plan_de_cuentas, subdiarios, tipos_pago_programa,
    },
    vouchers::{self, column},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const AUTOMATIC_SEQUENCE_END: u64 = 9999;

pub struct PaymentProgramContext {
    settings: PathBuf,
    methods: PathBuf,
    table: String,
    module: String,
    program: String,
}

impl PaymentProgramContext {
    pub fn new(settings: &Path, methods: &Path, table: &str, module: &str, program: &str) -> Self {
        Self {
            settings: settings.to_path_buf(),
            methods: methods.to_path_buf(),
            table: table.to_owned(),
            module: module.to_owned(),
            program: program.to_owned(),
        }
    }

    fn load(&self) -> Result<PaymentProgramData, Box<dyn Error>> {
        Ok(PaymentProgramData {
            settings: fs::read(&self.settings)?,
            methods: fs::read(&self.methods)?,
            table: self.table.clone(),
            module: self.module.clone(),
            program: self.program.clone(),
        })
    }
}

pub(super) struct PaymentProgramData {
    settings: Vec<u8>,
    methods: Vec<u8>,
    table: String,
    module: String,
    program: String,
}

pub fn agregar(
    periods: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let merged = guardar(
        journal,
        voucher,
        accounts,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        areas,
        payment_program.as_ref(),
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre: false,
        },
    )?;
    let mut out = out;
    out.write_all(&merged)?;
    Ok(())
}

pub fn registrar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    registrar_internal(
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
        areas,
        payment_program,
        false,
        true,
        out,
    )
}

pub(crate) fn registrar_secuencia(
    periods: &Path,
    states: &Path,
    journal: &Path,
    vouchers: &[Vec<u8>],
    accounts: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    require_area_catalog: bool,
) -> Result<(Vec<u8>, Vec<u8>, Vec<(String, String)>), Box<dyn Error>> {
    if vouchers.is_empty() {
        return Err("registration sequence has no vouchers".into());
    }

    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let mut journal_data = fs::read(journal)?;
    let mut state_data = fs::read(states)?;
    let mut registered = Vec::with_capacity(vouchers.len());

    for template in vouchers {
        let (metadata, template) = split_voucher_metadata(&journal_data, template)?;
        let (expanded_journal, template) = prepare_detail_conversion_schema(
            &journal_data,
            &template,
            Some(metadata.conversion.as_deref().unwrap_or("N")),
        )?;
        journal_data = expanded_journal;
        let voucher_data = normalize_voucher(&journal_data, &template)?;
        let updated_journal = guardar_datos(
            &journal_data,
            &voucher_data,
            &account_data,
            &subjournal_data,
            cost_center_data.as_deref(),
            annex_data.as_deref(),
            document_type_data.as_deref(),
            area_data.as_deref(),
            require_area_catalog,
            None,
            Operacion::Agregar {
                periods,
                permitir_asiento_cierre: false,
            },
        )?;
        let (updated_states, subjournal, voucher) =
            estado::agregar_estado_pendiente(&state_data, &voucher_data, &metadata)?;
        journal_data = updated_journal;
        state_data = updated_states;
        registered.push((subjournal, voucher));
    }

    Ok((journal_data, state_data, registered))
}

pub(crate) fn registrar_cierre(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    registrar_internal(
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
        areas,
        None,
        true,
        false,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn registrar_cierre_desde_datos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher_template: &[u8],
    accounts: &Path,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    additional_inputs: &[&Path],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    registrar_internal_desde_datos(
        periods,
        states,
        journal,
        voucher_template,
        accounts,
        journal_output,
        states_output,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        areas,
        None,
        None,
        additional_inputs,
        true,
        false,
        out,
    )
}

fn registrar_internal(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    permitir_asiento_cierre: bool,
    require_area_catalog: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let voucher_template = fs::read(voucher)?;
    registrar_internal_desde_datos(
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
        areas,
        payment_program,
        Some(voucher),
        &[],
        permitir_asiento_cierre,
        require_area_catalog,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn registrar_internal_desde_datos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher_template: &[u8],
    accounts: &Path,
    journal_output: &Path,
    states_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    voucher_input: Option<&Path>,
    additional_inputs: &[&Path],
    permitir_asiento_cierre: bool,
    require_area_catalog: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let (metadata, voucher_template) = split_voucher_metadata(&journal_data, voucher_template)?;
    let (journal_data, voucher_template) = prepare_detail_conversion_schema(
        &journal_data,
        &voucher_template,
        Some(metadata.conversion.as_deref().unwrap_or("N")),
    )?;
    let voucher_data = normalize_voucher(&journal_data, &voucher_template)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let payment_program_data = payment_program
        .as_ref()
        .map(PaymentProgramContext::load)
        .transpose()?;
    let merged = guardar_datos(
        &journal_data,
        &voucher_data,
        &account_data,
        &subjournal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        area_data.as_deref(),
        require_area_catalog,
        payment_program_data,
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre,
        },
    )?;
    let (updated_states, subjournal, voucher_number) =
        estado::agregar_estado_pendiente(&state_data, &voucher_data, &metadata)?;
    let mut inputs: Vec<_> = [periods, states, journal, accounts, subjournals]
        .into_iter()
        .chain(cost_centers)
        .chain(annexes)
        .chain(document_types)
        .chain(areas)
        .collect();
    inputs.extend(voucher_input);
    inputs.extend(additional_inputs.iter().copied());
    if let Some(context) = &payment_program {
        inputs.extend([context.settings.as_path(), context.methods.as_path()]);
    }
    write_registration_outputs(
        &[(journal_output, &merged), (states_output, &updated_states)],
        &inputs,
        &subjournal,
        &voucher_number,
        out,
    )
}

pub fn registrar_automatico(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    numbering: &Path,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let voucher_template = fs::read(voucher)?;
    registrar_automatico_desde_datos(
        periods,
        states,
        journal,
        &voucher_template,
        accounts,
        numbering,
        journal_output,
        states_output,
        numbering_output,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        areas,
        payment_program,
        true,
        Some(voucher),
        &[],
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn registrar_automatico_desde_datos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher_template: &[u8],
    accounts: &Path,
    numbering: &Path,
    journal_output: &Path,
    states_output: &Path,
    numbering_output: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    require_area_catalog: bool,
    voucher_input: Option<&Path>,
    additional_inputs: &[&Path],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let numbering_data = numeracion_comprobantes::read_or_empty(numbering)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let payment_program_data = payment_program
        .as_ref()
        .map(PaymentProgramContext::load)
        .transpose()?;
    let (metadata, voucher_template) = split_voucher_metadata(&journal_data, voucher_template)?;
    let (journal_data, voucher_template) = prepare_detail_conversion_schema(
        &journal_data,
        &voucher_template,
        Some(metadata.conversion.as_deref().unwrap_or("N")),
    )?;
    let (_, numbered_voucher, updated_numbering) =
        number_voucher(&voucher_template, &numbering_data, &subjournal_data)?;
    let numbered_voucher = normalize_voucher(&journal_data, &numbered_voucher)?;
    let merged = guardar_datos(
        &journal_data,
        &numbered_voucher,
        &account_data,
        &subjournal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        area_data.as_deref(),
        require_area_catalog,
        payment_program_data,
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre: false,
        },
    )?;
    let (updated_states, subjournal, voucher_number) =
        estado::agregar_estado_pendiente(&state_data, &numbered_voucher, &metadata)?;
    let mut inputs: Vec<_> = [periods, states, journal, accounts, numbering, subjournals]
        .into_iter()
        .chain(cost_centers)
        .chain(annexes)
        .chain(document_types)
        .chain(areas)
        .collect();
    inputs.extend(voucher_input);
    inputs.extend(additional_inputs.iter().copied());
    if let Some(context) = &payment_program {
        inputs.extend([context.settings.as_path(), context.methods.as_path()]);
    }
    write_registration_outputs(
        &[
            (journal_output, &merged),
            (states_output, &updated_states),
            (numbering_output, &updated_numbering),
        ],
        &inputs,
        &subjournal,
        &voucher_number,
        out,
    )
}

fn write_registration_outputs(
    outputs: &[(&Path, &[u8])],
    inputs: &[&Path],
    subjournal: &str,
    voucher: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    write_new_files(outputs, inputs)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["subjournal", "voucher"])?;
    writer.write_record([subjournal, voucher])?;
    writer.flush()?;
    Ok(())
}

pub fn agregar_automatico(
    periods: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    numbering: &Path,
    journal_out: &Path,
    numbering_out: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let voucher_template = fs::read(voucher)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let numbering_data = numeracion_comprobantes::read_or_empty(numbering)?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let payment_program_data = payment_program
        .as_ref()
        .map(PaymentProgramContext::load)
        .transpose()?;
    let (journal_data, voucher_template) =
        prepare_detail_conversion_schema(&journal_data, &voucher_template, None)?;
    let (voucher_number, numbered_voucher, updated_numbering) =
        number_voucher(&voucher_template, &numbering_data, &subjournal_data)?;
    let numbered_voucher = normalize_voucher(&journal_data, &numbered_voucher)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let merged = guardar_datos(
        &journal_data,
        &numbered_voucher,
        &account_data,
        &subjournal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        area_data.as_deref(),
        true,
        payment_program_data,
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre: false,
        },
    )?;
    let mut input_paths: Vec<_> = [periods, journal, voucher, accounts, numbering, subjournals]
        .into_iter()
        .chain(cost_centers)
        .chain(annexes)
        .chain(document_types)
        .chain(areas)
        .collect();
    if let Some(context) = &payment_program {
        input_paths.extend([context.settings.as_path(), context.methods.as_path()]);
    }
    write_new_outputs(
        journal_out,
        &merged,
        numbering_out,
        &updated_numbering,
        &input_paths,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["subjournal", "voucher"])?;
    let mut reader = csv::Reader::from_reader(numbered_voucher.as_slice());
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let first = reader.records().next().ok_or("voucher has no lines")??;
    writer.write_record([&first[subjournal], voucher_number.as_str()])?;
    writer.flush()?;
    Ok(())
}

pub fn modificar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let merged = guardar(
        journal,
        voucher,
        accounts,
        subjournals,
        cost_centers,
        annexes,
        document_types,
        areas,
        payment_program.as_ref(),
        Operacion::Modificar {
            periods,
            states,
            permitir_asiento_cierre: false,
        },
    )?;
    let mut out = out;
    out.write_all(&merged)?;
    Ok(())
}

pub(super) enum Operacion<'a> {
    Agregar {
        periods: &'a Path,
        permitir_asiento_cierre: bool,
    },
    Modificar {
        periods: &'a Path,
        states: &'a Path,
        permitir_asiento_cierre: bool,
    },
}

fn guardar(
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    payment_program: Option<&PaymentProgramContext>,
    operation: Operacion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let voucher_data = fs::read(voucher)?;
    if matches!(&operation, Operacion::Modificar { .. }) {
        require_detail_conversion_metadata_for_modify(&journal_data, &voucher_data)?;
    }
    let (journal_data, voucher_data) =
        prepare_detail_conversion_schema(&journal_data, &voucher_data, None)?;
    let voucher_data = normalize_voucher(&journal_data, &voucher_data)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    let payment_program_data = payment_program
        .map(PaymentProgramContext::load)
        .transpose()?;
    guardar_datos(
        &journal_data,
        &voucher_data,
        &account_data,
        &subjournal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
        area_data.as_deref(),
        true,
        payment_program_data,
        operation,
    )
}

pub(super) fn normalize_voucher(
    journal_data: &[u8],
    voucher_data: &[u8],
) -> Result<Vec<u8>, Box<dyn Error>> {
    normalize_voucher_inner(journal_data, voucher_data, None)
}

pub(crate) fn normalize_voucher_preserving_zero_amount(
    journal_data: &[u8],
    voucher_data: &[u8],
    source_currency: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if !matches!(source_currency, "MN" | "US") {
        return Err("zero-amount voucher currency must be MN or US".into());
    }
    normalize_voucher_inner(journal_data, voucher_data, Some(source_currency))
}

fn normalize_voucher_inner(
    journal_data: &[u8],
    voucher_data: &[u8],
    zero_amount_currency: Option<&str>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    if voucher_headers == journal_headers {
        return Ok(voucher_data.to_vec());
    }

    let journal_columns = unique_columns(&journal_headers, "journal")?;
    let voucher_columns = unique_columns(&voucher_headers, "voucher")?;
    let _ = journal_columns
        .get("currency")
        .ok_or("journal is missing currency column")?;
    let _ = journal_columns
        .get("amount")
        .ok_or("journal is missing amount column")?;
    let mn_amount = *voucher_columns
        .get("mn_amount")
        .ok_or("voucher must use journal columns or mn_amount and us_amount")?;
    let us_amount = *voucher_columns
        .get("us_amount")
        .ok_or("voucher must use journal columns or mn_amount and us_amount")?;
    if voucher_columns.contains_key("currency") || voucher_columns.contains_key("amount") {
        return Err("bimonetary voucher cannot include currency or amount columns".into());
    }

    let mut expected: HashSet<_> = journal_headers.iter().map(str::to_owned).collect();
    expected.remove("currency");
    expected.remove("amount");
    expected.insert("mn_amount".to_owned());
    expected.insert("us_amount".to_owned());
    if voucher_columns.keys().any(|name| !expected.contains(name))
        || expected
            .iter()
            .any(|name| !voucher_columns.contains_key(name))
    {
        return Err(
            "bimonetary voucher columns must match the journal except for currency and amount"
                .into(),
        );
    }

    let date = *voucher_columns
        .get("date")
        .ok_or("voucher is missing date")?;
    let subjournal = *voucher_columns
        .get("subjournal")
        .ok_or("voucher is missing subjournal")?;
    let voucher = *voucher_columns
        .get("voucher")
        .ok_or("voucher is missing voucher")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&journal_headers)?;
    for (index, row) in voucher_reader.records().enumerate() {
        let row = row?;
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("row {}: invalid voucher detail", index + 2).into());
        }
        let mn_value = optional_cents(&row[mn_amount])
            .map_err(|error| format!("row {}: invalid mn_amount: {error}", index + 2))?;
        let us_value = optional_cents(&row[us_amount])
            .map_err(|error| format!("row {}: invalid us_amount: {error}", index + 2))?;
        if mn_value == 0 && us_value == 0 && zero_amount_currency.is_none() {
            return Err(format!(
                "row {}: at least one currency amount is required",
                index + 2
            )
            .into());
        }
        for (currency_value, amount_value) in [("MN", mn_value), ("US", us_value)] {
            let preserve_zero =
                mn_value == 0 && us_value == 0 && zero_amount_currency == Some(currency_value);
            if amount_value == 0 && !preserve_zero {
                continue;
            }
            let mut output = csv::StringRecord::new();
            for header in &journal_headers {
                if header == "currency" {
                    output.push_field(currency_value);
                } else if header == "amount" {
                    output.push_field(&money(amount_value));
                } else {
                    output.push_field(&row[voucher_columns[header]]);
                }
            }
            writer.write_record(&output)?;
        }
    }
    Ok(writer.into_inner()?)
}

pub(crate) fn unique_columns(
    headers: &csv::StringRecord,
    label: &str,
) -> Result<HashMap<String, usize>, Box<dyn Error>> {
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        if header.is_empty() || columns.insert(header.to_owned(), index).is_some() {
            return Err(format!("{label} has empty or duplicate columns").into());
        }
    }
    Ok(columns)
}

pub(super) fn optional_cents(value: &str) -> Result<i128, &'static str> {
    if value.is_empty() {
        Ok(0)
    } else {
        cents(value)
    }
}

pub(crate) fn prepare_journal_fixed_destination_schema(
    journal_data: &[u8],
    account_data: &[u8],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let accounts = plan_de_cuentas::load_account_settings(account_data)?;
    let configured = accounts.values().any(|settings| {
        !settings.debit_destination.is_empty() || !settings.credit_destination.is_empty()
    });
    let headers = csv::Reader::from_reader(journal_data).headers()?.clone();
    let columns = unique_columns(&headers, "journal")?;
    if !configured && !columns.contains_key(AUTOMATIC_ORIGIN_COLUMN) {
        return Ok(journal_data.to_vec());
    }
    prepare_journal_automatic_schema(journal_data)
}

pub(crate) fn prepare_journal_automatic_schema(
    journal_data: &[u8],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let headers = csv::Reader::from_reader(journal_data).headers()?.clone();
    let columns = unique_columns(&headers, "journal")?;
    let missing = [AUTOMATIC_ORIGIN_COLUMN, AUTOMATIC_SOURCE_ACCOUNT_COLUMN]
        .into_iter()
        .filter(|column| !columns.contains_key(*column))
        .collect::<Vec<_>>();
    append_csv_columns(journal_data, &headers, &missing, "journal")
}

pub(crate) fn write_voucher_rows(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    Ok(writer.into_inner()?)
}

pub(crate) fn fixed_destination_rows(
    headers: &csv::StringRecord,
    source_rows: &[csv::StringRecord],
    account_data: &[u8],
) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    let accounts = plan_de_cuentas::load_account_settings(account_data)?;
    for (account, settings) in &accounts {
        settings.validate_fixed_destination_mode(account)?;
    }
    let account_column = column(headers, "account")?;
    let side_column = column(headers, "side")?;
    let origin_column = headers
        .iter()
        .position(|header| header == AUTOMATIC_ORIGIN_COLUMN);
    let source_account_column = headers
        .iter()
        .position(|header| header == AUTOMATIC_SOURCE_ACCOUNT_COLUMN);
    let sequence_column = headers.iter().position(|header| header == "sequence");
    let cost_center_column = headers.iter().position(|header| header == "cost_center");
    let subjournal_column = column(headers, "subjournal")?;
    let voucher_column = column(headers, "voucher")?;
    let configured_accounts: HashSet<_> = accounts
        .iter()
        .filter(|(_, settings)| {
            !settings.debit_destination.is_empty() || !settings.credit_destination.is_empty()
        })
        .map(|(account, _)| account.as_str())
        .collect();
    if !source_rows
        .iter()
        .any(|row| configured_accounts.contains(&row[account_column]))
    {
        return Ok(Vec::new());
    }
    let amounts = JournalAmounts::from_headers(headers)?;
    let currency_column = headers.iter().position(|header| header == "currency");
    let source_account_column = source_account_column
        .ok_or("journal needs automatic_source_account to identify destination origins")?;
    let sequence_column =
        sequence_column.ok_or("journal needs sequence to generate fixed destination details")?;
    let mut next_sequence = HashMap::<(String, String), u64>::new();
    let mut existing_sequences = HashMap::<(String, String), HashSet<u64>>::new();
    let mut existing_sequence_text = HashMap::<(String, String), HashSet<String>>::new();
    for row in source_rows {
        let key = (
            row[subjournal_column].to_owned(),
            row[voucher_column].to_owned(),
        );
        let sequence = &row[sequence_column];
        existing_sequence_text
            .entry(key.clone())
            .or_default()
            .insert(sequence.to_owned());
        if let Ok(sequence) = sequence.parse::<u64>() {
            existing_sequences.entry(key).or_default().insert(sequence);
        }
    }

    let mut generated = Vec::new();
    for (index, source) in source_rows.iter().enumerate() {
        let account_code = &source[account_column];
        let settings = accounts.get(account_code).ok_or_else(|| {
            format!(
                "voucher row {} references unknown account {account_code}",
                index + 2
            )
        })?;
        let debit_destination = &settings.debit_destination;
        let credit_destination = &settings.credit_destination;
        if debit_destination.is_empty() && credit_destination.is_empty() {
            continue;
        }
        if debit_destination.is_empty() || credit_destination.is_empty() {
            return Err(
                format!("account {account_code} must configure both fixed destinations").into(),
            );
        }
        if debit_destination == credit_destination {
            return Err(format!(
                "account {account_code} cannot use the same debit and credit destination"
            )
            .into());
        }
        if currency_column.is_some_and(|column| MonedaAsiento::from_code(&source[column]).is_none())
        {
            return Err(format!("voucher row {} has an invalid currency", index + 2).into());
        }
        amounts
            .both(source, index + 2)
            .map_err(|error| format!("voucher row {}: {error}", index + 2))?;
        let source_side = LadoAsiento::from_detail_code(&source[side_column])
            .ok_or_else(|| format!("voucher row {} has an invalid side", index + 2))?;
        let debit_side = source_side
            .code_like(&source[side_column])
            .ok_or_else(|| format!("voucher row {} has an invalid side", index + 2))?;
        let credit_side = source_side
            .opposite()
            .code_like(&source[side_column])
            .ok_or_else(|| format!("voucher row {} has an invalid side", index + 2))?;
        let mut debit_fields: Vec<_> = source.iter().map(str::to_owned).collect();
        debit_fields[account_column] = debit_destination.to_owned();
        debit_fields[side_column] = debit_side.to_owned();
        set_fixed_destination_cost_center(
            &mut debit_fields,
            source,
            cost_center_column,
            account_code,
            debit_destination,
            &accounts,
            index + 2,
        )?;
        let mut credit_fields: Vec<_> = source.iter().map(str::to_owned).collect();
        credit_fields[account_column] = credit_destination.to_owned();
        credit_fields[side_column] = credit_side.to_owned();
        set_fixed_destination_cost_center(
            &mut credit_fields,
            source,
            cost_center_column,
            account_code,
            credit_destination,
            &accounts,
            index + 2,
        )?;
        if let Some(column) = origin_column {
            debit_fields[column] = FIXED_DESTINATION_ORIGIN.to_owned();
            credit_fields[column] = FIXED_DESTINATION_ORIGIN.to_owned();
        }
        debit_fields[source_account_column] = account_code.to_owned();
        credit_fields[source_account_column] = account_code.to_owned();
        let key = (
            source[subjournal_column].to_owned(),
            source[voucher_column].to_owned(),
        );
        let next = next_sequence
            .entry(key.clone())
            .or_insert(AUTOMATIC_SEQUENCE_START);
        if *next > AUTOMATIC_SEQUENCE_END - 1 {
            return Err(
                "fixed destinations exceed the supported automatic sequence range 8000–9999".into(),
            );
        }
        let second_sequence = *next + 1;
        let numeric_sequences = existing_sequences.get(&key);
        let text_sequences = existing_sequence_text.get(&key);
        if [*next, second_sequence].into_iter().any(|sequence| {
            numeric_sequences.is_some_and(|values| values.contains(&sequence))
                || text_sequences.is_some_and(|values| values.contains(&sequence.to_string()))
        }) {
            return Err(format!(
                "fixed destination sequence {next}–{second_sequence} collides in voucher {}/{}",
                key.0, key.1
            )
            .into());
        }
        debit_fields[sequence_column] = next.to_string();
        *next += 1;
        credit_fields[sequence_column] = next.to_string();
        *next += 1;
        generated.push(csv::StringRecord::from(debit_fields));
        generated.push(csv::StringRecord::from(credit_fields));
    }
    Ok(generated)
}

fn set_fixed_destination_cost_center(
    destination_row: &mut [String],
    source_row: &csv::StringRecord,
    cost_center_column: Option<usize>,
    source_account: &str,
    destination_account: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    let destination_settings = accounts
        .get(destination_account)
        .ok_or_else(|| format!("unknown fixed destination account {destination_account}"))?;
    if destination_settings.requires_cost_center {
        let Some(column) = cost_center_column else {
            return Err(format!(
                "voucher row {row_number}: fixed destination account {destination_account} requires a cost center, but journal has no cost_center column"
            )
            .into());
        };
        if source_row[column].is_empty() {
            return Err(format!(
                "voucher row {row_number}: fixed destination account {destination_account} requires a cost center, but source account {source_account} has none"
            )
            .into());
        }
    } else if let Some(column) = cost_center_column {
        destination_row[column].clear();
    }
    Ok(())
}

pub(super) fn guardar_datos(
    journal_data: &[u8],
    voucher_data: &[u8],
    account_data: &[u8],
    subjournal_data: &[u8],
    cost_center_data: Option<&[u8]>,
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
    area_data: Option<&[u8]>,
    require_area_catalog: bool,
    payment_program: Option<PaymentProgramData>,
    operation: Operacion<'_>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let (replace, periods, states, permitir_asiento_cierre) = match operation {
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre,
        } => (false, periods, None, permitir_asiento_cierre),
        Operacion::Modificar {
            periods,
            states,
            permitir_asiento_cierre,
        } => (true, periods, Some(states), permitir_asiento_cierre),
    };
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let headers = journal_reader.headers()?.clone();
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    if voucher_reader.headers()? != &headers {
        return Err("journal and voucher columns must match in order".into());
    }
    let journal_rows: Vec<_> = journal_reader.records().collect::<Result<_, _>>()?;
    let automatic_origin = headers
        .iter()
        .position(|header| header == AUTOMATIC_ORIGIN_COLUMN);
    let mut voucher_rows = Vec::new();
    for (index, record) in voucher_reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!("voucher row {} has the wrong number of fields", index + 2).into());
        }
        if let Some(column) = automatic_origin {
            match row[column].as_ref() {
                "" => voucher_rows.push(row),
                FIXED_DESTINATION_ORIGIN => {}
                COST_CENTER_TRANSFER_ORIGIN => {}
                value => {
                    return Err(format!(
                        "voucher row {} has unknown automatic origin {value}",
                        index + 2
                    )
                    .into());
                }
            }
        } else {
            voucher_rows.push(row);
        }
    }
    let first = voucher_rows.first().ok_or("voucher has no lines")?;
    let key = (&first[sub], &first[number]);
    if voucher_rows
        .iter()
        .any(|row| (&row[sub], &row[number]) != key)
    {
        return Err("input must contain one voucher".into());
    }
    let source_voucher_data = write_voucher_rows(&headers, &voucher_rows)?;
    subdiarios::validar_comprobante(subjournal_data, &source_voucher_data)?;
    let exists = journal_rows
        .iter()
        .any(|row| (&row[sub], &row[number]) == key);
    if exists && !replace {
        return Err("voucher already exists in journal".into());
    }
    if !exists && replace {
        return Err("voucher not found".into());
    }
    let date = column(&headers, "date")?;
    let voucher_date = &first[date];
    if !valid_date(voucher_date) {
        return Err("invalid voucher date".into());
    }
    if &first[sub] == "99" && voucher_date.get(5..7) == Some("12") && !permitir_asiento_cierre {
        return Err(
            "December subjournal 99 vouchers must use the guarded asientos-cierre registration command"
                .into(),
        );
    }
    let voucher_month = periodos::MesContable::parse(&voucher_date[..7])?;
    periodos::validar_abierto_mes(periods, voucher_month)?;
    if replace {
        validate_edit_status(
            states.ok_or("status CSV required to modify a voucher")?,
            key.0,
            key.1,
            &headers,
            &voucher_rows,
        )?;
    }
    validate_manual_entries(
        account_data,
        &source_voucher_data,
        cost_center_data,
        area_data,
        require_area_catalog,
    )?;
    validate_new_voucher_details(
        account_data,
        &source_voucher_data,
        annex_data,
        document_type_data,
    )?;
    if let Some(context) = payment_program {
        tipos_pago_programa::validar_comprobante(
            &source_voucher_data,
            &context.settings,
            &context.methods,
            &context.table,
            &context.module,
            &context.program,
        )?;
    }
    let mut merged = csv::Writer::from_writer(Vec::new());
    merged.write_record(&headers)?;
    for row in journal_rows
        .iter()
        .filter(|row| !replace || (&row[sub], &row[number]) != key)
        .chain(voucher_rows.iter())
    {
        merged.write_record(row)?;
    }
    let merged = merged.into_inner()?;
    let chart = translate_accounts(account_data)?;
    let details = translate_journal(&merged)?;
    validate_account_types_with_area_references(
        account_data,
        &merged,
        cost_center_data,
        annex_data,
        document_type_data,
        area_data,
    )?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }
    Ok(merged)
}

pub(crate) fn number_voucher(
    template: &[u8],
    numbering: &[u8],
    subjournals: &[u8],
) -> Result<(String, Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(template);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let rows: Vec<_> = reader.records().collect::<Result<_, _>>()?;
    let first = rows.first().ok_or("voucher has no lines")?;
    let voucher_date = &first[date];
    if !valid_date(voucher_date) {
        return Err("invalid voucher date".into());
    }
    if rows.iter().any(|row| {
        row[subjournal] != first[subjournal] || !(row[number].is_empty() || &row[number] == "AUTO")
    }) {
        return Err("automatic entry needs one subjournal and blank or AUTO voucher fields".into());
    }
    let (voucher_number, updated_numbering) = numeracion_comprobantes::next_number(
        numbering,
        subjournals,
        &voucher_date[..7],
        &first[subjournal],
    )?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in rows {
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        fields[number] = voucher_number.clone();
        writer.write_record(fields)?;
    }
    Ok((voucher_number, writer.into_inner()?, updated_numbering))
}

fn write_new_outputs(
    journal_path: &Path,
    journal_data: &[u8],
    numbering_path: &Path,
    numbering_data: &[u8],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    write_new_files(
        &[
            (journal_path, journal_data),
            (numbering_path, numbering_data),
        ],
        inputs,
    )
}

pub(super) fn validate_edit_status(
    states: &Path,
    subjournal: &str,
    voucher: &str,
    voucher_headers: &csv::StringRecord,
    voucher_rows: &[csv::StringRecord],
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(states)?;
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "subjournal")?;
    let number = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let status_date = column(&headers, "date")?;
    let voucher_date = column(voucher_headers, "date")?;
    let mut seen = HashSet::new();
    let mut selected = None;
    for row in reader.records() {
        let row = row?;
        let key = (row[sub].to_owned(), row[number].to_owned());
        let voucher_status = EstadoComprobanteTipo::parse(&row[status], &row[hash])?;
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&row[status_date]) {
            return Err("invalid voucher status row".into());
        }
        if !seen.insert(key.clone()) {
            return Err("duplicate voucher status".into());
        }
        if (key.0.as_str(), key.1.as_str()) == (subjournal, voucher) {
            selected = Some((voucher_status, row[status_date].to_owned()));
        }
    }
    let (status, status_date) = selected.ok_or("voucher status not found")?;
    if status != EstadoComprobanteTipo::Pendiente {
        return Err("finalized voucher must be reopened before modification".into());
    }
    let date = &voucher_rows[0][voucher_date];
    if !valid_date(date) || &status_date != date {
        return Err("voucher date must match its status date".into());
    }
    Ok(())
}
