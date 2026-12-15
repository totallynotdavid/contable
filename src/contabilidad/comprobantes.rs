use crate::{
    contabilidad::{periodos, plan_de_cuentas},
    movements,
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub mod bimoneda;
pub mod carga_csv;
pub mod conversion;
pub(crate) mod ctdocf;
mod detalle;
pub mod faltantes;
pub mod relacion;
pub mod reporte;
pub mod transferencia_csv;

#[derive(Clone)]
struct EstadoComprobante {
    date: String,
    status: String,
    hash: String,
}

#[derive(Default)]
struct VoucherMetadata {
    description: Option<String>,
    conversion: Option<String>,
    conversion_type: Option<String>,
    exchange_rate: Option<String>,
    exchange_date: Option<String>,
    rate_selection: Option<String>,
    source_currency: Option<String>,
}

const DETAIL_CONVERSION_COLUMNS: [&str; 4] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "exchange_rate",
];
pub(crate) const AUTOMATIC_ORIGIN_COLUMN: &str = "automatic_origin";
pub(crate) const FIXED_DESTINATION_ORIGIN: &str = "fixed_destination";
pub(crate) const AUTOMATIC_SOURCE_ACCOUNT_COLUMN: &str = "automatic_source_account";
pub(crate) const COST_CENTER_TRANSFER_ORIGIN: &str = "cost_center_transfer";
pub(crate) const AUTOMATIC_SEQUENCE_START: u64 = 8000;
const AUTOMATIC_SEQUENCE_END: u64 = 9999;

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

struct PaymentProgramData {
    settings: Vec<u8>,
    methods: Vec<u8>,
    table: String,
    module: String,
    program: String,
}

pub fn run(
    journal: &Path,
    accounts: &Path,
    totals: bool,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<bool, Box<dyn Error>> {
    let accounts = fs::read(accounts)?;
    let journal = fs::read(journal)?;
    let cost_centers = cost_centers.map(fs::read).transpose()?;
    let annexes = annexes.map(fs::read).transpose()?;
    let document_types = document_types.map(fs::read).transpose()?;
    let legacy_accounts = translate_accounts(&accounts)?;
    let legacy_journal = translate_journal(&journal)?;
    validate_account_types_with_references(
        &accounts,
        &journal,
        cost_centers.as_deref(),
        annexes.as_deref(),
        document_types.as_deref(),
    )?;
    if totals {
        movements::summarize_bytes(&legacy_journal, &legacy_accounts, out)?;
        Ok(true)
    } else {
        vouchers::check_bytes(&legacy_journal, &legacy_accounts, out)
    }
}

pub(crate) fn validate_account_types_with_cost_centers(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(accounts, journal, EntrySource::Existing, cost_centers)
}

pub(crate) fn validate_account_types_with_references(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_types_with_cost_centers(accounts, journal, cost_centers)?;
    detalle::validar(accounts, journal, annexes, document_types)
}

pub(crate) fn validate_payment_method_value(
    account: &str,
    required: bool,
    payment_method: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    if !required {
        if payment_method.is_some_and(|method| !method.is_empty()) {
            return Err(format!("account {account} is not configured for payment_method").into());
        }
        return Ok(());
    }

    let payment_method = payment_method
        .filter(|method| !method.is_empty())
        .ok_or_else(|| format!("account {account} requires payment_method"))?;
    if payment_method.len() > 8
        || payment_method.trim() != payment_method
        || payment_method.chars().any(char::is_control)
    {
        return Err(format!("invalid payment_method code for account {account}").into());
    }
    Ok(())
}

fn validate_finalization_entries(
    accounts: &[u8],
    journal: &[u8],
    cost_centers: Option<&[u8]>,
    annexes: Option<&[u8]>,
    document_types: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(accounts, journal, EntrySource::Finalization, cost_centers)?;
    detalle::validar(accounts, journal, annexes, document_types)
}

fn validate_manual_entries(
    accounts: &[u8],
    voucher: &[u8],
    cost_centers: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    validate_account_entries(accounts, voucher, EntrySource::Manual, cost_centers)
}

#[derive(Clone, Copy)]
enum EntrySource {
    Existing,
    Manual,
    Finalization,
}

fn validate_account_entries(
    accounts: &[u8],
    journal: &[u8],
    source: EntrySource,
    cost_center_data: Option<&[u8]>,
) -> Result<(), Box<dyn Error>> {
    let accounts_by_code = super::plan_de_cuentas::load_account_settings(accounts)?;
    let cost_centers = cost_center_data
        .map(super::centros_costo::load_centers)
        .transpose()?;
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let cost_center = headers.iter().position(|name| name == "cost_center");
    let area = headers.iter().position(|name| name == "area");
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    for (i, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, i + 2)? {
            continue;
        }
        let code = &row[account];
        let settings = accounts_by_code.get(code);
        match settings.map(|account| account.kind.as_str()) {
            Some("A" | "P" | "G" | "V" | "O" | "M") => (),
            Some("X") => {
                return Err(
                    format!("row {}: title account {code} cannot receive entries", i + 2).into(),
                );
            }
            Some(_) => {
                return Err(
                    format!("row {}: missing or invalid account type for {code}", i + 2).into(),
                );
            }
            None => return Err(format!("row {}: unknown account {code}", i + 2).into()),
        }
        let settings = settings.unwrap();
        if matches!(source, EntrySource::Manual | EntrySource::Finalization)
            && settings.status == "A"
        {
            return Err(format!("row {}: account {code} is annulled", i + 2).into());
        }
        let center = cost_center.map(|index| &row[index]).unwrap_or("");
        if settings.requires_cost_center && center.is_empty() {
            return Err(format!("row {}: account {code} requires a cost center", i + 2).into());
        }
        let area_code = area.map(|index| &row[index]).unwrap_or("");
        if settings.requires_area == "S" && area_code.is_empty() {
            return Err(format!("row {}: account {code} requires an area", i + 2).into());
        }
        if !center.is_empty() {
            if !settings.requires_cost_center {
                return Err(format!(
                    "row {}: account {code} is not configured for cost centers",
                    i + 2
                )
                .into());
            }
            let centers = cost_centers
                .as_ref()
                .ok_or("cost center CSV is required for journal entries with cost centers")?;
            if !centers.contains_key(center) {
                return Err(format!("row {}: unknown cost center {center}", i + 2).into());
            }
        }
        if matches!(source, EntrySource::Manual) && settings.registration_mode == "A" {
            return Err(format!("row {}: account {code} is automatic", i + 2).into());
        }
    }
    Ok(())
}

