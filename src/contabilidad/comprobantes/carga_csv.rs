use super::estado::agregar_estado_pendiente;
use super::{
    Operacion, guardar_datos, normalize_voucher, normalize_voucher_preserving_zero_amount,
    number_voucher, prepare_detail_conversion_schema, split_voucher_metadata, unique_columns,
    write_new_files,
};
use crate::{
    contabilidad::{
        areas,
        comprobantes::{self, conversion},
        cuentas_bancos,
        importes::cents,
        lado_asiento::LadoAsiento,
        moneda::MonedaAsiento,
        numeracion_comprobantes, plan_de_cuentas, subdiarios, tablas_generales, tipo_cambio,
    },
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) const INPUT_HEADERS: [&str; 40] = [
    "subjournal",
    "voucher",
    "date",
    "currency",
    "voucher_description",
    "custom_rate",
    "conversion_kind",
    "conversion_flag",
    "conversion_date",
    "account",
    "annex",
    "cost_center",
    "side",
    "original_amount",
    "us_amount",
    "mn_amount",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "memo",
    "reference_annex",
    "payment_method",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "cash_register_machine_number",
    "document_reference_2_base",
    "document_reference_2_igv",
    "machine_reference_type",
    "cash_register_number",
    "operation_date",
    "tax_rate_type",
    "tax_rate",
    "tax_base_usd",
    "tax_base_mn",
    "conversion_rate_selection",
    "igv_without_credit",
    "igv_rate",
];

pub(crate) const CTMOVI32_METADATA_HEADERS: [&str; 5] = [
    "legacy_corig",
    "legacy_cform",
    "legacy_ctipcom",
    "legacy_cextor",
    "legacy_dctaori",
];

pub(crate) const CTMOVI40_METADATA_HEADERS: [&str; 5] = [
    "legacy_ctipo",
    "legacy_ctipcam",
    "legacy_cflag",
    "legacy_cfeccam",
    "legacy_ctotal",
];

const CTMOVI40_DETAIL_METADATA_HEADERS_V1: [&str; 1] = ["legacy_dcodmon"];

const CTMOVI40_DETAIL_METADATA_HEADERS_V2: [&str; 16] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS: [&str; 17] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "dfeccom2",
];

const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_V1: [&str; 17] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "te_amount",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE: [&str; 18] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "te_amount",
    "dfeccom2",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_DOCUMENT_DATES: [&str; 19] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "dfeccom2",
    "legacy_dfecdoc2",
    "legacy_dfecven2",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_AND_DOCUMENT_DATES: [&str; 20] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "te_amount",
    "dfeccom2",
    "legacy_dfecdoc2",
    "legacy_dfecven2",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY: [&str; 19] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "te_amount",
    "te_currency",
    "dfeccom2",
];

pub(crate) const CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY_AND_DOCUMENT_DATES: [&str; 21] = [
    "legacy_dcodmon",
    "legacy_dcodarc",
    "legacy_dtipcam",
    "legacy_dmoncom",
    "legacy_dcolcom",
    "legacy_dbascom",
    "legacy_dinacom",
    "legacy_digvcom",
    "legacy_dtpconv",
    "legacy_dflgcom",
    "legacy_danecom",
    "legacy_dtipaco",
    "legacy_dtidref",
    "legacy_dndoref",
    "legacy_dfecref",
    "legacy_dmaqref",
    "te_amount",
    "te_currency",
    "dfeccom2",
    "legacy_dfecdoc2",
    "legacy_dfecven2",
];

pub(crate) const CTMOVI54_DETAIL_METADATA_HEADERS: [&str; 7] = [
    "legacy_ctmovi54_supplier_annex",
    "legacy_ctmovi54_purchase_register_column",
    "legacy_ctmovi54_exclude_purchase_register",
    "legacy_ctmovi54_conversion_rate_source",
    "legacy_ctmovi54_taxed_mn",
    "legacy_ctmovi54_taxed_us",
    "legacy_ctmovi54_untaxed_amount",
];

const EXTENSION_FIELDS: [&str; 26] = [
    "annex",
    "cost_center",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "memo",
    "reference_annex",
    "payment_method",
    "document_reference_2_type",
    "document_reference_2_number",
    "document_reference_2_date",
    "original_amount",
    "document_reference_2_base",
    "document_reference_2_igv",
    "machine_reference_type",
    "cash_register_number",
    "operation_date",
    "tax_rate_type",
    "tax_rate",
    "tax_base_usd",
    "tax_base_mn",
    "cash_register_machine_number",
    "igv_without_credit",
    "igv_rate",
];

const EXTRA_FIELDS: [(&str, usize); 20] = [
    ("account", 9),
    ("annex", 10),
    ("cost_center", 11),
    ("side", 12),
    ("document_type", 16),
    ("document_number", 17),
    ("document_date", 18),
    ("due_date", 19),
    ("area", 20),
    ("memo", 21),
    ("reference_annex", 22),
    ("payment_method", 23),
    ("document_reference_2_type", 24),
    ("document_reference_2_number", 25),
    ("document_reference_2_date", 26),
    ("cash_register_machine_number", 27),
    ("document_reference_2_base", 28),
    ("document_reference_2_igv", 29),
    ("machine_reference_type", 30),
    ("cash_register_number", 31),
];

const OTHER_EXTRA_FIELDS: [(&str, usize); 35] = [
    ("operation_date", 32),
    ("tax_rate_type", 33),
    ("tax_rate", 34),
    ("tax_base_usd", 35),
    ("tax_base_mn", 36),
    ("igv_without_credit", 38),
    ("igv_rate", 39),
    ("legacy_corig", 40),
    ("legacy_cform", 41),
    ("legacy_ctipcom", 42),
    ("legacy_cextor", 43),
    ("legacy_dctaori", 44),
    ("legacy_ctipo", 45),
    ("legacy_ctipcam", 46),
    ("legacy_cflag", 47),
    ("legacy_cfeccam", 48),
    ("legacy_ctotal", 49),
    ("legacy_dcodmon", 50),
    ("legacy_dcodarc", 51),
    ("legacy_dtipcam", 52),
    ("legacy_dmoncom", 53),
    ("legacy_dcolcom", 54),
    ("legacy_dbascom", 55),
    ("legacy_dinacom", 56),
    ("legacy_digvcom", 57),
    ("legacy_dtpconv", 58),
    ("legacy_dflgcom", 59),
    ("legacy_danecom", 60),
    ("legacy_dtipaco", 61),
    ("legacy_dtidref", 62),
    ("legacy_dndoref", 63),
    ("legacy_dfecref", 64),
    ("legacy_dmaqref", 65),
    ("te_amount", 66),
    ("te_currency", TE_CURRENCY_INPUT_INDEX),
];

