use super::{
    comprobantes::{
        carga_csv::{self, Numbering, Outputs, Sources},
        ctdocf::{self, Reference},
        write_new_files,
    },
    plan_de_cuentas, tablas_generales,
};
use crate::contabilidad::importes::cents;
use csv::{ReaderBuilder, StringRecord, Trim, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{Date, format_description::parse_borrowed};

const HEADERS: [&str; 31] = [
    "SubDiario",
    "Comprobante",
    "Moneda",
    "Fecha de emisión de comprobante de pago",
    "Fecha de vencimiento o fecha de pago",
    "Tipo de documento",
    "Serie o Nro Maq Regist de documento",
    "Número de documento",
    "Tipo de documento de identidad",
    "Número de documento de identidad",
    "Apellidos y Nombres, denominación o razón social del proveedor",
    "Valor facturado de la exportación",
    "Base imponible de la operación gravada",
    "Importe total de la operación Exonerada",
    "Importe total de la operación Inafecta",
    "ISC",
    "IGV Y/O IPM",
    "ICBPER",
    "Otros tributos",
    "Importe total",
    "Tipo de Conversión",
    "Tipo de cambio",
    "Referencia del comprobante de pago que se modifica Fecha",
    "Referencia del comprobante de pago que se modifica Tipo",
    "Referencia del comprobante de pago que se modifica Serie",
    "Referencia del comprobante de pago que se modifica Numero",
    "Cuenta contable por cobrar",
    "Cuenta contable de ingresos",
    "Area",
    "Centro de Costo",
    "Anexo de Referencia",
];

const VOIDED_SALES_METADATA_HEADERS: [&str; 9] = [
    "source_row",
    "record_status",
    "legacy_status",
    "legacy_receivable_side",
    "resolved_receivable_account",
    "legacy_conversion_type",
    "legacy_conversion_flag",
    "legacy_debit_total",
    "legacy_credit_total",
];

const AMOUNT_FIELDS: [(usize, &str); 8] = [
    (11, "Valor facturado de la exportación"),
    (12, "Base imponible de la operación gravada"),
    (13, "Importe total de la operación Exonerada"),
    (14, "Importe total de la operación Inafecta"),
    (15, "ISC"),
    (16, "IGV Y/O IPM"),
    (17, "ICBPER"),
    (18, "Otros tributos"),
];

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn validar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_sales(path)?;
    let errors_by_row = validate_sales(&rows);
    let mut invalid_rows = 0;
    let mut writer = Writer::from_writer(out);
    writer.write_record(["source_row", "subjournal", "voucher", "status", "errors"])?;
    for (index, (row, errors)) in rows.iter().zip(errors_by_row).enumerate() {
        let source_row = index + 2;
        let subjournal = cell(row, 0);
        let voucher = cell(row, 1);
        let status = if errors.is_empty() {
            "preflight_valid"
        } else {
            invalid_rows += 1;
            "invalid"
        };
        writer.write_record([
            source_row.to_string(),
            subjournal.to_owned(),
            voucher.to_owned(),
            status.to_owned(),
            errors.join("; "),
        ])?;
    }
    writer.flush()?;
    if invalid_rows > 0 {
        return Err(format!("CTMOVI62 found {invalid_rows} invalid sales row(s)").into());
    }
    Ok(())
}

pub fn preparar(
    path: &Path,
    general_tables_path: &Path,
    accounts_path: &Path,
    voided_sales_output: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar_entrada(path, general_tables_path, accounts_path)?;
    if prepared.voided_rows > 0 && voided_sales_output.is_none() {
        return Err(
            "XANUL sales rows require --voided-sales-out to preserve their source data".into(),
        );
    }
    if let Some(output) = voided_sales_output {
        if output == Path::new("-") {
            return Err("voided-sales output must be a file path, not -".into());
        }
        write_new_files(
            &[(output, prepared.voided_sales.as_slice())],
            &[path, general_tables_path, accounts_path],
        )?;
    }
    out.write_all(&prepared.input)?;
    Ok(())
}

pub fn registrar(
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    document_references: Option<(&Path, &Path)>,
    general_tables_output: Option<&Path>,
    general_tables_audit_output: Option<&Path>,
    voided_sales_output: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar_entrada(sources.input, sources.general_tables, sources.accounts)?;
    if general_tables_output.is_some_and(|path| path == Path::new("-")) {
        return Err("general-table output must be a file path, not -".into());
    }
    if !prepared.added_general_tables.is_empty() && general_tables_output.is_none() {
        return Err(
            "sales defaults require --general-tables-out to preserve inserted Table 56 mappings"
                .into(),
        );
    }
    if general_tables_audit_output.is_some_and(|path| path == Path::new("-")) {
        return Err("general-table audit output must be a file path, not -".into());
    }
    if document_references.is_none() && !prepared.document_references.is_empty() {
        return Err("modified-document references require --ctdocf INPUT.csv|- OUTPUT.csv".into());
    }
    if prepared.voided_rows > 0 && voided_sales_output.is_none() {
        return Err(
            "XANUL sales rows require --voided-sales-out to preserve their source data".into(),
        );
    }
    if voided_sales_output.is_some_and(|path| path == Path::new("-")) {
        return Err("voided-sales output must be a file path, not -".into());
    }

    let mut additional_inputs = Vec::new();
    let mut additional_outputs = Vec::new();
    let ctdocf = document_references
        .map(|(source, destination)| {
            if destination == Path::new("-") {
                return Err("CTDOCF output must be a file path, not -".into());
            }
            if source != Path::new("-") {
                additional_inputs.push(source);
            }
            ctdocf::write(source, &prepared.document_references).map(|data| (destination, data))
        })
        .transpose()?;
    if let Some((destination, data)) = &ctdocf {
        additional_outputs.push((*destination, data.as_slice()));
    }
    if let Some(destination) = general_tables_output {
        additional_outputs.push((destination, prepared.general_tables.as_slice()));
    }
    let general_tables_audit = general_tables_audit_output
        .map(|_| tablas_generales::audit_insertions(&prepared.added_general_tables))
        .transpose()?;
    if let (Some(destination), Some(data)) = (general_tables_audit_output, &general_tables_audit) {
        additional_outputs.push((destination, data.as_slice()));
    }
    if let Some(destination) = voided_sales_output {
        additional_outputs.push((destination, prepared.voided_sales.as_slice()));
    }
    carga_csv::importar_desde_entrada_con_salidas_preservando_detalles_cero(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &additional_inputs,
        &prepared.vouchers,
        &prepared.zero_amount_vouchers,
        outputs,
        &additional_outputs,
        out,
    )
}