pub(crate) fn translate_accounts(data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut out = csv::Writer::from_writer(Vec::new());
    out.write_record(["_deleted", "PCUENTA"])?;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(column) = is_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err("account code and name are required".into());
        }
        out.write_record(["false", &row[code]])?;
    }
    Ok(out.into_inner()?)
}

pub(crate) fn translate_journal(data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let cols: Vec<usize> = [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ]
    .iter()
    .map(|name| column(&headers, name))
    .collect::<Result<_, _>>()?;
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let area = headers.iter().position(|name| name == "area");
    let mut out = csv::Writer::from_writer(Vec::new());
    out.write_record([
        "_deleted", "DSUBDIA", "DCOMPRO", "DCODMON", "DCUENTA", "DDH", "DIMPORT", "DAREA",
    ])?;
    let mut dates = HashMap::new();
    for (i, row) in reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, i + 2)? {
            continue;
        }
        let date = &row[cols[0]];
        if !valid_date(date) {
            return Err(format!("row {}: invalid date", i + 2).into());
        }
        let key = (&row[cols[1]], &row[cols[2]]);
        if dates
            .insert((key.0.to_owned(), key.1.to_owned()), date.to_owned())
            .is_some_and(|old| old != date)
        {
            return Err(format!("row {}: voucher has different dates", i + 2).into());
        }
        out.write_record([
            "false",
            &row[cols[1]],
            &row[cols[2]],
            &row[cols[3]],
            &row[cols[4]],
            &row[cols[5]],
            &row[cols[6]],
            area.map(|index| &row[index]).unwrap_or(""),
        ])?;
    }
    Ok(out.into_inner()?)
}

pub(crate) fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year = value[0..4].parse::<u32>().unwrap();
    let month = value[5..7].parse::<u32>().unwrap();
    let day = value[8..10].parse::<u32>().unwrap();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days
}

pub(crate) fn date_parts(value: &str) -> Result<(u16, u8), Box<dyn Error>> {
    let value = value.trim();
    let date = value.get(..10).ok_or("invalid CFECCOM2 date")?;
    let (year, month, day) = if date.as_bytes().get(4) == Some(&b'-') {
        let mut parts = date.split('-');
        let year = parts
            .next()
            .ok_or("invalid CFECCOM2 date")?
            .parse::<u16>()?;
        let month = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let day = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        (year, month, day)
    } else {
        let mut parts = date.split('/');
        let day = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let month = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let year = parts
            .next()
            .ok_or("invalid CFECCOM2 date")?
            .parse::<u16>()?;
        (year, month, day)
    };
    if !valid_date(&format!("{year:04}-{month:02}-{day:02}")) {
        return Err("invalid CFECCOM2 date".into());
    }
    Ok((year, month))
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
        payment_program,
        false,
        out,
    )
}

pub(super) fn registrar_cierre(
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
        None,
        true,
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
    payment_program: Option<PaymentProgramContext>,
    permitir_asiento_cierre: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let (metadata, voucher_template) = split_voucher_metadata(&journal_data, &fs::read(voucher)?)?;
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
        payment_program_data,
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre,
        },
    )?;
    let (updated_states, subjournal, voucher_number) =
        agregar_estado_pendiente(&state_data, &voucher_data, &metadata)?;
    let mut inputs: Vec<_> = [periods, states, journal, voucher, accounts, subjournals]
        .into_iter()
        .chain(cost_centers)
        .chain(annexes)
        .chain(document_types)
        .collect();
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
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let voucher_template = fs::read(voucher)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let numbering_data = super::numeracion_comprobantes::read_or_empty(numbering)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let payment_program_data = payment_program
        .as_ref()
        .map(PaymentProgramContext::load)
        .transpose()?;
    let (metadata, voucher_template) = split_voucher_metadata(&journal_data, &voucher_template)?;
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
        payment_program_data,
        Operacion::Agregar {
            periods,
            permitir_asiento_cierre: false,
        },
    )?;
    let (updated_states, subjournal, voucher_number) =
        agregar_estado_pendiente(&state_data, &numbered_voucher, &metadata)?;
    let mut inputs: Vec<_> = [
        periods,
        states,
        journal,
        voucher,
        accounts,
        numbering,
        subjournals,
    ]
    .into_iter()
    .chain(cost_centers)
    .chain(annexes)
    .chain(document_types)
    .collect();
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