const TE_CURRENCY_INPUT_INDEX: usize = 67;

const MAX_AMOUNT_CENTS: i128 = 9_999_999_999_999;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    Preserve,
    Generate,
}

pub struct Sources<'a> {
    pub periods: &'a Path,
    pub states: &'a Path,
    pub journal: &'a Path,
    pub input: &'a Path,
    pub accounts: &'a Path,
    pub subjournals: &'a Path,
    pub numbering: Option<&'a Path>,
    pub rates: Option<&'a Path>,
    pub cost_centers: Option<&'a Path>,
    pub annexes: Option<&'a Path>,
    pub document_types: Option<&'a Path>,
    pub areas: Option<&'a Path>,
    pub general_tables: &'a Path,
    pub bank_accounts: Option<&'a Path>,
    pub bank_subjournals: Option<&'a Path>,
}

pub struct Outputs<'a> {
    pub journal: &'a Path,
    pub states: &'a Path,
    pub numbering: Option<&'a Path>,
}

struct Group {
    source_subjournal: String,
    source_voucher: String,
    dfeccom2_column: Option<usize>,
    dfecdoc2_column: Option<usize>,
    dfecven2_column: Option<usize>,
    te_currency_column: Option<usize>,
    first: Vec<String>,
    rows: Vec<Vec<String>>,
    row_lines: Vec<usize>,
    first_line: usize,
}

struct ImportedGroups {
    groups: Vec<Group>,
    metadata_headers: Vec<&'static str>,
}

struct Assignment {
    source_subjournal: String,
    source_voucher: String,
    subjournal: String,
    voucher: String,
    lines: usize,
}