struct PreparedSales {
    input: Vec<u8>,
    vouchers: Vec<(String, String)>,
    document_references: Vec<Reference>,
    general_tables: Vec<u8>,
    added_general_tables: Vec<(&'static str, &'static str)>,
    zero_amount_vouchers: Vec<(String, String)>,
    voided_sales: Vec<u8>,
    voided_rows: usize,
}

fn read_sales(path: &Path) -> Result<Vec<StringRecord>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new()
        .trim(Trim::All)
        .flexible(false)
        .from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.len() != HEADERS.len()
        || headers
            .iter()
            .zip(HEADERS)
            .any(|(actual, expected)| actual != expected)
    {
        return Err("CTMOVI62 CSV header must match `contable ctmovi62 plantilla`".into());
    }
    let rows = reader
        .records()
        .take(10_001)
        .collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Err("CTMOVI62 CSV has no sales rows".into());
    }
    if rows.len() > 10_000 {
        return Err("CTMOVI62 accepts at most 10000 sales vouchers per block".into());
    }
    Ok(rows)
}

fn validate_sales(rows: &[StringRecord]) -> Vec<Vec<String>> {
    let mut seen = HashSet::new();
    rows.iter()
        .map(|row| {
            let mut errors = validate_row(row);
            let subjournal = cell(row, 0);
            let voucher = cell(row, 1);
            if !subjournal.is_empty()
                && !voucher.is_empty()
                && !seen.insert((subjournal.to_owned(), voucher.to_owned()))
            {
                errors.push("duplicate subjournal and voucher in CSV".to_owned());
            }
            errors
        })
        .collect()
}

fn preparar_entrada(
    path: &Path,
    general_tables_path: &Path,
    accounts_path: &Path,
) -> Result<PreparedSales, Box<dyn Error>> {
    let tables = TableCatalog::read(general_tables_path)?;
    let general_tables = general_tables_with_sales_defaults(&tables)?;
    let account_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&account_data)?;
    let config = SalesConfig::load(&tables)?;
    config.validate_required_accounts(&tables)?;
    let sales = read_sales(path)?;
    let row_errors = validate_sales(&sales);
    let mut prepared = Writer::from_writer(Vec::new());
    let mut voided_sales = Writer::from_writer(Vec::new());
    let mut document_references = Vec::new();
    let mut zero_amount_vouchers = Vec::new();
    let mut voided_rows = 0;
    prepared.write_record(carga_csv::INPUT_HEADERS)?;
    voided_sales.write_record(VOIDED_SALES_METADATA_HEADERS.into_iter().chain(HEADERS))?;
    for (index, sale) in sales.iter().enumerate() {
        let source_row = index + 2;
        if !row_errors[index].is_empty() {
            return Err(format!(
                "CTMOVI62 row {source_row}: {}",
                row_errors[index].join("; ")
            )
            .into());
        }
        config.validate_sale(sale, source_row, &tables, &accounts)?;
        if config.is_voided_customer(sale) {
            zero_amount_vouchers.push((cell(sale, 0).to_owned(), cell(sale, 1).to_owned()));
            let side = receivable_side(&tables, cell(sale, 5), source_row)?;
            write_voided_sale(
                &mut voided_sales,
                sale,
                source_row,
                side,
                selected_receivable_account(&config, sale),
            )?;
            voided_rows += 1;
        }
        if let Some(detail_sequence) =
            write_voucher_rows(&mut prepared, sale, source_row, &config, &accounts, &tables)?
        {
            document_references.push(Reference {
                subjournal: cell(sale, 0).to_owned(),
                voucher: cell(sale, 1).to_owned(),
                detail_sequence,
                document_type: cell(sale, 23).to_owned(),
                series: cell(sale, 24).to_owned(),
                number: cell(sale, 25).to_owned(),
                date: normalized_date(cell(sale, 22))?,
            });
        }
    }
    prepared.flush()?;
    voided_sales.flush()?;
    let vouchers = sales
        .iter()
        .map(|sale| (cell(sale, 0).to_owned(), cell(sale, 1).to_owned()))
        .collect();
    Ok(PreparedSales {
        input: prepared.into_inner()?,
        vouchers,
        document_references,
        general_tables: general_tables.csv,
        added_general_tables: general_tables.added,
        zero_amount_vouchers,
        voided_sales: voided_sales.into_inner()?,
        voided_rows,
    })
}

fn write_voided_sale(
    writer: &mut Writer<Vec<u8>>,
    sale: &StringRecord,
    source_row: usize,
    receivable_side: &str,
    receivable_account: &str,
) -> Result<(), Box<dyn Error>> {
    let mut output = vec![
        source_row.to_string(),
        "voided".to_owned(),
        "F".to_owned(),
        receivable_side.to_owned(),
        receivable_account.to_owned(),
        "M".to_owned(),
        "N".to_owned(),
        "1000.00".to_owned(),
        "1000.00".to_owned(),
    ];
    output.extend(sale.iter().map(str::to_owned));
    writer.write_record(output)?;
    Ok(())
}

fn receivable_side(
    tables: &TableCatalog,
    document_type: &str,
    source_row: usize,
) -> Result<&'static str, Box<dyn Error>> {
    let nature = tables
        .entries("56")
        .find(|entry| {
            entry.code.starts_with("DOC") && field_chars(&entry.description, 0, 2) == document_type
        })
        .map(|entry| field_chars(&entry.description, 9, 1))
        .ok_or_else(|| {
            format!("row {source_row}: missing Table 56 nature for document type {document_type}")
        })?;
    match nature.as_str() {
        "D" => Ok("D"),
        "H" => Ok("H"),
        _ => Err(format!(
            "row {source_row}: Table 56 document type {document_type} has no D/H nature"
        )
        .into()),
    }
}