fn split_voucher_metadata(
    journal_data: &[u8],
    voucher_data: &[u8],
) -> Result<(VoucherMetadata, Vec<u8>), Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let description_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_description");
    let conversion_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_conversion");
    let conversion_type_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_conversion_type");
    let exchange_rate_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_exchange_rate");
    let exchange_date_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_exchange_date");
    let rate_selection_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_rate_selection");
    let source_currency_column = voucher_headers
        .iter()
        .position(|header| header == "voucher_source_currency");
    let metadata_columns = [
        description_column,
        conversion_column,
        conversion_type_column,
        exchange_rate_column,
        exchange_date_column,
        rate_selection_column,
        source_currency_column,
    ];
    if metadata_columns.iter().all(Option::is_none) {
        return Ok((VoucherMetadata::default(), voucher_data.to_vec()));
    }
    unique_columns(&voucher_headers, "voucher")?;
    for (column, name) in [
        (description_column, "voucher_description"),
        (conversion_column, "voucher_conversion"),
        (conversion_type_column, "voucher_conversion_type"),
        (exchange_rate_column, "voucher_exchange_rate"),
        (exchange_date_column, "voucher_exchange_date"),
        (rate_selection_column, "voucher_rate_selection"),
        (source_currency_column, "voucher_source_currency"),
    ] {
        if column.is_some() && journal_headers.iter().any(|header| header == name) {
            return Err(format!("{name} is reserved for voucher header metadata").into());
        }
    }

    let mut metadata = VoucherMetadata::default();
    let mut voucher_date = None;
    let mut rows = Vec::new();
    for (index, row) in voucher_reader.records().enumerate() {
        let row = row?;
        if row.len() != voucher_headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        if let Some(column) = description_column {
            let value = row[column].to_owned();
            if value.chars().count() > 40 {
                return Err(format!(
                    "row {}: voucher description must contain at most 40 characters",
                    index + 2
                )
                .into());
            }
            capture_header_value(
                &mut metadata.description,
                &row,
                column,
                "voucher description",
                index + 2,
            )?;
        }
        if let Some(column) = conversion_column {
            let value = match &row[column] {
                "" | "N" => "N".to_owned(),
                "S" => "S".to_owned(),
                _ => {
                    return Err(
                        format!("row {}: voucher_conversion must be S or N", index + 2).into(),
                    );
                }
            };
            if metadata
                .conversion
                .as_ref()
                .is_some_and(|first| first != &value)
            {
                return Err(format!(
                    "row {}: voucher conversion must be identical on every row",
                    index + 2
                )
                .into());
            }
            metadata.conversion = Some(value);
        }
        let date_column = voucher_headers.iter().position(|header| header == "date");
        if let Some(date_column) = date_column {
            let value = row[date_column].to_owned();
            if voucher_date.as_ref().is_some_and(|first| first != &value) {
                return Err(
                    format!("row {}: input must contain one dated voucher", index + 2).into(),
                );
            }
            voucher_date = Some(value);
        }
        for (column, target, name) in [
            (
                conversion_type_column,
                &mut metadata.conversion_type,
                "conversion type",
            ),
            (
                exchange_rate_column,
                &mut metadata.exchange_rate,
                "exchange rate",
            ),
            (
                exchange_date_column,
                &mut metadata.exchange_date,
                "exchange date",
            ),
            (
                rate_selection_column,
                &mut metadata.rate_selection,
                "rate selection",
            ),
        ] {
            if let Some(column) = column {
                capture_header_value(target, &row, column, name, index + 2)?;
            }
        }
        if let Some(column) = source_currency_column {
            capture_header_value(
                &mut metadata.source_currency,
                &row,
                column,
                "source currency",
                index + 2,
            )?;
        }
        rows.push(row);
    }

    metadata.conversion_type = nonempty(metadata.conversion_type);
    metadata.exchange_rate = nonempty(metadata.exchange_rate);
    metadata.exchange_date = nonempty(metadata.exchange_date);
    metadata.rate_selection = nonempty(metadata.rate_selection);
    metadata.source_currency = nonempty(metadata.source_currency);
    if metadata
        .source_currency
        .as_deref()
        .is_some_and(|value| !matches!(value, "MN" | "US"))
    {
        return Err("voucher_source_currency must be MN or US".into());
    }
    if metadata.conversion_type.is_some()
        || metadata.exchange_rate.is_some()
        || metadata.exchange_date.is_some()
        || metadata.rate_selection.is_some()
    {
        validate_conversion_metadata(
            &mut metadata,
            voucher_date.as_deref().ok_or("voucher is missing date")?,
        )?;
    }

    let mut writer = csv::Writer::from_writer(Vec::new());
    let mut headers = csv::StringRecord::new();
    for (index, header) in voucher_headers.iter().enumerate() {
        if !metadata_columns.contains(&Some(index)) {
            headers.push_field(header);
        }
    }
    writer.write_record(&headers)?;
    for row in rows {
        let mut detail = csv::StringRecord::new();
        for (index, value) in row.iter().enumerate() {
            if !metadata_columns.contains(&Some(index)) {
                detail.push_field(value);
            }
        }
        writer.write_record(&detail)?;
    }
    Ok((metadata, writer.into_inner()?))
}