struct Batch {
    journal: Vec<u8>,
    states: Vec<u8>,
    numbering: Option<Vec<u8>>,
    assignments: Vec<Assignment>,
    inputs: Vec<String>,
}

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(INPUT_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn validar(
    sources: Sources<'_>,
    numbering: Numbering,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let input = fs::read(sources.input)?;
    let batch = build(sources, numbering, &input, &[], None, &[])?;
    write_summary(&batch.assignments, &mut out)
}

pub fn importar(
    sources: Sources<'_>,
    numbering: Numbering,
    outputs: Outputs<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let input = fs::read(sources.input)?;
    let batch = build(sources, numbering, &input, &[], None, &[])?;
    write_import(batch, numbering, outputs, &[], out)
}

pub(crate) fn validar_desde_entrada(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_desde_entrada_interno(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        None,
        out,
    )
}

pub(crate) fn validar_desde_entrada_con_anexos(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    annexes_override: &[u8],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_desde_entrada_interno(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        Some(annexes_override),
        out,
    )
}

fn validar_desde_entrada_interno(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    annexes_override: Option<&[u8]>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let periods = sources.periods;
    let accounts = sources.accounts;
    let cost_centers = sources.cost_centers;
    let annexes = sources.annexes;
    let document_types = sources.document_types;
    let areas = sources.areas;
    let batch = build(
        sources,
        numbering,
        input,
        additional_inputs,
        annexes_override,
        &[],
    )?;
    let batch = finalize_imported_vouchers(
        batch,
        periods,
        accounts,
        cost_centers,
        annexes,
        annexes_override,
        document_types,
        areas,
        finalized_vouchers,
    )?;
    write_summary(&batch.assignments, &mut out)
}

pub(crate) fn importar_desde_entrada(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    outputs: Outputs<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    importar_desde_entrada_con_salidas(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        outputs,
        &[],
        out,
    )
}

pub(crate) fn importar_desde_entrada_con_salidas(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    outputs: Outputs<'_>,
    additional_outputs: &[(&Path, &[u8])],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    importar_desde_entrada_interno(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        outputs,
        additional_outputs,
        None,
        &[],
        out,
    )
}

pub(crate) fn importar_desde_entrada_con_salidas_preservando_detalles_cero(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    zero_amount_vouchers: &[(String, String)],
    outputs: Outputs<'_>,
    additional_outputs: &[(&Path, &[u8])],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    importar_desde_entrada_interno(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        outputs,
        additional_outputs,
        None,
        zero_amount_vouchers,
        out,
    )
}

pub(crate) fn importar_desde_entrada_con_salidas_y_anexos(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    outputs: Outputs<'_>,
    additional_outputs: &[(&Path, &[u8])],
    annexes_override: &[u8],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    importar_desde_entrada_interno(
        sources,
        numbering,
        input,
        additional_inputs,
        finalized_vouchers,
        outputs,
        additional_outputs,
        Some(annexes_override),
        &[],
        out,
    )
}

fn importar_desde_entrada_interno(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    finalized_vouchers: &[(String, String)],
    outputs: Outputs<'_>,
    additional_outputs: &[(&Path, &[u8])],
    annexes_override: Option<&[u8]>,
    zero_amount_vouchers: &[(String, String)],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let periods = sources.periods;
    let accounts = sources.accounts;
    let cost_centers = sources.cost_centers;
    let annexes = sources.annexes;
    let document_types = sources.document_types;
    let areas = sources.areas;
    let batch = build(
        sources,
        numbering,
        input,
        additional_inputs,
        annexes_override,
        zero_amount_vouchers,
    )?;
    let batch = finalize_imported_vouchers(
        batch,
        periods,
        accounts,
        cost_centers,
        annexes,
        annexes_override,
        document_types,
        areas,
        finalized_vouchers,
    )?;
    write_import(batch, numbering, outputs, additional_outputs, out)
}

fn finalize_imported_vouchers(
    mut batch: Batch,
    periods: &Path,
    accounts: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    annexes_override: Option<&[u8]>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    vouchers: &[(String, String)],
) -> Result<Batch, Box<dyn Error>> {
    if vouchers.is_empty() {
        return Ok(batch);
    }
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = match annexes_override {
        Some(data) => Some(data.to_vec()),
        None => annexes.map(fs::read).transpose()?,
    };
    let document_type_data = document_types.map(fs::read).transpose()?;
    let area_data = areas.map(fs::read).transpose()?;
    for (subjournal, voucher) in vouchers {
        batch.states = comprobantes::finalizar_desde_datos(
            periods,
            &batch.states,
            &batch.journal,
            &account_data,
            subjournal,
            voucher,
            cost_center_data.as_deref(),
            annex_data.as_deref(),
            document_type_data.as_deref(),
            area_data.as_deref(),
            true,
        )?;
    }
    Ok(batch)
}

fn write_import(
    batch: Batch,
    numbering: Numbering,
    outputs: Outputs<'_>,
    additional_outputs: &[(&Path, &[u8])],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if outputs.journal.as_os_str() == "-" || outputs.states.as_os_str() == "-" {
        return Err("journal and state outputs must be file paths, not -".into());
    }
    let mut writes = vec![
        (outputs.journal, batch.journal.as_slice()),
        (outputs.states, batch.states.as_slice()),
    ];
    if numbering == Numbering::Generate {
        let path = outputs
            .numbering
            .ok_or("automatic numbering needs a numbering output")?;
        writes.push((
            path,
            batch
                .numbering
                .as_deref()
                .ok_or("numbering was not generated")?,
        ));
    } else if outputs.numbering.is_some() {
        return Err("preserved numbering does not use a numbering output".into());
    }
    writes.extend_from_slice(additional_outputs);
    let input_paths = batch.inputs.iter().map(Path::new).collect::<Vec<_>>();
    write_new_files(&writes, &input_paths)?;
    write_summary(&batch.assignments, &mut out)
}

fn build(
    sources: Sources<'_>,
    numbering: Numbering,
    input: &[u8],
    additional_inputs: &[&Path],
    annexes_override: Option<&[u8]>,
    zero_amount_vouchers: &[(String, String)],
) -> Result<Batch, Box<dyn Error>> {
    if numbering == Numbering::Preserve && sources.numbering.is_some() {
        return Err("preserved numbering uses - and does not read a numbering file".into());
    }
    let ImportedGroups {
        groups,
        metadata_headers,
    } = read_groups(input)?;
    let mut journal = extend_journal(&fs::read(sources.journal)?, &metadata_headers)?;
    let mut states = fs::read(sources.states)?;
    let accounts = fs::read(sources.accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&accounts)?;
    let subjournals = fs::read(sources.subjournals)?;
    let cost_centers = sources.cost_centers.map(fs::read).transpose()?;
    let annexes = match annexes_override {
        Some(data) => Some(data.to_vec()),
        None => sources.annexes.map(fs::read).transpose()?,
    };
    let document_types = sources.document_types.map(fs::read).transpose()?;
    let area_data = sources.areas.map(fs::read).transpose()?;
    let area_catalog = area_data.as_deref().map(areas::load).transpose()?;
    let general_table_data = fs::read(sources.general_tables)?;
    let general_table_codes = tablas_generales::load_code_catalog(&general_table_data)?;
    if sources.bank_accounts.is_some() != sources.bank_subjournals.is_some() {
        return Err("bank accounts and bank subjournals must be provided together".into());
    }
    let bank_accounts = sources
        .bank_accounts
        .map(cuentas_bancos::load_by_ledger_account)
        .transpose()?;
    let bank_subjournals = sources
        .bank_subjournals
        .map(subdiarios::load_names)
        .transpose()?;
    let mut numbering_data = if numbering == Numbering::Generate {
        Some(if let Some(path) = sources.numbering {
            numeracion_comprobantes::read_or_empty(path)?
        } else {
            b"month,subjournal,last_number\n".to_vec()
        })
    } else {
        None
    };
    let mut document_references = document_reference_index(&journal)?;
    let mut assignments = Vec::with_capacity(groups.len());
    for group in groups {
        validate_group(&group, numbering)?;
        validate_group_annexes(&group, &account_settings)?;
        validate_conditional_references(&group, bank_accounts.as_ref(), bank_subjournals.as_ref())?;
        validate_areas(&group, &account_settings, area_catalog.as_ref())?;
        validate_currency_codes(&group, &general_table_codes)?;
        validate_payment_methods(&group, &general_table_codes)?;
        validate_tax_rate_fields(&group, &account_settings, &general_table_codes)?;
        let journal_with_extensions = extend_journal(&journal, &metadata_headers)?;
        let raw = render_group(&group, &journal_with_extensions, numbering)?;
        let converted = convert_group(&group, &raw, sources.rates)?;
        let (metadata, detail) = split_voucher_metadata(&journal_with_extensions, &converted)?;
        let detail = complete_bimonetary(&journal_with_extensions, &detail)?;
        let (mut next_journal, detail) = prepare_detail_conversion_schema(
            &journal_with_extensions,
            &detail,
            metadata.conversion.as_deref(),
        )?;
        let zero_amount_voucher = zero_amount_vouchers.iter().any(|(subjournal, voucher)| {
            subjournal == &group.source_subjournal && voucher == &group.source_voucher
        });
        let detail = if zero_amount_voucher {
            normalize_voucher_preserving_zero_amount(&next_journal, &detail, &group.first[3])?
        } else {
            normalize_voucher(&next_journal, &detail)?
        };
        let (detail, actual_number) = if numbering == Numbering::Generate {
            let (number, numbered, next_numbering) = number_voucher(
                &detail,
                numbering_data
                    .as_deref()
                    .ok_or("numbering input is missing")?,
                &subjournals,
            )?;
            numbering_data = Some(next_numbering);
            (numbered, number)
        } else {
            (detail, group.source_voucher.clone())
        };
        validate_group_document_references(&mut document_references, &group, &actual_number)?;
        next_journal = guardar_datos(
            &next_journal,
            &detail,
            &accounts,
            &subjournals,
            cost_centers.as_deref(),
            annexes.as_deref(),
            document_types.as_deref(),
            area_data.as_deref(),
            true,
            None,
            Operacion::Agregar {
                periods: sources.periods,
                permitir_asiento_cierre: false,
            },
        )?;
        states = agregar_estado_pendiente(&states, &detail, &metadata)?.0;
        journal = next_journal;
        assignments.push(Assignment {
            source_subjournal: group.source_subjournal.clone(),
            source_voucher: group.source_voucher.clone(),
            subjournal: group.source_subjournal,
            voucher: actual_number,
            lines: group.rows.len(),
        });
    }
    let mut inputs: Vec<_> = [
        Some(sources.periods),
        Some(sources.states),
        Some(sources.journal),
        Some(sources.input),
        Some(sources.accounts),
        Some(sources.subjournals),
        sources.numbering,
        sources.rates,
        sources.cost_centers,
        sources.annexes,
        sources.document_types,
        sources.areas,
        Some(sources.general_tables),
    ]
    .into_iter()
    .flatten()
    .map(|path| path.to_string_lossy().into_owned())
    .collect();
    inputs.extend(
        additional_inputs
            .iter()
            .map(|path| path.to_string_lossy().into_owned()),
    );
    Ok(Batch {
        journal,
        states,
        numbering: numbering_data,
        assignments,
        inputs,
    })
}

fn validate_group_annexes(
    group: &Group,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    for (row, line) in group.rows.iter().zip(&group.row_lines) {
        let Some(settings) = accounts.get(&row[9]) else {
            continue;
        };
        if settings.requires_annex() && settings.annex_type.is_empty() {
            return Err(format!(
                "row {line}: account {} requires an annex type for balance level 2 or 3",
                row[9]
            )
            .into());
        }
        if settings.requires_annex() && row[10].is_empty() {
            return Err(format!("row {line}: account {} requires annex", row[9]).into());
        }
    }
    Ok(())
}

fn validate_areas(
    group: &Group,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    areas: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<(), Box<dyn Error>> {
    for (detail, line) in group.rows.iter().zip(&group.row_lines) {
        let account_code = &detail[9];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {line}: unknown account {account_code}"))?;
        let code = &detail[20];
        if code.is_empty() {
            continue;
        }
        if !account.requires_area {
            return Err(
                format!("row {line}: account {account_code} is not configured for area").into(),
            );
        }
        let areas = areas.ok_or("area codes require an areas CSV")?;
        if !areas.contains_key(code) {
            return Err(format!("row {line}: unknown area {code}").into());
        }
    }
    Ok(())
}

fn validate_currency_codes(
    group: &Group,
    tables: &tablas_generales::CodeCatalog,
) -> Result<(), Box<dyn Error>> {
    if !tables.has_table("03") {
        return Err(
            "general-tables CSV must contain Table 03 to validate voucher currencies".into(),
        );
    }
    for (detail, line) in group.rows.iter().zip(&group.row_lines) {
        let currency = &detail[3];
        if !tables.contains("03", currency) {
            return Err(format!("row {line}: unknown Table 03 currency {currency}").into());
        }
        if let Some(te_currency) = group
            .te_currency_column
            .and_then(|column| detail.get(column))
            .filter(|code| !code.is_empty())
        {
            if matches!(te_currency.as_str(), "MN" | "US") {
                return Err(format!(
                    "row {line}: te_currency must identify a third currency, not {te_currency}"
                )
                .into());
            }
            if !tables.contains("03", te_currency) {
                return Err(
                    format!("row {line}: unknown Table 03 te_currency {te_currency}").into(),
                );
            }
        }
    }
    Ok(())
}

fn validate_payment_methods(
    group: &Group,
    tables: &tablas_generales::CodeCatalog,
) -> Result<(), Box<dyn Error>> {
    for (detail, line) in group.rows.iter().zip(&group.row_lines) {
        let code = &detail[23];
        if code.is_empty() {
            continue;
        }
        if !tables.has_table("S1") {
            return Err(
                "payment method codes require a general-tables CSV containing Table S1".into(),
            );
        }
        if !tables.contains("S1", code) {
            return Err(format!("row {line}: unknown Table S1 payment method {code}").into());
        }
    }
    Ok(())
}

fn validate_tax_rate_fields(
    group: &Group,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    tables: &tablas_generales::CodeCatalog,
) -> Result<(), Box<dyn Error>> {
    for (detail, line) in group.rows.iter().zip(&group.row_lines) {
        let code = &detail[33];
        if code.is_empty()
            && detail[34].is_empty()
            && detail[35].is_empty()
            && detail[36].is_empty()
        {
            continue;
        }
        let account_code = &detail[9];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {line}: unknown account {account_code}"))?;
        let table = account
            .tax_rate_type
            .map(|rate_type| rate_type.table_code())
            .ok_or_else(|| {
                format!("row {line}: account {account_code} is not configured for tax rate fields")
            })?;
        if code.is_empty() {
            continue;
        }
        let max_code_length = if table == "28" { 5 } else { 2 };
        if code.chars().count() > max_code_length {
            return Err(
                format!("row {line}: tax_rate_type exceeds {max_code_length} characters").into(),
            );
        }
        if !tables.has_table(table) {
            return Err(format!(
                "tax rate codes require a general-tables CSV containing Table {table}"
            )
            .into());
        }
        if !tables.contains(table, code) {
            return Err(format!("row {line}: unknown Table {table} tax rate {code}").into());
        }
    }
    Ok(())
}

fn validate_conditional_references(
    group: &Group,
    bank_accounts: Option<&BTreeMap<String, Vec<(String, String)>>>,
    bank_subjournals: Option<&BTreeMap<String, String>>,
) -> Result<(), Box<dyn Error>> {
    let bank_subjournal = bank_subjournals
        .is_some_and(|subjournals| subjournals.contains_key(group.source_subjournal.trim()));
    for (detail, line) in group.rows.iter().zip(&group.row_lines) {
        let bank_ledger_account =
            bank_accounts.is_some_and(|accounts| accounts.contains_key(detail[9].trim()));
        if bank_subjournal && bank_ledger_account && !matches!(detail[16].trim(), "NA" | "ND") {
            return Err(format!("row {line}: bank document type must be NA or ND").into());
        }

        if !matches!(detail[16].as_str(), "NA" | "ND")
            && (detail[24..27].iter().any(|value| !value.is_empty())
                || detail[28..30].iter().any(|value| !value.is_empty()))
        {
            return Err(format!(
                "row {line}: secondary document fields require document_type NA or ND"
            )
            .into());
        }

        let machine_number = &detail[27];
        let machine_reference_type = &detail[30];
        let machine_serial = &detail[31];
        let operation_date = &detail[32];
        if !machine_reference_type.is_empty() && machine_reference_type != "MQ" {
            return Err(format!("row {line}: machine_reference_type must be MQ").into());
        }
        if (!machine_reference_type.is_empty()
            || !machine_number.is_empty()
            || !machine_serial.is_empty()
            || !operation_date.is_empty())
            && detail[16] != "TK"
        {
            return Err(
                format!("row {line}: machine reference fields require document_type TK").into(),
            );
        }
        if (!machine_number.is_empty() || !machine_serial.is_empty() || !operation_date.is_empty())
            && machine_reference_type != "MQ"
        {
            return Err(format!(
                "row {line}: machine number and operation date require machine_reference_type MQ"
            )
            .into());
        }
        if machine_reference_type == "MQ" {
            if machine_number.is_empty() {
                return Err(format!(
                    "row {line}: cash_register_machine_number is required for machine reference MQ"
                )
                .into());
            }
            if !machine_number
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric())
            {
                return Err(format!(
                    "row {line}: cash_register_machine_number must be alphanumeric"
                )
                .into());
            }
            if machine_serial.is_empty() {
                return Err(format!(
                    "row {line}: cash_register_number is required for machine reference MQ"
                )
                .into());
            }
            if machine_serial.chars().count() > 15 {
                return Err(format!(
                    "row {line}: cash_register_number must not exceed 15 characters"
                )
                .into());
            }
            if operation_date.is_empty() {
                return Err(format!(
                    "row {line}: operation_date is required for machine reference MQ"
                )
                .into());
            }
        }
    }
    Ok(())
}

fn document_reference_index(
    journal: &[u8],
) -> Result<HashMap<(String, String), HashSet<(String, String)>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut index = HashMap::new();

    for (row_index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "journal row {} has the wrong number of columns",
                row_index + 2
            )
            .into());
        }
        if journal_row_is_deleted(&row, deleted_column, row_index + 2)? {
            continue;
        }
        let key = (
            row[document_type].trim().to_owned(),
            row[document_number].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        index.entry(key).or_insert_with(HashSet::new).insert((
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        ));
    }
    Ok(index)
}