fn selected_receivable_account<'a>(config: &'a SalesConfig, sale: &'a StringRecord) -> &'a str {
    match (cell(sale, 2), cell(sale, 26)) {
        ("MN", "") => config.receivable_mn.as_deref().unwrap_or_default(),
        ("US", "") => config.receivable_us.as_deref().unwrap_or_default(),
        (_, selected) => selected,
    }
}

fn validate_row(row: &StringRecord) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, name) in [
        (0, "SubDiario"),
        (1, "Comprobante"),
        (2, "Moneda"),
        (5, "Tipo de documento"),
        (8, "Tipo de documento de identidad"),
        (9, "Número de documento de identidad"),
        (
            10,
            "Apellidos y Nombres, denominación o razón social del proveedor",
        ),
        (19, "Importe total"),
        (20, "Tipo de Conversión"),
    ] {
        if cell(row, index).is_empty() {
            errors.push(format!("{name} is required"));
        }
    }

    if legacy_len(cell(row, 0)) > 2 {
        errors.push("SubDiario must be at most 2 characters".to_owned());
    }
    let invoice_date = validate_date(
        row,
        3,
        "Fecha de emisión de comprobante de pago",
        true,
        &mut errors,
    );
    let due_date = validate_date(
        row,
        4,
        "Fecha de vencimiento o fecha de pago",
        false,
        &mut errors,
    );
    if let (Some(invoice_date), Some(due_date)) = (invoice_date, due_date) {
        if due_date < invoice_date {
            errors.push("due date cannot precede invoice date".to_owned());
        }
    }

    let voucher = cell(row, 1);
    if !voucher.is_empty() && legacy_len(voucher) != 6 {
        errors.push("Comprobante must contain 6 characters".to_owned());
    } else if !voucher.is_empty() && voucher.is_ascii() {
        if !voucher.bytes().all(|byte| byte.is_ascii_digit()) {
            errors.push("Comprobante must use the MM0001 numeric format".to_owned());
        } else if let Some(date) = invoice_date {
            if voucher[..2] != format!("{:02}", u8::from(date.month())) {
                errors.push("Comprobante month must match invoice month".to_owned());
            }
        }
    } else if !voucher.is_empty() {
        errors.push("Comprobante must use ASCII digits".to_owned());
    }

    if !cell(row, 2).is_empty()
        && (legacy_len(cell(row, 2)) > 2 || !matches!(cell(row, 2), "MN" | "US"))
    {
        errors.push("Moneda must be MN or US".to_owned());
    }
    if legacy_len(cell(row, 5)) > 2 {
        errors.push("Tipo de documento must be at most 2 characters".to_owned());
    }
    if legacy_len(cell(row, 6)) > 20 {
        errors.push("document series or machine number must be at most 20 characters".to_owned());
    }
    if legacy_len(cell(row, 7)) > 20 {
        errors.push("Número de documento must be at most 20 characters".to_owned());
    }
    if legacy_len(&format!("{}-{}", cell(row, 6), cell(row, 7))) > 20 {
        errors.push("document series and number exceed 20 characters".to_owned());
    }
    let identity_type = cell(row, 8);
    let identity_number = cell(row, 9);
    if !identity_type.is_empty() && !matches!(identity_type, "0" | "1" | "4" | "6" | "7" | "A") {
        errors.push("Tipo de documento de identidad must be 0, 1, 4, 6, 7, or A".to_owned());
    }
    if legacy_len(identity_number) > 20 {
        errors.push("Número de documento de identidad must be at most 20 characters".to_owned());
    }
    if identity_type == "1" && legacy_len(identity_number) != 8 {
        errors.push("DNI number must contain 8 characters".to_owned());
    }
    if identity_type == "6" && legacy_len(identity_number) != 11 {
        errors.push("RUC number must contain 11 characters".to_owned());
    }
    if legacy_len(cell(row, 10)) > 40 {
        errors.push("provider name must be at most 40 characters".to_owned());
    }

    let mut amounts = [0i128; AMOUNT_FIELDS.len()];
    let mut amounts_valid = true;
    for (position, (index, name)) in AMOUNT_FIELDS.iter().enumerate() {
        match parse_amount(cell(row, *index)) {
            Ok(amount) => amounts[position] = amount,
            Err(message) => {
                errors.push(format!("{name} {message}"));
                amounts_valid = false;
            }
        }
    }
    let total = match parse_amount(cell(row, 19)) {
        Ok(amount) => Some(amount),
        Err(message) => {
            errors.push(format!("Importe total {message}"));
            amounts_valid = false;
            None
        }
    };
    if amounts_valid {
        let sum = amounts
            .iter()
            .try_fold(0i128, |sum, amount| sum.checked_add(*amount));
        match (sum, total) {
            (Some(sum), Some(total)) if sum != total => {
                errors.push("component amounts must sum to Importe total".to_owned());
            }
            (None, _) => errors.push("sales amounts overflow the supported range".to_owned()),
            _ => {}
        }
    }
    if amounts[0] > 0 && amounts[1] > 0 {
        errors.push("export amount and taxable base cannot both be nonzero".to_owned());
    }

    match cell(row, 20) {
        "C" => match crate::contabilidad::tipo_cambio::custom_rate_units(cell(row, 21)) {
            Ok(_) => {}
            _ => errors.push("C conversion requires a positive rate up to 9999.999999".to_owned()),
        },
        "M" | "V" if !cell(row, 21).is_empty() => {
            errors.push("Tipo de cambio must be blank for M or V conversion".to_owned());
        }
        "M" | "V" => {}
        _ => errors.push("Tipo de Conversión must be C, M, or V".to_owned()),
    }

    validate_references(row, &mut errors);
    for (index, name, max) in [
        (26, "receivable account", 8),
        (27, "income account", 8),
        (28, "Area", 3),
        (29, "Centro de Costo", 6),
        (30, "Anexo de Referencia", 20),
    ] {
        if legacy_len(cell(row, index)) > max {
            errors.push(format!("{name} must be at most {max} characters"));
        }
    }
    errors
}