fn prepare_detail_conversion_schema(
    journal_data: &[u8],
    voucher_data: &[u8],
    voucher_conversion: Option<&str>,
) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let voucher_columns = unique_columns(&voucher_headers, "voucher")?;
    let voucher_metadata = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter_map(|name| voucher_columns.get(*name).copied())
        .collect::<Vec<_>>();
    if !voucher_metadata.is_empty() && voucher_metadata.len() != DETAIL_CONVERSION_COLUMNS.len() {
        return Err("per-line conversion metadata requires conversion_type, rate_date, rate_selection, and exchange_rate".into());
    }

    if voucher_metadata.len() == DETAIL_CONVERSION_COLUMNS.len() {
        let rows = voucher_reader.records().collect::<Result<Vec<_>, _>>()?;
        validate_detail_conversion_metadata(&voucher_headers, &rows, voucher_conversion)?;
    }

    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_columns = unique_columns(&journal_headers, "journal")?;
    let columns = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter(|name| {
            voucher_metadata.len() == DETAIL_CONVERSION_COLUMNS.len()
                || journal_columns.contains_key(**name)
        })
        .copied()
        .collect::<Vec<_>>();
    let missing_journal = columns
        .iter()
        .filter(|name| !journal_columns.contains_key(**name))
        .copied()
        .collect::<Vec<_>>();
    let missing_voucher = columns
        .iter()
        .filter(|name| !voucher_columns.contains_key(**name))
        .copied()
        .collect::<Vec<_>>();

    Ok((
        append_csv_columns(journal_data, &journal_headers, &missing_journal, "journal")?,
        append_csv_columns(voucher_data, &voucher_headers, &missing_voucher, "voucher")?,
    ))
}

fn require_detail_conversion_metadata_for_modify(
    journal_data: &[u8],
    voucher_data: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut journal_reader = csv::Reader::from_reader(journal_data);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_columns = unique_columns(&journal_headers, "journal")?;
    let detail_columns = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter_map(|name| journal_columns.get(*name).copied())
        .collect::<Vec<_>>();
    if detail_columns.is_empty() {
        return Ok(());
    }

    let mut voucher_reader = csv::Reader::from_reader(voucher_data);
    let voucher_headers = voucher_reader.headers()?.clone();
    let voucher_columns = unique_columns(&voucher_headers, "voucher")?;
    let present_count = DETAIL_CONVERSION_COLUMNS
        .iter()
        .filter(|name| voucher_columns.contains_key(**name))
        .count();
    if present_count == DETAIL_CONVERSION_COLUMNS.len() {
        return Ok(());
    }
    if present_count != 0 {
        return Err("per-line conversion metadata requires conversion_type, rate_date, rate_selection, and exchange_rate".into());
    }

    let voucher_subjournal = column(&voucher_headers, "subjournal")?;
    let voucher_number = column(&voucher_headers, "voucher")?;
    let first = voucher_reader
        .records()
        .next()
        .ok_or("voucher has no lines")??;
    let key = (&first[voucher_subjournal], &first[voucher_number]);
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if row.len() != journal_headers.len() {
            return Err(format!("journal row {}: wrong number of columns", index + 2).into());
        }
        if (&row[journal_subjournal], &row[journal_voucher]) == key
            && detail_columns.iter().any(|column| !row[*column].is_empty())
        {
            return Err("modified voucher must include its per-line conversion metadata".into());
        }
    }
    Ok(())
}

fn validate_detail_conversion_metadata(
    headers: &csv::StringRecord,
    rows: &[csv::StringRecord],
    voucher_conversion: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let conversion_type = column(headers, "conversion_type")?;
    let rate_date = column(headers, "rate_date")?;
    let rate_selection = column(headers, "rate_selection")?;
    let exchange_rate = column(headers, "exchange_rate")?;
    for (index, row) in rows.iter().enumerate() {
        if row.len() != headers.len() {
            return Err(format!("row {}: wrong number of columns", index + 2).into());
        }
        let kind = &row[conversion_type];
        let rate_date_value = &row[rate_date];
        let selection = &row[rate_selection];
        let rate = &row[exchange_rate];
        match kind {
            "" if [rate_date_value, selection, rate]
                .iter()
                .all(|value| value.is_empty()) => {}
            "M" | "V" => {
                let expected_selection = if kind == "M" { "buy" } else { "sell" };
                if !valid_date(rate_date_value) || selection != expected_selection {
                    return Err(format!(
                        "row {}: M/V detail conversion requires a valid rate date and matching rate selection",
                        index + 2
                    )
                    .into());
                }
                super::tipo_cambio::rate_units(rate)?;
            }
            "F" => {
                if !valid_date(rate_date_value) || !matches!(selection, "buy" | "sell") {
                    return Err(format!(
                        "row {}: F detail conversion requires a valid rate date and buy/sell selection",
                        index + 2
                    )
                    .into());
                }
                super::tipo_cambio::rate_units(rate)?;
            }
            "C" => {
                if !rate_date_value.is_empty() || selection != "custom" {
                    return Err(format!(
                        "row {}: C detail conversion requires a custom rate without a lookup date",
                        index + 2
                    )
                    .into());
                }
                super::tipo_cambio::rate_units(rate)?;
            }
            "" => {
                return Err(
                    format!("row {}: rate fields require a conversion type", index + 2).into(),
                );
            }
            _ => {
                return Err(format!(
                    "row {}: conversion type must be M, V, C, F, or blank",
                    index + 2
                )
                .into());
            }
        }
    }
    if rows.iter().any(|row| !row[conversion_type].is_empty())
        && voucher_conversion.is_some_and(|value| value != "S")
    {
        return Err("per-line conversion requires voucher_conversion=S".into());
    }
    Ok(())
}