fn validate_group_document_references(
    index: &mut HashMap<(String, String), HashSet<(String, String)>>,
    group: &Group,
    actual_voucher: &str,
) -> Result<(), Box<dyn Error>> {
    let voucher_key = (
        group.source_subjournal.trim().to_owned(),
        actual_voucher.trim().to_owned(),
    );
    for (row, line) in group.rows.iter().zip(&group.row_lines) {
        let key = (row[16].trim().to_owned(), row[17].trim().to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        let owners = index.entry(key.clone()).or_default();
        if owners.iter().any(|owner| owner != &voucher_key) {
            return Err(format!(
                "row {line}: document type {} and number {} are already registered in another voucher",
                key.0, key.1
            )
            .into());
        }
        owners.insert(voucher_key.clone());
    }
    Ok(())
}

fn read_groups(data: &[u8]) -> Result<ImportedGroups, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let base_headers_match = headers.iter().take(INPUT_HEADERS.len()).eq(INPUT_HEADERS);
    if !base_headers_match {
        return Err("CSV columns must match the exported voucher-import template in order".into());
    }
    let metadata_headers = metadata_headers_for_headers(&headers)?;
    let mut seen = HashSet::new();
    if headers.iter().any(|header| !seen.insert(header)) {
        return Err("voucher-import CSV has duplicate columns".into());
    }
    let mut groups: Vec<Group> = Vec::new();
    let detail_metadata_len = detail_metadata_len(&metadata_headers);
    let header_metadata_end = headers.len() - detail_metadata_len;
    let mut positions = HashMap::new();
    let mut closed = HashSet::new();
    let mut current = None;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        let mut row = record.iter().map(str::to_owned).collect::<Vec<_>>();
        for date_column in [2, 18, 19, 26, 32] {
            row[date_column] = normalize_optional_date(&row[date_column], index + 2, date_column)?;
        }
        let subjournal = row[0].clone();
        let voucher = row[1].clone();
        if subjournal.is_empty() || voucher.is_empty() {
            return Err(format!(
                "row {}: subjournal and voucher control are required",
                index + 2
            )
            .into());
        }
        let key = (subjournal.clone(), voucher.clone());
        if current.as_ref() != Some(&key) {
            if let Some(previous) = current.replace(key.clone()) {
                closed.insert(previous);
            }
            if closed.contains(&key) {
                return Err(format!(
                    "row {}: voucher details must be contiguous in the CSV",
                    index + 2
                )
                .into());
            }
        }
        if let Some(position) = positions.get(&key).copied() {
            let group: &mut Group = &mut groups[position];
            for column in [0, 1, 2, 3, 4, 5, 6, 7, 8, 37]
                .into_iter()
                .chain(INPUT_HEADERS.len()..header_metadata_end)
                .filter(|column| headers.get(*column) != Some("legacy_dctaori"))
            {
                if group.first[column] != row[column] {
                    return Err(format!(
                        "row {}: voucher header field {} differs from row {}",
                        index + 2,
                        headers.get(column).unwrap_or_default(),
                        group.first_line
                    )
                    .into());
                }
            }
            group.rows.push(row);
            group.row_lines.push(index + 2);
        } else {
            positions.insert(key, groups.len());
            groups.push(Group {
                source_subjournal: subjournal,
                source_voucher: voucher,
                dfeccom2_column: headers.iter().position(|header| header == "dfeccom2"),
                dfecdoc2_column: headers
                    .iter()
                    .position(|header| header == "legacy_dfecdoc2"),
                dfecven2_column: headers
                    .iter()
                    .position(|header| header == "legacy_dfecven2"),
                te_currency_column: headers.iter().position(|header| header == "te_currency"),
                first: row.clone(),
                rows: vec![row],
                row_lines: vec![index + 2],
                first_line: index + 2,
            });
        }
    }
    if groups.is_empty() {
        return Err("voucher-import CSV has no detail rows".into());
    }
    Ok(ImportedGroups {
        groups,
        metadata_headers,
    })
}