fn validate_references(row: &StringRecord, errors: &mut Vec<String>) {
    let indexes = [22, 23, 24, 25];
    let present = indexes
        .iter()
        .filter(|index| !cell(row, **index).is_empty())
        .count();
    if present != 0 && present != indexes.len() {
        errors.push("modified-document references require all four reference fields".to_owned());
    }
    validate_date(
        row,
        22,
        "Referencia del comprobante de pago que se modifica Fecha",
        false,
        errors,
    );
    if legacy_len(cell(row, 23)) > 2 {
        errors.push("referenced document type must be at most 2 characters".to_owned());
    }
    if legacy_len(cell(row, 24)) > 4 {
        errors.push("referenced document series must be at most 4 characters".to_owned());
    }
    if legacy_len(cell(row, 25)) > 10 {
        errors.push("referenced document number must be at most 10 characters".to_owned());
    }
    if legacy_len(&format!("{} - {}", cell(row, 24), cell(row, 25))) > 20 {
        errors.push("referenced document series and number exceed 20 characters".to_owned());
    }
}

fn validate_date(
    row: &StringRecord,
    index: usize,
    name: &str,
    required: bool,
    errors: &mut Vec<String>,
) -> Option<Date> {
    let value = cell(row, index);
    if value.is_empty() {
        if required {
            errors.push(format!("{name} is required"));
        }
        return None;
    }
    parse_date(value).or_else(|| {
        errors.push(format!("{name} must use DD/MM/YYYY or YYYY-MM-DD"));
        None
    })
}

fn parse_date(value: &str) -> Option<Date> {
    if let Ok(dmy) = parse_borrowed::<3>("[day]/[month]/[year]") {
        if let Ok(date) = Date::parse(value, &dmy) {
            return Some(date);
        }
    }
    if let Ok(iso) = parse_borrowed::<3>("[year]-[month]-[day]") {
        return Date::parse(value, &iso).ok();
    }
    None
}

fn parse_amount(value: &str) -> Result<i128, &'static str> {
    if value.is_empty() {
        return Ok(0);
    }
    match cents(value) {
        Ok(amount) if amount >= 0 => Ok(amount),
        Ok(_) => Err("cannot be negative"),
        Err(_) => Err("must be a nonnegative amount with at most 2 decimals"),
    }
}

fn legacy_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn cell(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default().trim()
}

struct TableEntry {
    table: String,
    code: String,
    description: String,
}

struct TableCatalog {
    entries: Vec<TableEntry>,
    by_key: HashMap<(String, String), usize>,
}

impl TableCatalog {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().from_path(path)?;
        let headers = reader.headers()?.clone();
        if headers.iter().ne(["table", "code", "name"]) {
            return Err(
                "general-table CSV must use table,code,name from `tablas-generales emitir`".into(),
            );
        }
        let mut entries = Vec::new();
        let mut by_key = HashMap::new();
        for (index, record) in reader.records().enumerate() {
            let record = record?;
            if record.len() != 3 {
                return Err(format!(
                    "general-table row {} has the wrong number of columns",
                    index + 2
                )
                .into());
            }
            let table = record[0].trim().to_owned();
            let code = record[1].trim_end().to_owned();
            if table.is_empty() || code.is_empty() {
                continue;
            }
            let key = (table.clone(), code.clone());
            if by_key.contains_key(&key) {
                return Err(format!("duplicate Table {table} code {code}").into());
            }
            by_key.insert(key, entries.len());
            entries.push(TableEntry {
                table,
                code,
                description: record[2].trim_end().to_owned(),
            });
        }
        Ok(Self { entries, by_key })
    }

    fn get(&self, table: &str, code: &str) -> Option<&str> {
        self.by_key
            .get(&(table.to_owned(), code.to_owned()))
            .map(|index| self.entries[*index].description.as_str())
    }

    fn contains(&self, table: &str, code: &str) -> bool {
        self.by_key
            .contains_key(&(table.to_owned(), code.to_owned()))
    }

    fn entries(&self, table: &str) -> impl Iterator<Item = &TableEntry> {
        self.entries
            .iter()
            .filter(move |entry| entry.table == table)
    }
}

struct SalesGeneralTables {
    csv: Vec<u8>,
    added: Vec<(&'static str, &'static str)>,
}

fn general_tables_with_sales_defaults(
    tables: &TableCatalog,
) -> Result<SalesGeneralTables, Box<dyn Error>> {
    let mut defaults = Vec::new();
    for (code, currency, description) in [
        ("VEN01", Some("MN"), "Cuentas por Cobrar Soles"),
        ("VEN02", Some("US"), "Cuentas por Cobrar Dolares"),
        ("VEN03", None, "Cuenta de Ingresos Ventas"),
    ] {
        let should_add = match code {
            "VEN02" => !tables.contains("53", code) && !tables.contains("56", code),
            _ => !tables.contains("56", code),
        };
        if !should_add {
            continue;
        }
        let account = match currency {
            Some(currency) => first_receivable_account(tables, currency).unwrap_or_default(),
            None => first_taxable_base_account(tables).unwrap_or_default(),
        };
        defaults.push((code, format!("         {account:<14}{description}")));
    }

    let mut writer = Writer::from_writer(Vec::new());
    let mut added = Vec::new();
    writer.write_record(["table", "code", "name"])?;
    for entry in &tables.entries {
        writer.write_record([&entry.table, &entry.code, &entry.description])?;
    }
    for (code, description) in defaults {
        writer.write_record(["56", code, description.as_str()])?;
        added.push(("56", code));
    }
    writer.flush()?;
    Ok(SalesGeneralTables {
        csv: writer.into_inner()?,
        added,
    })
}