pub(crate) fn append_csv_columns(
    data: &[u8],
    headers: &csv::StringRecord,
    columns: &[&str],
    label: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    if columns.is_empty() {
        return Ok(data.to_vec());
    }
    let mut reader = csv::Reader::from_reader(data);
    let mut writer = csv::Writer::from_writer(Vec::new());
    let mut output_headers = headers.clone();
    for name in columns {
        output_headers.push_field(name);
    }
    writer.write_record(&output_headers)?;
    for (index, row) in reader.records().enumerate() {
        let mut row = row?;
        if row.len() != headers.len() {
            return Err(format!("{label} row {}: wrong number of columns", index + 2).into());
        }
        for _ in columns {
            row.push_field("");
        }
        writer.write_record(&row)?;
    }
    Ok(writer.into_inner()?)
}

fn capture_header_value(
    first: &mut Option<String>,
    row: &csv::StringRecord,
    column: usize,
    name: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    let value = row[column].to_owned();
    if first.as_ref().is_some_and(|initial| initial != &value) {
        return Err(
            format!("row {row_number}: voucher {name} must be identical on every row").into(),
        );
    }
    *first = Some(value);
    Ok(())
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.is_empty())
}

fn validate_conversion_metadata(
    metadata: &mut VoucherMetadata,
    voucher_date: &str,
) -> Result<(), Box<dyn Error>> {
    let kind = metadata
        .conversion_type
        .as_deref()
        .ok_or("conversion rate fields require voucher_conversion_type")?;
    let rate = metadata
        .exchange_rate
        .as_deref()
        .ok_or("voucher conversion type requires voucher_exchange_rate")?;
    super::tipo_cambio::rate_units(rate)?;
    let date = metadata.exchange_date.as_deref().unwrap_or("");
    let selection = metadata.rate_selection.as_deref().unwrap_or("");
    match kind {
        "M" | "V" => {
            let expected_selection = if kind == "M" { "buy" } else { "sell" };
            if date != voucher_date || selection != expected_selection {
                return Err(
                    "M/V conversion metadata must use the voucher date and matching rate selection"
                        .into(),
                );
            }
        }
        "F" => {
            if !valid_date(date) || !matches!(selection, "buy" | "sell") {
                return Err(
                    "F conversion metadata requires a valid exchange date and buy/sell selection"
                        .into(),
                );
            }
        }
        "C" => {
            if !date.is_empty() || selection != "custom" {
                return Err(
                    "C conversion metadata uses a custom rate without a lookup date".into(),
                );
            }
        }
        _ => return Err("voucher_conversion_type must be M, V, F, or C".into()),
    }
    if metadata
        .conversion
        .as_deref()
        .is_some_and(|value| value != "S")
    {
        return Err("voucher conversion type requires voucher_conversion=S".into());
    }
    metadata.conversion = Some("S".to_owned());
    Ok(())
}

fn agregar_estado_pendiente(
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
        if key.0.is_empty()
            || key.1.is_empty()
            || !valid_date(&row[state_date])
            || !matches!(state, "P" | "F")
            || (state == "P" && !finalized_hash.is_empty())
            || (state == "F" && finalized_hash.is_empty())
        {
            return Err("invalid voucher status row".into());
        }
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
    payment_program: Option<PaymentProgramContext>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal_data = fs::read(journal)?;
    let voucher_template = fs::read(voucher)?;
    let account_data = fs::read(accounts)?;
    let subjournal_data = fs::read(subjournals)?;
    let numbering_data = super::numeracion_comprobantes::read_or_empty(numbering)?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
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

enum Operacion<'a> {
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
        payment_program_data,
        operation,
    )
}