pub(crate) fn validar_ejercicio(input: &Path, year: &str) -> Result<(), Box<dyn Error>> {
    let groups = read_groups(&fs::read(input)?)?.groups;
    let year_prefix = format!("{year}-");
    for group in groups {
        if group.first[2].is_empty() {
            return Err(format!("row {}: voucher date is required", group.first_line).into());
        }
        if !group.first[2].starts_with(&year_prefix) {
            return Err(format!(
                "row {}: voucher date {} does not match exercise year {year}",
                group.first_line, group.first[2]
            )
            .into());
        }
    }
    Ok(())
}

fn normalize_optional_date(
    value: &str,
    row: usize,
    column: usize,
) -> Result<String, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if super::valid_date(value) {
        return Ok(value.to_owned());
    }
    let parts = value.split('/').collect::<Vec<_>>();
    if parts.len() == 3 && parts[0].len() == 2 && parts[1].len() == 2 && parts[2].len() == 4 {
        let date = format!("{}-{}-{}", parts[2], parts[1], parts[0]);
        if super::valid_date(&date) {
            return Ok(date);
        }
    }
    Err(format!("row {row}: invalid {} date", INPUT_HEADERS[column]).into())
}

fn validate_group(group: &Group, numbering: Numbering) -> Result<(), Box<dyn Error>> {
    let row = &group.first;
    subdiarios::validar_codigo_importacion(&group.source_subjournal)
        .map_err(|error| format!("row {}: {error}", group.first_line))?;
    if numbering == Numbering::Preserve && group.source_voucher == "AUTO" {
        return Err(format!(
            "row {}: AUTO requires automatic numbering mode",
            group.first_line
        )
        .into());
    }
    if row[2].is_empty() || !super::valid_date(&row[2]) {
        return Err(format!("row {}: voucher date is required", group.first_line).into());
    }
    if numbering == Numbering::Preserve {
        validate_preserved_voucher_number(group)?;
    }
    if MonedaAsiento::from_code(&row[3]).is_none() {
        return Err(format!("row {}: currency must be MN or US", group.first_line).into());
    }
    if row[4].is_empty() || row[4].chars().count() > 40 {
        return Err(format!(
            "row {}: voucher description is required and limited to 40 characters",
            group.first_line
        )
        .into());
    }
    if !matches!(row[6].as_str(), "M" | "V" | "C" | "F") {
        return Err(format!(
            "row {}: conversion kind must be M, V, C, or F",
            group.first_line
        )
        .into());
    }
    if !matches!(row[7].as_str(), "S" | "N") {
        return Err(format!("row {}: conversion flag must be S or N", group.first_line).into());
    }
    if row[6] == "F" && row[8].is_empty() {
        return Err(format!(
            "row {}: F conversion requires a conversion date",
            group.first_line
        )
        .into());
    }
    if row[7] == "S" && row[6] == "F" && !matches!(row[37].as_str(), "buy" | "sell") {
        return Err(format!(
            "row {}: F conversion requires conversion_rate_selection=buy|sell",
            group.first_line
        )
        .into());
    }
    if row[7] == "S" && row[6] == "C" && row[5].is_empty() {
        return Err(format!(
            "row {}: C conversion requires custom_rate",
            group.first_line
        )
        .into());
    }
    if row[7] == "S" && row[6] == "C" {
        tipo_cambio::custom_rate_units(&row[5])
            .map_err(|error| format!("row {}: invalid custom_rate: {error}", group.first_line))?;
    }
    for (index, detail) in group.rows.iter().enumerate() {
        let line = group.row_lines[index];
        if detail[9].is_empty() || LadoAsiento::from_journal_code(&detail[12]).is_none() {
            return Err(format!("row {line}: account and D/H side are required",).into());
        }
        for (field, column, max) in [
            ("annex", 10, 18),
            ("cost_center", 11, 6),
            ("document_type", 16, 2),
            ("document_number", 17, 20),
            ("area", 20, 3),
            ("memo", 21, 30),
            ("reference_annex", 22, 18),
            ("payment_method", 23, 3),
            ("document_reference_2_type", 24, 2),
            ("document_reference_2_number", 25, 20),
        ] {
            if detail[column].chars().count() > max {
                return Err(format!("row {line}: {field} exceeds {max} characters").into());
            }
        }
        parse_nonnegative_amount(&detail[13], "original_amount", line, false)?;
        parse_nonnegative_amount(&detail[14], "us_amount", line, false)?;
        parse_nonnegative_amount(&detail[15], "mn_amount", line, false)?;
        if group.first[7] == "S" && detail[13].is_empty() {
            return Err(
                format!("row {line}: original_amount is required for converted vouchers").into(),
            );
        }
        if group.first[7] == "S" && (!detail[14].is_empty() || !detail[15].is_empty()) {
            return Err(format!(
                "row {line}: leave us_amount and mn_amount blank when conversion_flag is S"
            )
            .into());
        }
        if group.first[7] == "N" && detail[14].is_empty() && detail[15].is_empty() {
            return Err(format!("row {line}: enter at least one of us_amount or mn_amount").into());
        }
        for (index, name) in [
            (28, "document_reference_2_base"),
            (29, "document_reference_2_igv"),
            (35, "tax_base_usd"),
            (36, "tax_base_mn"),
            (38, "igv_without_credit"),
        ] {
            parse_nonnegative_amount(&detail[index], name, line, false)?;
        }
        let rate = optional_amount(&detail[34])?;
        if !(0..=99_999).contains(&rate) {
            return Err(format!("row {line}: tax_rate exceeds 999.99").into());
        }
        validate_igv_rate(&detail[39], line)?;
    }
    Ok(())
}