struct SalesConfig {
    receivable_mn: Option<String>,
    receivable_us: Option<String>,
    taxable_base: Option<String>,
    export: Option<String>,
    exempt: Option<String>,
    igv: Option<String>,
    isc: Option<String>,
    icbper: Option<String>,
    other_tax: Option<String>,
    voided_customer: Option<String>,
}

impl SalesConfig {
    fn load(tables: &TableCatalog) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            receivable_mn: configured_or_default(tables, "VEN01", || {
                first_receivable_account(tables, "MN")
            }),
            receivable_us: configured_or_default(tables, "VEN02", || {
                if tables.contains("53", "VEN02") {
                    None
                } else {
                    first_receivable_account(tables, "US")
                }
            }),
            taxable_base: configured_or_default(tables, "VEN03", || {
                first_taxable_base_account(tables)
            }),
            export: account_by_sales_type(tables, "E"),
            exempt: account_by_sales_type(tables, "X"),
            igv: first_prefixed_account(tables, "IGV"),
            isc: first_prefixed_account(tables, "ISC"),
            icbper: first_prefixed_account(tables, "ICB"),
            other_tax: first_prefixed_account(tables, "OTR"),
            voided_customer: tables
                .get("56", "XANUL")
                .map(|description| field_chars(description, 0, 8))
                .filter(|value| !value.is_empty()),
        })
    }

    fn validate_required_accounts(&self, tables: &TableCatalog) -> Result<(), Box<dyn Error>> {
        for (key, account) in [
            ("VEN01", self.receivable_mn.as_deref()),
            ("VEN02", self.receivable_us.as_deref()),
            ("VEN03", self.taxable_base.as_deref()),
        ] {
            if account.is_none() {
                let remedy = match key {
                    "VEN01" => "add a nonempty mapping or remove the key to use the MN CTA default",
                    "VEN02" if tables.contains("53", "VEN02") => {
                        "add a nonempty mapping or remove Table 53 VEN02 to use the US CTA default"
                    }
                    "VEN02" => {
                        "add a nonempty mapping or provide a US CTA default when the key is absent"
                    }
                    "VEN03" => "add a nonempty mapping or remove the key to use the VTA default",
                    _ => unreachable!(),
                };
                return Err(format!("CTMOVI62 cannot resolve Table 56 {key}; {remedy}").into());
            }
        }
        Ok(())
    }

    fn validate_sale(
        &self,
        row: &StringRecord,
        source_row: usize,
        tables: &TableCatalog,
        accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    ) -> Result<(), Box<dyn Error>> {
        let voided_customer = self.is_voided_customer(row);
        let subjournal = cell(row, 0);
        if !tables.contains("02", subjournal) {
            return Err(
                format!("row {source_row}: unknown Table 02 subjournal {subjournal}").into(),
            );
        }
        if !tables.entries("56").any(|entry| {
            entry.code.starts_with("SUB")
                && field_chars(entry.description.trim(), 0, 4) == subjournal
        }) {
            return Err(format!(
                "row {source_row}: subjournal {subjournal} has no Table 56 sales mapping"
            )
            .into());
        }

        let document_type = cell(row, 5);
        let document_description = tables.get("06", document_type).ok_or_else(|| {
            format!("row {source_row}: unknown Table 06 document type {document_type}")
        })?;
        let document_config = tables
            .entries("56")
            .find(|entry| {
                entry.code.starts_with("DOC")
                    && field_chars(&entry.description, 0, 2) == document_type
            })
            .ok_or_else(|| {
                format!(
                    "row {source_row}: document type {document_type} has no Table 56 sales mapping"
                )
            })?;
        let document_nature = field_chars(&document_config.description, 9, 1);
        if !matches!(document_nature.as_str(), "D" | "H") {
            return Err(format!(
                "row {source_row}: Table 56 document type {document_type} has no D/H nature"
            )
            .into());
        }
        let sunat_document_type = field_chars(document_description, 58, 2);
        let reference_fields = (22..=25)
            .filter(|index| !cell(row, *index).is_empty())
            .count();
        if matches!(sunat_document_type.as_str(), "07" | "08") && reference_fields != 4 {
            return Err(format!(
                "row {source_row}: SUNAT document type {sunat_document_type} requires all modified-document reference fields"
            )
            .into());
        }
        if !matches!(sunat_document_type.as_str(), "07" | "08") && reference_fields != 0 {
            return Err(format!(
                "row {source_row}: modified-document references are only valid for SUNAT document types 07 and 08"
            )
            .into());
        }
        if reference_fields > 0 {
            let reference_type = cell(row, 23);
            if !tables.contains("06", reference_type)
                || !tables.entries("56").any(|entry| {
                    entry.code.starts_with("DOC")
                        && field_chars(&entry.description, 0, 2) == reference_type
                })
            {
                return Err(format!(
                    "row {source_row}: referenced document type {reference_type} is not configured in Tables 06 and 56"
                )
                .into());
            }
        }

        let currency = cell(row, 2);
        if !tables.contains("03", currency) {
            return Err(format!("row {source_row}: unknown Table 03 currency {currency}").into());
        }
        let receivable = match (currency, cell(row, 26)) {
            ("MN", "") => self.receivable_mn.as_deref().unwrap_or_default(),
            ("US", "") => self.receivable_us.as_deref().unwrap_or_default(),
            (_, selected) => selected,
        };
        if receivable.is_empty() {
            return Err(format!(
                "row {source_row}: no Table 56 receivable account is configured for {currency}"
            )
            .into());
        }
        if !is_receivable_account(tables, receivable, currency) {
            return Err(format!(
                "row {source_row}: receivable account {receivable} is not a Table 56 CTA account for {currency}"
            )
            .into());
        }
        let receivable_settings =
            require_posting_account(accounts, receivable, source_row, "receivable")?;
        if receivable_settings.annex_type.is_empty() {
            return Err(format!(
                "row {source_row}: receivable account {receivable} has no customer annex type"
            )
            .into());
        }
        if !voided_customer
            && !cell(row, 9).is_empty()
            && cell(row, 30).is_empty()
            && !receivable_settings.reference_annex_type.is_empty()
        {
            return Err(format!(
                "row {source_row}: receivable account {receivable} requires a reference annex"
            )
            .into());
        }
        if !voided_customer
            && !cell(row, 30).is_empty()
            && receivable_settings.reference_annex_type.is_empty()
        {
            return Err(format!(
                "row {source_row}: receivable account {receivable} does not accept a reference annex"
            )
            .into());
        }
        if voided_customer {
            return Ok(());
        }
        if amount(row, 19)? == 0 {
            return Err(format!(
                "row {source_row}: zero-total sales rows cannot be finalized by the shared voucher importer"
            )
            .into());
        }

        let income_account = if cell(row, 27).is_empty() {
            self.taxable_base.as_deref().unwrap_or_default()
        } else {
            cell(row, 27)
        };
        let income_amount = amount(row, 12)? + amount(row, 14)?;
        if !cell(row, 27).is_empty() && !is_sales_account(tables, income_account) {
            return Err(format!(
                "row {source_row}: income account {income_account} is not configured in Table 56 VTA"
            )
            .into());
        }
        if income_amount > 0 {
            if income_account.is_empty() {
                return Err(format!(
                    "row {source_row}: Table 56 VEN03 has no taxable-base account"
                )
                .into());
            }
            if !is_sales_account(tables, income_account) {
                return Err(format!(
                    "row {source_row}: income account {income_account} is not configured in Table 56 VTA"
                )
                .into());
            }
            require_posting_account(accounts, income_account, source_row, "income")?;
            if amount(row, 14)? > 0
                && !cell(row, 27).is_empty()
                && sales_account_type(tables, income_account).as_deref() != Some("I")
            {
                return Err(format!(
                    "row {source_row}: income account {income_account} is not marked inaffected in Table 56 VTA"
                )
                .into());
            }
            let settings = &accounts[income_account];
            if amount(row, 12)? > 0 && settings.requires_cost_center && cell(row, 29).is_empty() {
                return Err(format!(
                    "row {source_row}: income account {income_account} requires a cost center"
                )
                .into());
            }
            if !cell(row, 29).is_empty() && !settings.requires_cost_center {
                return Err(format!(
                    "row {source_row}: income account {income_account} does not accept a cost center"
                )
                .into());
            }
        } else if !cell(row, 29).is_empty() {
            return Err(
                format!("row {source_row}: a cost center requires a taxable-base amount").into(),
            );
        }
        if !cell(row, 29).is_empty() && !tables.contains("05", cell(row, 29)) {
            return Err(format!(
                "row {source_row}: unknown Table 05 cost center {}",
                cell(row, 29)
            )
            .into());
        }

        let export = amount(row, 11)?;
        let exempt = amount(row, 13)?;
        for (value, account, role) in [
            (export, self.export.as_deref(), "export"),
            (exempt, self.exempt.as_deref(), "exempt"),
        ] {
            if value > 0 {
                let account = account
                    .filter(|account| !account.is_empty())
                    .ok_or_else(|| {
                        format!(
                            "row {source_row}: Table 56 VTA has no account configured for {role}"
                        )
                    })?;
                require_posting_account(accounts, account, source_row, role)?;
            }
        }

        for (index, account, role) in [
            (15, self.isc.as_deref(), "ISC"),
            (16, self.igv.as_deref(), "IGV"),
            (17, self.icbper.as_deref(), "ICBPER"),
            (18, self.other_tax.as_deref(), "other tax"),
        ] {
            if amount(row, index)? > 0 {
                let account = account
                    .filter(|account| !account.is_empty())
                    .ok_or_else(|| {
                        format!("row {source_row}: Table 56 has no account configured for {role}")
                    })?;
                require_posting_account(accounts, account, source_row, role)?;
            }
        }

        let area = cell(row, 28);
        let receivable_needs_area = receivable_settings.requires_area;
        let income_needs_area = income_amount > 0
            && accounts
                .get(income_account)
                .is_some_and(|settings| settings.requires_area);
        if (receivable_needs_area || income_needs_area) && area.is_empty() {
            return Err(format!("row {source_row}: the selected accounts require an area").into());
        }
        if !area.is_empty() && !receivable_needs_area && !income_needs_area {
            return Err(
                format!("row {source_row}: selected accounts do not accept an area").into(),
            );
        }
        if !area.is_empty() && !tables.contains("26", area) {
            return Err(format!("row {source_row}: unknown Table 26 area {area}").into());
        }

        for (account, role) in active_accounts(self, row, income_account, receivable)? {
            let settings = accounts
                .get(account)
                .ok_or_else(|| format!("row {source_row}: unknown {role} account {account}"))?;
            if settings.requires_document_reference_2 {
                return Err(format!(
                    "row {source_row}: {role} account {account} requires a second document reference that CTMOVI62 does not supply"
                )
                .into());
            }
            if settings.requires_payment_method {
                return Err(format!(
                    "row {source_row}: {role} account {account} requires a payment method that CTMOVI62 does not supply"
                )
                .into());
            }
        }
        Ok(())
    }

    fn is_voided_customer(&self, row: &StringRecord) -> bool {
        self.voided_customer
            .as_deref()
            .is_some_and(|customer| customer == cell(row, 9))
    }
}