fn normalize_voucher(journal_data: &[u8], voucher_data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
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
        if mn_value == 0 && us_value == 0 {
            return Err(format!(
                "row {}: at least one currency amount is required",
                index + 2
            )
            .into());
        }
        for (currency_value, amount_value) in [("MN", mn_value), ("US", us_value)] {
            if amount_value == 0 {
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

fn optional_cents(value: &str) -> Result<i128, &'static str> {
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
    let account_column = column(headers, "account")?;
    let side_column = column(headers, "side")?;
    let currency_column = column(headers, "currency")?;
    let amount_column = column(headers, "amount")?;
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
        if !matches!(source[currency_column].as_ref(), "MN" | "US") {
            return Err(format!("voucher row {} has an invalid currency", index + 2).into());
        }
        cents(&source[amount_column])?;
        let (debit_side, credit_side) = match source[side_column].as_ref() {
            "D" => ("D", "H"),
            "+" => ("+", "-"),
            "H" => ("H", "D"),
            "-" => ("-", "+"),
            _ => return Err(format!("voucher row {} has an invalid side", index + 2).into()),
        };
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

fn guardar_datos(
    journal_data: &[u8],
    voucher_data: &[u8],
    account_data: &[u8],
    subjournal_data: &[u8],
    cost_center_data: Option<&[u8]>,
    annex_data: Option<&[u8]>,
    document_type_data: Option<&[u8]>,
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
    super::subdiarios::validar_comprobante(subjournal_data, &source_voucher_data)?;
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
    periodos::validar_abierto(periods, &voucher_date[..7])?;
    if replace {
        validate_edit_status(
            states.ok_or("status CSV required to modify a voucher")?,
            key.0,
            key.1,
            &headers,
            &voucher_rows,
        )?;
    }
    validate_manual_entries(account_data, &source_voucher_data, cost_center_data)?;
    if let Some(context) = payment_program {
        super::tipos_pago_programa::validar_comprobante(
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
    validate_account_types_with_references(
        account_data,
        &merged,
        cost_center_data,
        annex_data,
        document_type_data,
    )?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }
    Ok(merged)
}

fn number_voucher(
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
    let (voucher_number, updated_numbering) = super::numeracion_comprobantes::next_number(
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

fn normalized_path(path: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if path.exists() {
        return Ok(fs::canonicalize(path)?);
    }
    let file_name = path.file_name().ok_or("output path must name a file")?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(fs::canonicalize(parent)?.join(file_name))
}

fn write_new_file(path: &Path, data: &[u8]) -> Result<(), Box<dyn Error>> {
    write_new_file_with(path, &[], |file| {
        file.write_all(data)?;
        Ok(())
    })
}

pub(crate) fn write_new_file_with(
    path: &Path,
    inputs: &[&Path],
    mut write: impl FnMut(&mut File) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut outputs = [(
        path,
        &mut write as &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
    )];
    write_new_files_with(&mut outputs, inputs)
}

pub(crate) fn write_new_files_with(
    outputs: &mut [(
        &Path,
        &mut dyn FnMut(&mut File) -> Result<(), Box<dyn Error>>,
    )],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    let mut normalized_outputs = Vec::new();
    for (path, _) in outputs.iter() {
        if path.exists() {
            return Err(format!("output file already exists: {}", path.display()).into());
        }
        let normalized = normalized_path(path)?;
        if normalized_outputs.contains(&normalized) {
            return Err("output files must be different".into());
        }
        normalized_outputs.push(normalized);
    }
    for input in inputs {
        if normalized_outputs.contains(&normalized_path(input)?) {
            return Err("outputs must be different from all input files".into());
        }
    }

    let mut written: Vec<&Path> = Vec::new();
    for (path, write) in outputs.iter_mut() {
        let path = *path;
        let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => file,
            Err(error) => {
                for path in written {
                    let _ = fs::remove_file(path);
                }
                return Err(error.into());
            }
        };
        let result = (|| {
            (*write)(&mut file)?;
            file.sync_all()?;
            Ok::<_, Box<dyn Error>>(())
        })();
        if let Err(error) = result {
            drop(file);
            let _ = fs::remove_file(path);
            for path in written {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        written.push(path);
    }
    Ok(())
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

pub(crate) fn write_new_files(
    outputs: &[(&Path, &[u8])],
    inputs: &[&Path],
) -> Result<(), Box<dyn Error>> {
    for (output, _) in outputs {
        if output.exists() {
            return Err(format!("output file already exists: {}", output.display()).into());
        }
    }

    let mut normalized_outputs = Vec::new();
    for (output, _) in outputs {
        let normalized = normalized_path(output)?;
        if normalized_outputs.contains(&normalized) {
            return Err("output files must be different".into());
        }
        normalized_outputs.push(normalized);
    }
    for input in inputs {
        let input_normalized = normalized_path(input)?;
        if normalized_outputs.contains(&input_normalized) {
            return Err("outputs must be different from all input files".into());
        }
    }

    let mut written = Vec::new();
    for (output, data) in outputs {
        if let Err(error) = write_new_file(output, data) {
            for path in written {
                let _ = fs::remove_file(path);
            }
            return Err(error);
        }
        written.push(*output);
    }
    Ok(())
}

fn validate_edit_status(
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
        if key.0.is_empty()
            || key.1.is_empty()
            || !matches!(&row[status], "P" | "F")
            || !valid_date(&row[status_date])
        {
            return Err("invalid voucher status row".into());
        }
        if !seen.insert(key.clone()) {
            return Err("duplicate voucher status".into());
        }
        if (key.0.as_str(), key.1.as_str()) == (subjournal, voucher) {
            selected = Some((
                row[status].to_owned(),
                row[hash].to_owned(),
                row[status_date].to_owned(),
            ));
        }
    }
    let (status, hash, status_date) = selected.ok_or("voucher status not found")?;
    if status != "P" {
        return Err("finalized voucher must be reopened before modification".into());
    }
    if !hash.is_empty() {
        return Err("pending voucher has a finalized hash".into());
    }
    let date = &voucher_rows[0][voucher_date];
    if !valid_date(date) || &status_date != date {
        return Err("voucher date must match its status date".into());
    }
    Ok(())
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
    if status_filter.is_some_and(|status| !matches!(status, "P" | "F")) {
        return Err("status filter must be pending (P) or finalized (F)".into());
    }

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
    let mut statuses = HashMap::new();
    let mut descriptions = HashMap::new();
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
        if key.0.is_empty() || key.1.is_empty() || !valid_date(&row[state_date]) {
            return Err("invalid voucher status row".into());
        }
        let status = row[state_status].to_owned();
        let hash = row[state_hash].to_owned();
        if !matches!(status.as_str(), "P" | "F")
            || (status == "P" && !hash.is_empty())
            || (status == "F" && hash.is_empty())
        {
            return Err("invalid voucher status row".into());
        }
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
        descriptions.insert(key, (description, conversion));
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
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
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
        if row[currency].is_empty() {
            return Err(format!("row {}: missing currency", index + 2).into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("row {}: {error}", index + 2))?;
        let totals = totals
            .entry((key.0.clone(), key.1.clone(), row[currency].to_owned()))
            .or_default();
        let total = match &row[side] {
            "D" | "+" => &mut totals.0,
            "H" | "-" => &mut totals.1,
            _ => return Err(format!("row {}: invalid debit/credit side", index + 2).into()),
        };
        *total = total.checked_add(value).ok_or("amount total overflow")?;
        voucher_rows.entry(key).or_default().push(row);
    }

    for (key, estado) in &selected {
        let rows = voucher_rows.get(key);
        if estado.status == "F" {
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
    ])?;
    for (key, estado) in ordered {
        let (description, conversion) = descriptions
            .get(key)
            .ok_or("missing voucher status metadata")?;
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
                description,
                conversion,
                &estado.status,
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
                description,
                conversion,
                &estado.status,
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn reporte_totales(
    states: &Path,
    journal: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let state_data = fs::read(states)?;
    let mut state_reader = csv::Reader::from_reader(state_data.as_slice());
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
        let status = row[state_status].to_owned();
        let hash = row[state_hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || !valid_date(&row[state_date])
            || !matches!(status.as_str(), "P" | "F")
            || (status == "P" && !hash.is_empty())
            || (status == "F" && hash.is_empty())
        {
            return Err("invalid voucher status row".into());
        }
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

    let journal_data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut voucher_rows: HashMap<(String, String), Vec<csv::StringRecord>> = HashMap::new();
    let mut lines_by_subjournal: BTreeMap<String, usize> = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if !valid_date(&row[date]) || row[subjournal].is_empty() || row[voucher].is_empty() {
            return Err(format!("row {}: invalid voucher detail", index + 2).into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let status = statuses
            .get(&key)
            .ok_or_else(|| format!("missing status for voucher {}/{}", key.0, key.1))?;
        if status.date != row[date] {
            return Err(format!("date mismatch for voucher {}/{}", key.0, key.1).into());
        }
        let count = lines_by_subjournal.entry(key.0.clone()).or_default();
        *count = count.checked_add(1).ok_or("journal line count overflow")?;
        voucher_rows.entry(key).or_default().push(row);
    }

    let mut totals: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for ((subjournal, voucher), status) in &statuses {
        let counts = totals.entry(subjournal.clone()).or_default();
        counts.0 = counts.0.checked_add(1).ok_or("voucher count overflow")?;
        if status.status == "F" {
            let rows = voucher_rows
                .get(&(subjournal.clone(), voucher.clone()))
                .ok_or_else(|| format!("missing details for voucher {subjournal}/{voucher}"))?;
            validar_comprobante_finalizado(&headers, rows, &status.hash)?;
        }
    }
    for (subjournal, counts) in &mut totals {
        counts.1 = lines_by_subjournal
            .get(subjournal)
            .copied()
            .unwrap_or_default();
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["subjournal", "voucher_count", "line_count"])?;
    for (subjournal, (vouchers, lines)) in totals {
        writer.write_record([subjournal, vouchers.to_string(), lines.to_string()])?;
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
    let mut selected_state = None;
    for row in state_reader.records() {
        let row = row?;
        let key = (
            row[state_subjournal].to_owned(),
            row[state_voucher].to_owned(),
        );
        let status = row[state_status].to_owned();
        let hash = row[state_hash].to_owned();
        if key.0.is_empty()
            || key.1.is_empty()
            || !valid_date(&row[state_date])
            || !matches!(status.as_str(), "P" | "F")
            || (status == "P" && !hash.is_empty())
            || (status == "F" && hash.is_empty())
        {
            return Err("invalid voucher status row".into());
        }
        if !states_seen.insert(key.clone()) {
            return Err("duplicate voucher status".into());
        }
        if (key.0.as_str(), key.1.as_str()) == (subjournal, voucher) {
            selected_state = Some((state_rows.len(), row[state_date].to_owned(), status, hash));
        }
        state_rows.push(row);
    }
    let (selected_index, selected_date, selected_status, selected_hash) =
        selected_state.ok_or("voucher status not found")?;
    periodos::validar_abierto(periods, &selected_date[..7])?;

    let journal_data = fs::read(journal)?;
    let mut journal_reader = csv::Reader::from_reader(journal_data.as_slice());
    let journal_headers = journal_reader.headers()?.clone();
    let journal_date = column(&journal_headers, "date")?;
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let mut removed_rows = Vec::new();
    let mut journal_output_data = csv::Writer::from_writer(Vec::new());
    journal_output_data.write_record(&journal_headers)?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if &row[journal_subjournal] == subjournal && &row[journal_voucher] == voucher {
            if !valid_date(&row[journal_date]) || row[journal_date] != selected_date {
                return Err(
                    format!("row {}: voucher date does not match its status", index + 2).into(),
                );
            }
            removed_rows.push(row);
        } else {
            journal_output_data.write_record(&row)?;
        }
    }

    if selected_status == "F" {
        validar_comprobante_finalizado(&journal_headers, &removed_rows, &selected_hash)?;
    }

    let mut states_output_data = csv::Writer::from_writer(Vec::new());
    states_output_data.write_record(&state_headers)?;
    for (index, row) in state_rows.iter().enumerate() {
        if index != selected_index {
            states_output_data.write_record(row)?;
        }
    }
    let journal_output_bytes = journal_output_data.into_inner()?;
    let states_output_bytes = states_output_data.into_inner()?;
    Ok((journal_output_bytes, states_output_bytes))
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
    let states_data = fs::read(states)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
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
        if key.0.is_empty() || key.1.is_empty() || !matches!(&row[status], "P" | "F") {
            return Err("invalid voucher status row".into());
        }
        if !keys.insert((key.0.to_owned(), key.1.to_owned())) {
            return Err("duplicate voucher status".into());
        }
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if key == (subjournal, voucher) {
            if &row[status] != "P" {
                return Err("voucher is not pending".into());
            }
            found = Some(rows.len());
            if !valid_date(&row[date]) {
                return Err("invalid voucher status date".into());
            }
            periodos::validar_abierto(periods, &row[date][..7])?;
            selected_date = Some(row[date].to_owned());
            fields[status] = "F".to_owned();
        }
        rows.push(fields);
    }
    let selected_index = found.ok_or("voucher status not found")?;
    let mut selected = csv::Writer::from_writer(Vec::new());
    let mut journal_reader = csv::Reader::from_reader(journal);
    let journal_headers = journal_reader.headers()?.clone();
    let journal_subjournal = column(&journal_headers, "subjournal")?;
    let journal_voucher = column(&journal_headers, "voucher")?;
    let deleted_column = journal_headers
        .iter()
        .position(|header| header == "_deleted");
    let mut selected_rows = 0;
    selected.write_record(&journal_headers)?;
    for (index, row) in journal_reader.records().enumerate() {
        let row = row?;
        if vouchers::journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if row.get(journal_subjournal) == Some(subjournal)
            && row.get(journal_voucher) == Some(voucher)
        {
            selected.write_record(&row)?;
            selected_rows += 1;
        }
    }
    if selected_rows == 0 {
        return Err("voucher not found".into());
    }
    let selected = selected.into_inner()?;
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
    validate_finalization_entries(accounts, &selected, cost_centers, annexes, document_types)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher cannot be finalized".into());
    }
    rows[selected_index][hash] = voucher_hash(&selected);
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

    let currency = column(headers, "currency")?;
    let side = column(headers, "side")?;
    let amount = column(headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        if vouchers::journal_row_is_deleted(row, deleted_column, index + 2)? {
            continue;
        }
        if row[currency].is_empty() {
            return Err("voucher detail has no currency".into());
        }
        let value = cents(&row[amount]).map_err(|error| format!("voucher detail: {error}"))?;
        let total = totals.entry(row[currency].to_owned()).or_default();
        let side_total = match &row[side] {
            "D" | "+" => &mut total.0,
            "H" | "-" => &mut total.1,
            _ => return Err("voucher detail has an invalid debit/credit side".into()),
        };
        *side_total = side_total
            .checked_add(value)
            .ok_or("amount total overflow")?;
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
        if key.0.is_empty() || key.1.is_empty() || !matches!(&row[status], "P" | "F") {
            return Err("invalid voucher status row".into());
        }
        if !keys.insert((key.0.to_owned(), key.1.to_owned())) {
            return Err("duplicate voucher status".into());
        }
        let mut fields: Vec<_> = row.iter().map(str::to_owned).collect();
        if key == (subjournal, voucher) {
            if &row[status] != "F" {
                return Err("voucher is not finalized".into());
            }
            if !valid_date(&row[date]) {
                return Err("invalid voucher status date".into());
            }
            periodos::validar_abierto(periods, &row[date][..7])?;
            found = true;
            fields[status] = "P".to_owned();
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