fn validate_igv_rate(value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        return Ok(());
    }
    let rate = tipo_cambio::rate_units(value)
        .map_err(|error| format!("row {row}: invalid igv_rate: {error}"))?;
    let scale = tipo_cambio::RATE_SCALE;
    if ![0, 10 * scale, 105 * scale / 10, 18 * scale].contains(&rate) {
        return Err(format!("row {row}: igv_rate must be 0, 10, 10.5, or 18").into());
    }
    Ok(())
}

fn validate_preserved_voucher_number(group: &Group) -> Result<(), Box<dyn Error>> {
    let number = group.source_voucher.as_str();
    if number.len() != 6 {
        return Err(format!(
            "row {}: preserved voucher number must have six characters",
            group.first_line
        )
        .into());
    }
    if !number
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    {
        return Err(format!(
            "row {}: preserved voucher number must use uppercase letters or digits",
            group.first_line
        )
        .into());
    }
    if &number[..2] != &group.first[2][5..7] {
        return Err(format!(
            "row {}: voucher number month must match the voucher date month",
            group.first_line
        )
        .into());
    }
    Ok(())
}

fn parse_nonnegative_amount(
    value: &str,
    label: &str,
    row: usize,
    required: bool,
) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        if required {
            return Err(format!("row {row}: {label} is required").into());
        }
        return Ok(0);
    }
    let amount = cents(value).map_err(|error| format!("row {row}: invalid {label}: {error}"))?;
    if amount < 0 || amount > MAX_AMOUNT_CENTS {
        return Err(format!("row {row}: {label} must be between 0 and 99999999999.99").into());
    }
    Ok(amount)
}