struct SalesLine<'a> {
    account: &'a str,
    side: &'a str,
    amount: &'a str,
    kind: SalesLineKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SalesLineKind {
    Receivable,
    Igv,
    Base,
    Revenue,
}

fn write_voucher_rows(
    writer: &mut Writer<Vec<u8>>,
    sale: &StringRecord,
    source_row: usize,
    config: &SalesConfig,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    tables: &TableCatalog,
) -> Result<Option<u16>, Box<dyn Error>> {
    let voided_customer = config.is_voided_customer(sale);
    let currency = cell(sale, 2);
    let receivable_account = selected_receivable_account(config, sale);
    let receivable_settings = accounts.get(receivable_account).ok_or_else(|| {
        format!("row {source_row}: unknown receivable account {receivable_account}")
    })?;
    let document_type = cell(sale, 5);
    let receivable_side = receivable_side(tables, document_type, source_row)?;
    let contra_side = side_opposite(receivable_side);
    let voucher_date = normalized_date(cell(sale, 3))?;
    let due_date = if cell(sale, 4).is_empty() {
        voucher_date.clone()
    } else {
        normalized_date(cell(sale, 4))?
    };
    let name = truncate_chars(cell(sale, 10), 40);
    let conversion_type = if voided_customer { "M" } else { cell(sale, 20) };
    let exchange_rate = if conversion_type == "C" {
        cell(sale, 21)
    } else {
        ""
    };
    let income_account = if cell(sale, 27).is_empty() {
        config.taxable_base.as_deref().unwrap_or_default()
    } else {
        cell(sale, 27)
    };
    let mut lines = Vec::new();
    if !voided_customer && amount(sale, 16)? > 0 {
        lines.push(SalesLine {
            account: config.igv.as_deref().unwrap_or_default(),
            side: contra_side,
            amount: cell(sale, 16),
            kind: SalesLineKind::Igv,
        });
    }
    lines.push(SalesLine {
        account: receivable_account,
        side: receivable_side,
        amount: if voided_customer { "0" } else { cell(sale, 19) },
        kind: SalesLineKind::Receivable,
    });
    if !voided_customer && amount(sale, 12)? > 0 {
        lines.push(SalesLine {
            account: income_account,
            side: contra_side,
            amount: cell(sale, 12),
            kind: SalesLineKind::Base,
        });
    }
    if !voided_customer && amount(sale, 11)? > 0 {
        lines.push(SalesLine {
            account: config.export.as_deref().unwrap_or_default(),
            side: contra_side,
            amount: cell(sale, 11),
            kind: SalesLineKind::Revenue,
        });
    }
    for (index, account) in [
        (15, config.isc.as_deref()),
        (17, config.icbper.as_deref()),
        (18, config.other_tax.as_deref()),
        (13, config.exempt.as_deref()),
    ] {
        if !voided_customer && amount(sale, index)? > 0 {
            lines.push(SalesLine {
                account: account.unwrap_or_default(),
                side: contra_side,
                amount: cell(sale, index),
                kind: SalesLineKind::Revenue,
            });
        }
    }
    if !voided_customer && amount(sale, 14)? > 0 {
        lines.push(SalesLine {
            account: income_account,
            side: contra_side,
            amount: cell(sale, 14),
            kind: SalesLineKind::Revenue,
        });
    }
    let reference_sequence = if voided_customer || cell(sale, 22).is_empty() {
        None
    } else {
        let sequence = lines
            .iter()
            .position(|line| line.kind == SalesLineKind::Receivable)
            .ok_or("modified-document reference has no receivable detail")?
            + 1;
        Some(u16::try_from(sequence).map_err(|_| "sales detail sequence exceeds CTDOCF")?)
    };
    for line in lines {
        write_detail_line(
            writer,
            sale,
            source_row,
            &voucher_date,
            &due_date,
            &name,
            currency,
            &receivable_settings.annex_type,
            &receivable_settings.reference_annex_type,
            line,
            voided_customer,
            conversion_type,
            exchange_rate,
            accounts,
        )?;
    }
    Ok(reference_sequence)
}