fn optional_amount(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        Ok(0)
    } else {
        Ok(cents(value)?)
    }
}

fn render_group(
    group: &Group,
    journal_data: &[u8],
    numbering: Numbering,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    if journal_headers.iter().any(|header| {
        matches!(
            header,
            "voucher_description"
                | "voucher_conversion"
                | "voucher_conversion_type"
                | "voucher_exchange_rate"
                | "voucher_exchange_date"
                | "voucher_rate_selection"
                | "voucher_source_currency"
        )
    }) {
        return Err("journal uses a reserved voucher metadata column".into());
    }
    let mut headers = if group.first[7] == "S" {
        vec!["date", "subjournal", "voucher", "amount"]
    } else {
        vec!["date", "subjournal", "voucher", "mn_amount", "us_amount"]
    };
    for header in &journal_headers {
        if !matches!(
            header,
            "date" | "subjournal" | "voucher" | "currency" | "amount"
        ) {
            headers.push(header);
        }
    }
    headers.push("voucher_description");
    if group.first[7] == "N" {
        headers.extend(["voucher_conversion", "voucher_source_currency"]);
    }
    if headers.iter().any(|header| {
        header.starts_with("voucher_")
            && !matches!(
                *header,
                "voucher_description" | "voucher_conversion" | "voucher_source_currency"
            )
    }) {
        return Err("journal has a reserved voucher metadata column".into());
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for row in &group.rows {
        let mut output = Vec::with_capacity(headers.len());
        for header in &headers {
            let value = match *header {
                "date" => row[2].as_str(),
                "subjournal" => row[0].as_str(),
                "voucher" => {
                    if numbering == Numbering::Generate {
                        "AUTO"
                    } else {
                        row[1].as_str()
                    }
                }
                "amount" => row[13].as_str(),
                "mn_amount" => row[15].as_str(),
                "us_amount" => row[14].as_str(),
                "voucher_description" => group.first[4].as_str(),
                "voucher_conversion" => "N",
                "voucher_source_currency" => group.first[3].as_str(),
                _ => input_value(
                    row,
                    header,
                    group.dfeccom2_column,
                    group.dfecdoc2_column,
                    group.dfecven2_column,
                )
                .unwrap_or(""),
            };
            output.push(value.to_owned());
        }
        writer.write_record(output)?;
    }
    Ok(writer.into_inner()?)
}

fn input_value<'a>(
    row: &'a [String],
    header: &str,
    dfeccom2_column: Option<usize>,
    dfecdoc2_column: Option<usize>,
    dfecven2_column: Option<usize>,
) -> Option<&'a str> {
    if header == "original_amount" {
        return Some(&row[13]);
    }
    if header == "dfeccom2" {
        return dfeccom2_column.and_then(|column| row.get(column).map(String::as_str));
    }
    if header == "legacy_dfecdoc2" {
        return dfecdoc2_column.and_then(|column| row.get(column).map(String::as_str));
    }
    if header == "legacy_dfecven2" {
        return dfecven2_column.and_then(|column| row.get(column).map(String::as_str));
    }
    if let Some((_, index)) = EXTRA_FIELDS.iter().find(|(name, _)| *name == header) {
        return Some(&row[*index]);
    }
    OTHER_EXTRA_FIELDS
        .iter()
        .find(|(name, _)| *name == header)
        .and_then(|(_, index)| row.get(*index).map(String::as_str))
}

fn convert_group(
    group: &Group,
    raw: &[u8],
    rates: Option<&Path>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if group.first[7] == "N" {
        return Ok(raw.to_vec());
    }
    let kind = group.first[6].as_str();
    let conversion = match kind {
        "M" | "V" => conversion::TipoConversion::Diaria {
            tasas: rates.ok_or("M/V conversion requires a rate CSV")?,
            tipo: conversion::TipoConversionDiaria::from_code(kind)
                .ok_or("conversion_type must be M, V, F, or C")?,
        },
        "C" => conversion::TipoConversion::Especial {
            tasa: &group.first[5],
        },
        "F" => conversion::TipoConversion::Fecha {
            tasas: rates.ok_or("F conversion requires a rate CSV")?,
            fecha: &group.first[8],
            seleccion: conversion::SeleccionTasa::from_code(&group.first[37])
                .ok_or("F conversion needs a rate date and buy or sell selection")?,
        },
        _ => unreachable!("conversion kind was validated"),
    };
    conversion::convertir_bytes(raw, &group.first[3], conversion)
}