fn write_detail_line(
    writer: &mut Writer<Vec<u8>>,
    sale: &StringRecord,
    source_row: usize,
    voucher_date: &str,
    due_date: &str,
    name: &str,
    currency: &str,
    customer_annex_type: &str,
    reference_annex_type: &str,
    line: SalesLine<'_>,
    voided_customer: bool,
    conversion_type: &str,
    exchange_rate: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    let settings =
        require_posting_account(accounts, line.account, source_row, line_role(line.kind))?;
    if !matches!(line.side, "D" | "H") {
        return Err(format!("row {source_row}: invalid posting side {}", line.side).into());
    }
    let annex =
        if settings.annex_type.is_empty() {
            ""
        } else if settings.annex_type == customer_annex_type {
            cell(sale, 9)
        } else {
            return Err(format!(
            "row {source_row}: {} account {} uses annex type {}, which the sales row cannot supply",
            line_role(line.kind), line.account, settings.annex_type
        )
        .into());
        };
    let reference_annex = if voided_customer || settings.reference_annex_type.is_empty() {
        ""
    } else if settings.reference_annex_type == reference_annex_type {
        cell(sale, 30)
    } else {
        return Err(format!(
            "row {source_row}: account {} uses reference-annex type {}, which the sales row cannot supply",
            line.account, settings.reference_annex_type
        )
        .into());
    };
    if !settings.annex_type.is_empty() && annex.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a customer annex",
            line.account
        )
        .into());
    }
    if !voided_customer && !settings.reference_annex_type.is_empty() && reference_annex.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a reference annex",
            line.account
        )
        .into());
    }
    let cost_center = if !voided_customer && line.kind == SalesLineKind::Base {
        cell(sale, 29)
    } else {
        ""
    };
    let area = if !voided_customer
        && settings.requires_area
        && matches!(line.kind, SalesLineKind::Base | SalesLineKind::Receivable)
    {
        cell(sale, 28)
    } else {
        ""
    };
    if !voided_customer && settings.requires_cost_center && cost_center.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a cost center",
            line.account
        )
        .into());
    }
    if !voided_customer && settings.requires_area && area.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires an area",
            line.account
        )
        .into());
    }
    if !voided_customer && settings.requires_document_reference_2 {
        return Err(format!(
            "row {source_row}: account {} requires a second document reference that CTMOVI62 does not supply",
            line.account
        )
        .into());
    }
    if !voided_customer && settings.requires_payment_method {
        return Err(format!(
            "row {source_row}: account {} requires a payment method that CTMOVI62 does not supply",
            line.account
        )
        .into());
    }

    let document_required =
        line.kind == SalesLineKind::Receivable || settings.requires_document_reference;
    let due_date_required = line.kind == SalesLineKind::Receivable
        || line.kind == SalesLineKind::Igv
        || document_required
        || settings.requires_due_date;
    let mut output = vec![String::new(); carga_csv::INPUT_HEADERS.len()];
    output[0] = cell(sale, 0).to_owned();
    output[1] = cell(sale, 1).to_owned();
    output[2] = voucher_date.to_owned();
    output[3] = currency.to_owned();
    output[4] = name.to_owned();
    if conversion_type == "C" {
        output[5] = exchange_rate.to_owned();
    }
    output[6] = conversion_type.to_owned();
    output[7] = "S".to_owned();
    output[9] = line.account.to_owned();
    output[10] = annex.to_owned();
    output[11] = cost_center.to_owned();
    output[12] = line.side.to_owned();
    output[13] = line.amount.to_owned();
    if document_required {
        output[16] = cell(sale, 5).to_owned();
        output[17] = format!("{}-{}", cell(sale, 6), cell(sale, 7));
        output[18] = normalized_date(cell(sale, 3))?;
    }
    if due_date_required {
        output[19] = due_date.to_owned();
    }
    output[20] = area.to_owned();
    output[21] = truncate_chars(name, 30);
    output[22] = reference_annex.to_owned();
    writer.write_record(output)?;
    Ok(())
}

fn active_accounts<'a>(
    config: &'a SalesConfig,
    row: &StringRecord,
    income_account: &'a str,
    receivable_account: &'a str,
) -> Result<Vec<(&'a str, &'static str)>, Box<dyn Error>> {
    let mut selected = vec![(receivable_account, "receivable")];
    if amount(row, 12)? > 0 || amount(row, 14)? > 0 {
        selected.push((income_account, "income"));
    }
    for (index, account, role) in [
        (11, config.export.as_deref(), "export"),
        (13, config.exempt.as_deref(), "exempt"),
        (15, config.isc.as_deref(), "ISC"),
        (16, config.igv.as_deref(), "IGV"),
        (17, config.icbper.as_deref(), "ICBPER"),
        (18, config.other_tax.as_deref(), "other tax"),
    ] {
        if amount(row, index)? > 0 {
            if let Some(account) = account {
                selected.push((account, role));
            }
        }
    }
    Ok(selected)
}

fn configured_account(tables: &TableCatalog, key: &str) -> Option<String> {
    tables
        .get("56", key)
        .map(|description| field_chars(description, 9, 12))
        .filter(|account| !account.is_empty())
}

fn configured_or_default(
    tables: &TableCatalog,
    key: &str,
    default: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if tables.contains("56", key) {
        configured_account(tables, key)
    } else {
        default()
    }
}

fn first_receivable_account(tables: &TableCatalog, currency: &str) -> Option<String> {
    let entry = tables.entries("56").find(|entry| {
        entry.code.starts_with("CTA") && field_chars(&entry.description, 0, 2) == currency
    })?;
    let account = field_chars(&entry.description, 9, 8);
    (!account.is_empty()).then_some(account)
}

fn first_taxable_base_account(tables: &TableCatalog) -> Option<String> {
    tables
        .entries("56")
        .filter(|entry| entry.code.starts_with("VTA"))
        .map(|entry| field_chars(&entry.description, 0, 8))
        .find(|account| !account.is_empty())
}

fn first_prefixed_account(tables: &TableCatalog, prefix: &str) -> Option<String> {
    tables
        .entries("56")
        .find(|entry| entry.code.starts_with(prefix))
        .map(|entry| field_chars(&entry.description, 9, 12))
        .filter(|account| !account.is_empty())
}

fn account_by_sales_type(tables: &TableCatalog, account_type: &str) -> Option<String> {
    tables
        .entries("56")
        .filter(|entry| {
            entry.code.starts_with("VTA") && field_chars(&entry.description, 58, 2) == account_type
        })
        .map(|entry| field_chars(&entry.description, 9, 12))
        .filter(|account| !account.is_empty())
        .last()
}

fn is_receivable_account(tables: &TableCatalog, account: &str, currency: &str) -> bool {
    tables.entries("56").any(|entry| {
        entry.code.starts_with("CTA")
            && field_chars(&entry.description, 0, 2) == currency
            && field_chars(&entry.description, 9, 12) == account
    })
}

fn is_sales_account(tables: &TableCatalog, account: &str) -> bool {
    tables.entries("56").any(|entry| {
        entry.code.starts_with("VTA") && field_chars(&entry.description, 9, 12) == account
    })
}

fn sales_account_type(tables: &TableCatalog, account: &str) -> Option<String> {
    tables
        .entries("56")
        .find(|entry| {
            entry.code.starts_with("VTA") && field_chars(&entry.description, 9, 12) == account
        })
        .map(|entry| field_chars(&entry.description, 58, 2))
}

fn require_posting_account<'a>(
    accounts: &'a HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
    source_row: usize,
    role: &str,
) -> Result<&'a plan_de_cuentas::AccountSettings, Box<dyn Error>> {
    let settings = accounts
        .get(account)
        .ok_or_else(|| format!("row {source_row}: {role} account {account} is not in the chart"))?;
    if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
        return Err(
            format!("row {source_row}: {role} account {account} is a title account").into(),
        );
    }
    Ok(settings)
}

fn field_chars(value: &str, start: usize, length: usize) -> String {
    value
        .chars()
        .skip(start)
        .take(length)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn amount(row: &StringRecord, index: usize) -> Result<i128, Box<dyn Error>> {
    let value = cell(row, index);
    if value.is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| format!("invalid amount in column {}: {error}", index + 1).into())
}

fn normalized_date(value: &str) -> Result<String, Box<dyn Error>> {
    let date = parse_date(value).ok_or_else(|| format!("invalid date {value}"))?;
    Ok(date.to_string())
}

fn side_opposite(side: &str) -> &'static str {
    if side == "D" { "H" } else { "D" }
}

fn line_role(kind: SalesLineKind) -> &'static str {
    match kind {
        SalesLineKind::Receivable => "receivable",
        SalesLineKind::Igv => "IGV",
        SalesLineKind::Base => "income",
        SalesLineKind::Revenue => "sales",
    }
}

fn truncate_chars(value: &str, maximum: usize) -> String {
    value.chars().take(maximum).collect()
}