fn complete_bimonetary(journal: &[u8], detail: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal);
    let journal_headers = journal_reader.headers()?.clone();
    let mut detail_reader = csv::Reader::from_reader(detail);
    let detail_headers = detail_reader.headers()?.clone();
    let detail_columns = unique_columns(&detail_headers, "voucher")?;
    let mut expected = Vec::new();
    for header in &journal_headers {
        match header {
            "currency" => expected.extend(["mn_amount", "us_amount"]),
            "amount" => (),
            value => expected.push(value),
        }
    }
    let expected_set = expected
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    if detail_headers
        .iter()
        .any(|header| !expected_set.contains(header))
    {
        return Err("voucher CSV contains fields that are not in the journal schema".into());
    }
    for header in &expected {
        if !detail_columns.contains_key(*header) {
            return Err(format!("voucher is missing journal field {header}").into());
        }
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&expected)?;
    for row in detail_reader.records() {
        let row = row?;
        let mut output = csv::StringRecord::new();
        for header in &expected {
            output.push_field(&row[detail_columns[*header]]);
        }
        writer.write_record(&output)?;
    }
    Ok(writer.into_inner()?)
}

fn extend_journal(data: &[u8], metadata_headers: &[&str]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let mut headers = reader.headers()?.clone();
    let columns = unique_columns(&headers, "journal")?;
    for field in EXTENSION_FIELDS {
        if !columns.contains_key(field) {
            headers.push_field(field);
        }
    }
    for field in metadata_headers {
        if !columns.contains_key(*field) {
            headers.push_field(field);
        }
    }
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    for record in reader.records() {
        let mut record = record?;
        while record.len() < headers.len() {
            record.push_field("");
        }
        writer.write_record(&record)?;
    }
    Ok(writer.into_inner()?)
}

fn metadata_headers_for_headers(
    headers: &csv::StringRecord,
) -> Result<Vec<&'static str>, Box<dyn Error>> {
    let actual = headers.iter().skip(INPUT_HEADERS.len()).collect::<Vec<_>>();
    let ctmovi32_40 = combined_metadata(&[&CTMOVI32_METADATA_HEADERS, &CTMOVI40_METADATA_HEADERS]);
    let ctmovi32_40_detail_v1 = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_V1,
    ]);
    let ctmovi32_40_detail_v2 = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_V2,
    ]);
    let ctmovi32_40_detail_v2_te = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_V1,
    ]);
    let ctmovi32_40_detail = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS,
    ]);
    let ctmovi32_40_detail_te = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE,
    ]);
    let ctmovi32_40_detail_dates = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_DOCUMENT_DATES,
    ]);
    let ctmovi32_40_detail_te_dates = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_AND_DOCUMENT_DATES,
    ]);
    let ctmovi32_40_detail_te_currency = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY,
    ]);
    let ctmovi32_40_detail_te_currency_dates = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI40_METADATA_HEADERS,
        &CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY_AND_DOCUMENT_DATES,
    ]);
    let ctmovi32_54 = combined_metadata(&[
        &CTMOVI32_METADATA_HEADERS,
        &CTMOVI54_DETAIL_METADATA_HEADERS,
    ]);
    let layouts = [
        Vec::new(),
        CTMOVI32_METADATA_HEADERS.to_vec(),
        ctmovi32_40,
        ctmovi32_40_detail_v1,
        ctmovi32_40_detail_v2,
        ctmovi32_40_detail_v2_te,
        ctmovi32_40_detail,
        ctmovi32_40_detail_te,
        ctmovi32_40_detail_dates,
        ctmovi32_40_detail_te_dates,
        ctmovi32_40_detail_te_currency,
        ctmovi32_40_detail_te_currency_dates,
        ctmovi32_54,
    ];
    layouts
        .into_iter()
        .find(|expected| expected == &actual)
        .ok_or_else(|| {
            "voucher-import metadata columns must match a supported CTMOVI32, CTMOVI40, or CTMOVI54 layout"
                .into()
        })
}

fn combined_metadata(sections: &[&[&'static str]]) -> Vec<&'static str> {
    sections
        .iter()
        .flat_map(|section| section.iter().copied())
        .collect()
}

fn detail_metadata_len(metadata_headers: &[&str]) -> usize {
    if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_AND_DOCUMENT_DATES) {
        CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_AND_DOCUMENT_DATES.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_WITH_DOCUMENT_DATES) {
        CTMOVI40_DETAIL_METADATA_HEADERS_WITH_DOCUMENT_DATES.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE) {
        CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS) {
        CTMOVI40_DETAIL_METADATA_HEADERS.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_V1) {
        CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_V1.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_V2) {
        CTMOVI40_DETAIL_METADATA_HEADERS_V2.len()
    } else if metadata_headers.ends_with(&CTMOVI40_DETAIL_METADATA_HEADERS_V1) {
        CTMOVI40_DETAIL_METADATA_HEADERS_V1.len()
    } else if metadata_headers.ends_with(&CTMOVI54_DETAIL_METADATA_HEADERS) {
        CTMOVI54_DETAIL_METADATA_HEADERS.len()
    } else {
        0
    }
}

fn write_summary(assignments: &[Assignment], out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record([
        "source_subjournal",
        "source_voucher",
        "subjournal",
        "voucher",
        "detail_lines",
    ])?;
    for assignment in assignments {
        writer.write_record([
            assignment.source_subjournal.as_str(),
            assignment.source_voucher.as_str(),
            assignment.subjournal.as_str(),
            assignment.voucher.as_str(),
            &assignment.lines.to_string(),
        ])?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}
