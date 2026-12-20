use super::{
    comprobantes::{
        carga_csv::{self, Numbering, Outputs, Sources},
        ctdocf::{self, Reference},
    },
    plan_de_cuentas, tablas_generales,
};
use crate::contabilidad::importes::{cents, money};
use csv::{ReaderBuilder, StringRecord, Trim, Writer};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    ops::Deref,
    path::Path,
};
use time::{Date, format_description::parse_borrowed};

const EXTENDED_HEADERS: [&str; 35] = [
    "SubDiario",
    "Comprobante",
    "Fecha de comprobante",
    "Fecha de documento",
    "Fecha de vencimiento o fecha de pago",
    "Tipo de Documento",
    "Número de Documento",
    "Tipo de documento de identidad",
    "Número de documento de identidad",
    "Apellidos y Nombres, denominación o razón social del proveedor",
    "Moneda",
    "Base imponible",
    "IGV",
    "ICBPER",
    "Valor de las adquisiciones no gravadas",
    "ISC",
    "Impuesto de Retención",
    "Otros tributos y cargos",
    "Importe total",
    "Número de constancia de depósito de detracción",
    "Fecha de emisión de constancia de depósito de detracción",
    "Importe detracción",
    "Código detracción",
    "Tipo de Conversión",
    "Tipo de cambio",
    "Referencia del comprobante de pago que se modifica Fecha",
    "Referencia del comprobante de pago que se modifica Tipo",
    "Referencia del comprobante de pago que se modifica Serie",
    "Referencia del comprobante de pago que se modifica Numero",
    "Número de cuenta contable por pagar",
    "Número de cuenta contable de costo o gasto",
    "Centro de costo",
    "Anexo de referencia (Cuenta por pagar)",
    "Tasa IGV",
    "Anexo Cuenta de costo o gasto",
];

const RECOVERED_HEADERS: [&str; 36] = [
    "SubDiario",
    "Comprobante",
    "Fecha de comprobante",
    "Fecha de documento",
    "Fecha de vencimiento o fecha de pago",
    "Tipo de Documento",
    "Número de Documento",
    "Tipo de documento de identidad",
    "Número de documento de identidad",
    "Apellidos y Nombres, denominación o razón social del proveedor",
    "Moneda",
    "Base imponible",
    "IGV",
    "ICBPER",
    "Valor de las adquisiciones no gravadas",
    "ISC",
    "Otros tributos y cargos",
    "Importe total",
    "Número de constancia de depósito de detracción",
    "Fecha de emisión de constancia de depósito de detracción",
    "Importe detracción",
    "Código detracción",
    "Tipo de Conversión",
    "Tipo de cambio",
    "Referencia del comprobante de pago que se modifica Fecha",
    "Referencia del comprobante de pago que se modifica Tipo",
    "Referencia del comprobante de pago que se modifica Serie",
    "Referencia del comprobante de pago que se modifica Numero",
    "Número de cuenta contable por pagar",
    "Número de cuenta contable de costo o gasto",
    "Centro de costo",
    "Número de cuenta contable Inafecta",
    "Centro de costo Inafecta",
    "Anexo de referencia",
    "Tasa IGV",
    "Sin Derecho a Crédito Fiscal",
];

const MAX_VOUCHERS: usize = 20_000;

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(RECOVERED_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn validar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_purchases(path)?;
    let mut invalid_rows = 0;
    let mut writer = Writer::from_writer(out);
    writer.write_record(["source_row", "subjournal", "voucher", "status", "errors"])?;
    let row_errors = validate_purchases(&rows);
    for (index, row) in rows.iter().enumerate() {
        let source_row = index + 2;
        let subjournal = cell(row, 0);
        let voucher = cell(row, 1);
        let errors = &row_errors[index];
        let status = if errors.is_empty() {
            "format_valid"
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
        return Err(format!("CTMOVI61 found {invalid_rows} invalid purchase row(s)").into());
    }
    Ok(())
}

pub fn preparar(
    path: &Path,
    general_tables_path: &Path,
    accounts_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar_entrada(path, general_tables_path, accounts_path)?;
    out.write_all(&prepared.input)?;
    Ok(())
}

pub fn registrar(
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    document_references: Option<(&Path, &Path)>,
    general_tables_output: Option<&Path>,
    general_tables_audit_output: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar_entrada(sources.input, sources.general_tables, sources.accounts)?;
    if general_tables_output.is_some_and(|path| path == Path::new("-")) {
        return Err("general-table output must be a file path, not -".into());
    }
    if general_tables_audit_output.is_some_and(|path| path == Path::new("-")) {
        return Err("general-table audit output must be a file path, not -".into());
    }
    if document_references.is_none() && !prepared.document_references.is_empty() {
        return Err("modified-document references require --ctdocf INPUT.csv|- OUTPUT.csv".into());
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
    carga_csv::importar_desde_entrada_con_salidas(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &additional_inputs,
        &prepared.vouchers,
        outputs,
        &additional_outputs,
        out,
    )
}

struct PreparedPurchases {
    input: Vec<u8>,
    vouchers: Vec<(String, String)>,
    document_references: Vec<Reference>,
    general_tables: Vec<u8>,
    added_general_tables: Vec<(&'static str, &'static str)>,
}

struct PurchaseRow {
    fields: StringRecord,
    inaffected_account: String,
    inaffected_center: String,
    no_credit_value: String,
    no_credit_fiscal: bool,
    recovered_layout: bool,
}

impl Deref for PurchaseRow {
    type Target = StringRecord;

    fn deref(&self) -> &Self::Target {
        &self.fields
    }
}

struct PurchaseGeneralTables {
    csv: Vec<u8>,
    added: Vec<(&'static str, &'static str)>,
}

fn preparar_entrada(
    path: &Path,
    general_tables_path: &Path,
    accounts_path: &Path,
) -> Result<PreparedPurchases, Box<dyn Error>> {
    let purchases = read_purchases(path)?;
    let row_errors = validate_purchases(&purchases);
    let source_tables = TableCatalog::read(general_tables_path)?;
    let general_tables = general_tables_with_purchase_defaults(&source_tables)?;
    let tables = TableCatalog::read_data(&general_tables.csv)?;
    let account_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&account_data)?;
    let config = PurchaseConfig::load(&tables, &accounts)?;
    let mut prepared = Writer::from_writer(Vec::new());
    let mut document_references = Vec::new();
    prepared.write_record(carga_csv::INPUT_HEADERS)?;
    for (index, purchase) in purchases.iter().enumerate() {
        let errors = &row_errors[index];
        if !errors.is_empty() {
            return Err(format!("CTMOVI61 row {}: {}", index + 2, errors.join("; ")).into());
        }
        let source_row = index + 2;
        config.validate_purchase(purchase, source_row, &tables, &accounts)?;
        let reference_sequence = write_voucher_rows(
            &mut prepared,
            purchase,
            source_row,
            &config,
            &accounts,
            &tables,
        )?;
        if let Some(detail_sequence) = reference_sequence {
            document_references.push(Reference {
                subjournal: cell(purchase, 0).to_owned(),
                voucher: cell(purchase, 1).to_owned(),
                detail_sequence,
                document_type: cell(purchase, 26).to_owned(),
                series: cell(purchase, 27).to_owned(),
                number: cell(purchase, 28).to_owned(),
                date: normalized_date(cell(purchase, 25))?,
            });
        }
    }
    prepared.flush()?;
    let vouchers = purchases
        .iter()
        .map(|purchase| (cell(purchase, 0).to_owned(), cell(purchase, 1).to_owned()))
        .collect();
    Ok(PreparedPurchases {
        input: prepared.into_inner()?,
        vouchers,
        document_references,
        general_tables: general_tables.csv,
        added_general_tables: general_tables.added,
    })
}

fn read_purchases(path: &Path) -> Result<Vec<PurchaseRow>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new()
        .trim(Trim::All)
        .flexible(false)
        .from_path(path)?;
    let headers = reader.headers()?.clone();
    let recovered_layout = headers.iter().eq(RECOVERED_HEADERS);
    let extended_layout = headers.iter().eq(EXTENDED_HEADERS);
    if !recovered_layout && !extended_layout {
        return Err("CTMOVI61 CSV header must match `contable ctmovi61 plantilla`".into());
    }
    let rows = reader
        .records()
        .take(MAX_VOUCHERS + 1)
        .collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Err("CTMOVI61 CSV has no purchase rows".into());
    }
    if rows.len() > MAX_VOUCHERS {
        return Err("CTMOVI61 accepts at most 20000 purchase vouchers per block".into());
    }
    rows.iter()
        .map(|row| {
            if recovered_layout {
                normalize_recovered_row(row)
            } else {
                Ok(PurchaseRow {
                    fields: row.clone(),
                    inaffected_account: String::new(),
                    inaffected_center: String::new(),
                    no_credit_value: String::new(),
                    no_credit_fiscal: false,
                    recovered_layout: false,
                })
            }
        })
        .collect()
}

fn normalize_recovered_row(row: &StringRecord) -> Result<PurchaseRow, Box<dyn Error>> {
    const CURRENT_TO_RECOVERED: [Option<usize>; 35] = [
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(7),
        Some(8),
        Some(9),
        Some(10),
        Some(11),
        Some(12),
        Some(13),
        Some(14),
        Some(15),
        None,
        Some(16),
        Some(17),
        Some(18),
        Some(19),
        Some(20),
        Some(21),
        Some(22),
        Some(23),
        Some(24),
        Some(25),
        Some(26),
        Some(27),
        Some(28),
        Some(29),
        Some(30),
        Some(33),
        Some(34),
        None,
    ];
    let mut fields = StringRecord::new();
    for source_index in CURRENT_TO_RECOVERED {
        fields.push_field(
            source_index
                .map(|index| row.get(index).unwrap_or_default())
                .unwrap_or_default(),
        );
    }
    let no_credit_value = row.get(35).unwrap_or_default().trim().to_owned();
    Ok(PurchaseRow {
        fields,
        inaffected_account: row.get(31).unwrap_or_default().trim().to_owned(),
        inaffected_center: row.get(32).unwrap_or_default().trim().to_owned(),
        no_credit_fiscal: no_credit_value.eq_ignore_ascii_case("S"),
        no_credit_value,
        recovered_layout: true,
    })
}

fn validate_purchases(rows: &[PurchaseRow]) -> Vec<Vec<String>> {
    let mut seen = HashSet::new();
    rows.iter()
        .map(|row| {
            let mut errors = validate_row(row);
            if row.recovered_layout && amount(row, 14).is_ok_and(|amount| amount > 0) {
                if row.inaffected_account.len() > 12 {
                    errors.push("inaffected account must be at most 12 characters".to_owned());
                }
                if row.inaffected_center.len() > 6 {
                    errors.push("inaffected cost center must be at most 6 characters".to_owned());
                }
                if !row.no_credit_value.is_empty() && !row.no_credit_value.eq_ignore_ascii_case("S")
                {
                    errors.push("Sin Derecho a Crédito Fiscal must be blank or S".to_owned());
                }
            }
            let key = (cell(row, 0).to_owned(), cell(row, 1).to_owned());
            if !key.0.is_empty() && !key.1.is_empty() && !seen.insert(key) {
                errors.push("duplicate subjournal and voucher".to_owned());
            }
            errors
        })
        .collect()
}

fn validate_row(row: &StringRecord) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, name) in [
        (0, "SubDiario"),
        (1, "Comprobante"),
        (5, "Tipo de Documento"),
        (6, "Número de Documento"),
        (7, "Tipo de documento de identidad"),
        (8, "Número de documento de identidad"),
        (9, "Razón social del proveedor"),
        (10, "Moneda"),
        (11, "Base imponible"),
        (12, "IGV"),
        (18, "Importe total"),
        (23, "Tipo de Conversión"),
        (33, "Tasa IGV"),
    ] {
        if cell(row, index).is_empty() {
            errors.push(format!("{name} is required"));
        }
    }

    let subjournal = cell(row, 0);
    if !subjournal.is_empty() && subjournal.len() > 4 {
        errors.push("SubDiario must be at most 4 characters".to_owned());
    }

    let voucher_date = validate_date(row, 2, "Fecha de comprobante", true, &mut errors);
    validate_date(row, 3, "Fecha de documento", true, &mut errors);
    let due_date = validate_date(
        row,
        4,
        "Fecha de vencimiento o fecha de pago",
        false,
        &mut errors,
    );
    if let (Some(document_date), Some(due_date)) = (parse_date(cell(row, 3)), due_date) {
        if due_date < document_date {
            errors.push("vencimiento cannot precede the document date".to_owned());
        }
    }
    if let (Some(voucher_date), voucher) = (voucher_date, cell(row, 1)) {
        if voucher.len() != 6 {
            errors.push("Comprobante must contain 6 characters".to_owned());
        } else if !voucher.is_ascii()
            || !voucher[2..]
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        {
            errors.push("Comprobante suffix must use uppercase letters or digits".to_owned());
        } else if voucher[..2] != format!("{:02}", u8::from(voucher_date.month())) {
            errors.push("Comprobante month must match Fecha de comprobante".to_owned());
        }
    }

    let document_type = cell(row, 5);
    if !document_type.is_empty() && document_type.len() > 2 {
        errors.push("Tipo de Documento must be at most 2 characters".to_owned());
    }
    if !cell(row, 6).is_empty() && cell(row, 6).len() > 20 {
        errors.push("Número de Documento must be at most 20 characters".to_owned());
    }
    let identity_type = cell(row, 7);
    let identity_number = cell(row, 8);
    if !identity_type.is_empty() && !matches!(identity_type, "0" | "1" | "4" | "6" | "7" | "A") {
        errors.push("Tipo de documento de identidad must be 0, 1, 4, 6, 7, or A".to_owned());
    }
    if !identity_number.is_empty() && identity_number.len() > 18 {
        errors.push("Número de documento de identidad must be at most 18 characters".to_owned());
    }
    if identity_type == "1" && identity_number.len() != 8 {
        errors.push("DNI number must contain 8 characters".to_owned());
    }
    if identity_type == "6" && identity_number.len() != 11 {
        errors.push("RUC number must contain 11 characters".to_owned());
    }
    if !matches!(cell(row, 10), "MN" | "US") && !cell(row, 10).is_empty() {
        errors.push("Moneda must be MN or US".to_owned());
    }

    let amounts = [
        parse_amount(row, 11, "Base imponible", true, &mut errors),
        parse_amount(row, 12, "IGV", true, &mut errors),
        parse_amount(row, 13, "ICBPER", false, &mut errors),
        parse_amount(
            row,
            14,
            "Valor de las adquisiciones no gravadas",
            false,
            &mut errors,
        ),
        parse_amount(row, 15, "ISC", false, &mut errors),
        parse_amount(row, 17, "Otros tributos y cargos", false, &mut errors),
        parse_amount(row, 18, "Importe total", true, &mut errors),
        parse_amount(row, 21, "Importe detracción", false, &mut errors),
    ];
    let retention = parse_amount(row, 16, "Impuesto de Retención", false, &mut errors);
    if amounts.iter().all(Option::is_some) && retention.is_some() {
        let source_total = amounts[..6]
            .iter()
            .flatten()
            .try_fold(0i128, |total, amount| total.checked_add(*amount));
        let declared_total = amounts[6].unwrap_or_default();
        match source_total.and_then(|total| total.checked_sub(retention.unwrap_or_default())) {
            Some(source_total) if source_total != declared_total => {
                errors.push(
                    "purchase total plus retention must equal taxable and other amounts".to_owned(),
                );
            }
            None => errors.push("purchase amounts overflow the supported range".to_owned()),
            _ => {}
        }
    }

    let detraction_fields = [19, 20, 21, 22];
    let detraction_count = detraction_fields
        .iter()
        .filter(|index| !cell(row, **index).is_empty())
        .count();
    if detraction_count != 0 && detraction_count != detraction_fields.len() {
        errors.push("detracción requires certificate, date, amount, and code".to_owned());
    }
    validate_date(
        row,
        20,
        "Fecha de emisión de constancia de depósito de detracción",
        false,
        &mut errors,
    );
    if cell(row, 19).len() > 12 {
        errors.push("detracción certificate number must be at most 12 characters".to_owned());
    }
    if cell(row, 22).len() > 5 {
        errors.push("Código detracción must be at most 5 characters".to_owned());
    }

    match cell(row, 23) {
        "M" | "V" if !cell(row, 24).is_empty() => {
            errors.push("Tipo de cambio must be blank for M or V conversion".to_owned())
        }
        "M" | "V" => {}
        "C" => match crate::contabilidad::tipo_cambio::custom_rate_units(cell(row, 24)) {
            Ok(_) => {}
            _ => errors.push("C conversion requires a positive rate up to 9999.999999".to_owned()),
        },
        "" => {}
        _ => errors.push("Tipo de Conversión must be M, V, or C".to_owned()),
    }

    validate_reference_fields(row, &mut errors);
    if !matches!(cell(row, 33), "0" | "10" | "10.5" | "18") && !cell(row, 33).is_empty() {
        errors.push("Tasa IGV must be 0, 10, 10.5, or 18".to_owned());
    }
    for (index, name, max) in [
        (29, "cuenta por pagar", 12),
        (30, "cuenta de costo o gasto", 12),
        (31, "centro de costo", 6),
        (32, "anexo de referencia", 18),
        (34, "anexo de cuenta de costo o gasto", 18),
    ] {
        if cell(row, index).len() > max {
            errors.push(format!("{name} must be at most {max} characters"));
        }
    }
    errors
}

fn validate_reference_fields(row: &StringRecord, errors: &mut Vec<String>) {
    let indexes = [25, 26, 27, 28];
    let present = indexes
        .iter()
        .filter(|index| !cell(row, **index).is_empty())
        .count();
    if present != 0 && present != indexes.len() {
        errors.push(
            "document modification reference requires date, type, series, and number".to_owned(),
        );
    }
    validate_date(
        row,
        25,
        "Referencia del comprobante de pago que se modifica Fecha",
        false,
        errors,
    );
    if cell(row, 26).len() > 2 {
        errors.push("referenced document type must be at most 2 characters".to_owned());
    }
    if cell(row, 27).len() > 10 {
        errors.push("referenced document series must be at most 10 characters".to_owned());
    }
    if cell(row, 28).len() > 20 {
        errors.push("referenced document number must be at most 20 characters".to_owned());
    }
    if format!("{}-{}", cell(row, 27), cell(row, 28)).len() > 30 {
        errors.push(
            "referenced document series and number exceed CTDOCF's 30-character field".to_owned(),
        );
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

fn parse_amount(
    row: &StringRecord,
    index: usize,
    name: &str,
    required: bool,
    errors: &mut Vec<String>,
) -> Option<i128> {
    let value = cell(row, index);
    if value.is_empty() {
        if required {
            errors.push(format!("{name} is required"));
            return None;
        }
        return Some(0);
    }
    match cents(value) {
        Ok(amount) if amount >= 0 => Some(amount),
        Ok(_) => {
            errors.push(format!("{name} cannot be negative"));
            None
        }
        Err(_) => {
            errors.push(format!(
                "{name} must be a nonnegative amount with at most 2 decimals"
            ));
            None
        }
    }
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
        Self::read_data(&fs::read(path)?)
    }

    fn read_data(data: &[u8]) -> Result<Self, Box<dyn Error>> {
        let mut reader = ReaderBuilder::new().from_reader(data);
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

fn general_tables_with_purchase_defaults(
    tables: &TableCatalog,
) -> Result<PurchaseGeneralTables, Box<dyn Error>> {
    let defaults = [
        ("COM01", "Cuenta Compras MN"),
        ("COM02", "Cuenta Compras US"),
        ("COM03", "Cuenta contable de costo o gasto"),
    ];
    let mut writer = Writer::from_writer(Vec::new());
    let mut added = Vec::new();
    writer.write_record(["table", "code", "name"])?;
    for entry in &tables.entries {
        writer.write_record([&entry.table, &entry.code, &entry.description])?;
    }
    for (code, label) in defaults {
        if tables.contains("53", code) {
            continue;
        }
        let account = match code {
            "COM01" => first_default_payable_account(tables, "MN"),
            "COM02" => first_default_payable_account(tables, "US"),
            "COM03" => first_default_cost_account(tables),
            _ => return Err(format!("unknown CTMOVI61 default mapping {code}").into()),
        };
        let description = format!("         {account:<14}{label}");
        writer.write_record(["53", code, description.as_str()])?;
        added.push(("53", code));
    }
    writer.flush()?;
    Ok(PurchaseGeneralTables {
        csv: writer.into_inner()?,
        added,
    })
}

fn first_default_payable_account(tables: &TableCatalog, currency: &str) -> String {
    tables
        .entries("53")
        .find(|entry| {
            entry.code.starts_with("CTA") && field_chars(&entry.description, 0, 2) == currency
        })
        .map(|entry| field_chars(&entry.description, 9, 8))
        .unwrap_or_default()
}

fn first_default_cost_account(tables: &TableCatalog) -> String {
    tables
        .entries("59")
        .filter(|entry| entry.code.starts_with("CTA"))
        .map(|entry| field_chars(&entry.description, 0, 8))
        .find(|account| !account.is_empty())
        .unwrap_or_default()
}

struct PurchaseConfig {
    payable_mn: Option<String>,
    payable_us: Option<String>,
    cost_account: Option<String>,
    igv_account: Option<String>,
    isc_account: Option<String>,
    icbper_account: Option<String>,
    unaffected_account: Option<String>,
    retention_account: Option<String>,
    other_tax_account: Option<String>,
    detraction_account: Option<String>,
    detraction_document_type: Option<String>,
    detraction_side: Option<String>,
}

impl PurchaseConfig {
    fn load(
        tables: &TableCatalog,
        accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            payable_mn: configured_account(tables, "COM01")
                .or_else(|| first_payable_account(tables, accounts, "MN")),
            payable_us: configured_account(tables, "COM02")
                .or_else(|| first_payable_account(tables, accounts, "US")),
            cost_account: configured_account(tables, "COM03")
                .or_else(|| first_cost_account(tables, accounts)),
            igv_account: first_prefixed_account(tables, "IGV"),
            isc_account: first_prefixed_account(tables, "ISC"),
            icbper_account: first_prefixed_account(tables, "ICB"),
            unaffected_account: first_prefixed_account(tables, "ZIN"),
            retention_account: first_prefixed_account(tables, "CTIR15"),
            other_tax_account: first_prefixed_account(tables, "ZZOTR"),
            detraction_account: tables
                .get("53", "DETCTA")
                .map(|description| field_chars(description, 9, 12)),
            detraction_document_type: tables
                .get("53", "DETDOC")
                .map(|description| field_chars(description, 0, 2)),
            detraction_side: tables
                .get("53", "DETDOC")
                .map(|description| field_chars(description, 9, 1)),
        })
    }

    fn validate_purchase(
        &self,
        purchase: &PurchaseRow,
        source_row: usize,
        tables: &TableCatalog,
        accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    ) -> Result<(), Box<dyn Error>> {
        let row = &purchase.fields;
        let subjournal = cell(row, 0);
        if !tables.contains("02", subjournal) {
            return Err(
                format!("row {source_row}: unknown Table 02 subjournal {subjournal}").into(),
            );
        }
        let subjournal_mapping = tables
            .entries("53")
            .find(|entry| {
                entry.code.starts_with("SUB") && field_chars(&entry.description, 0, 4) == subjournal
            })
            .ok_or_else(|| {
                format!(
                    "row {source_row}: subjournal {subjournal} has no Table 53 purchase mapping"
                )
            })?;
        if purchase.no_credit_fiscal && field_chars(&subjournal_mapping.description, 59, 1) != "4" {
            return Err(format!(
                "row {source_row}: Sin Derecho a Crédito Fiscal requires Table 53 subjournal character 60 to be 4"
            )
            .into());
        }

        let document_type = cell(row, 5);
        if !tables.contains("06", document_type) {
            return Err(format!(
                "row {source_row}: unknown Table 06 document type {document_type}"
            )
            .into());
        }
        let document_config = tables
            .entries("53")
            .find(|entry| {
                entry.code.starts_with("DOC")
                    && field_chars(&entry.description, 0, 2) == document_type
            })
            .ok_or_else(|| format!("row {source_row}: document type {document_type} has no Table 53 purchase mapping"))?;
        let document_class = sunat_document_type(tables, document_type).unwrap_or_default();
        let has_reference = (25..=28).any(|index| !cell(row, index).is_empty());
        if matches!(document_class.as_str(), "07" | "08") && !has_reference {
            return Err(format!("row {source_row}: document type {document_type} requires a modified-document reference").into());
        }
        if !matches!(document_class.as_str(), "07" | "08") && has_reference {
            return Err(format!("row {source_row}: modified-document references are only valid for Table 06 types 07 and 08").into());
        }
        if has_reference {
            let reference_type = cell(row, 26);
            if !tables.contains("06", reference_type)
                || !tables.entries("53").any(|entry| {
                    entry.code.starts_with("DOC")
                        && field_chars(&entry.description, 0, 2) == reference_type
                })
            {
                return Err(format!("row {source_row}: referenced document type {reference_type} is not configured in Tables 06 and 53").into());
            }
            if matches!(
                sunat_document_type(tables, reference_type).as_deref(),
                Some("07" | "08")
            ) {
                return Err(format!(
                    "row {source_row}: referenced document type cannot itself be 07 or 08"
                )
                .into());
            }
        }
        let side = field_chars(&document_config.description, 9, 1);
        if !matches!(side.as_str(), "D" | "H") {
            return Err(format!(
                "row {source_row}: Table 53 document type {document_type} has no D/H nature"
            )
            .into());
        }

        let currency = cell(row, 10);
        if !tables.contains("03", currency) {
            return Err(format!("row {source_row}: unknown Table 03 currency {currency}").into());
        }
        let payable = match (currency, cell(row, 29)) {
            ("MN", "") => self.payable_mn.as_deref().unwrap_or_default(),
            ("US", "") => self.payable_us.as_deref().unwrap_or_default(),
            (_, selected) => selected,
        };
        if payable.is_empty() {
            return Err(format!(
                "row {source_row}: no Table 53 payable account is configured for {currency}"
            )
            .into());
        }
        if !is_table53_account(tables, payable, currency) {
            return Err(format!("row {source_row}: payable account {payable} is not a Table 53 CTA account for {currency}").into());
        }
        require_posting_account(accounts, payable, source_row, "payable")?;

        let base = amount(row, 11)?;
        let igv = amount(row, 12)?;
        let expense_amount = if purchase.no_credit_fiscal {
            base.checked_add(igv)
                .ok_or_else(|| format!("row {source_row}: purchase amounts overflow"))?
        } else {
            base
        };
        if expense_amount > 0 {
            let expense = if cell(row, 30).is_empty() {
                self.cost_account.as_deref().unwrap_or_default()
            } else {
                cell(row, 30)
            };
            if expense.is_empty() {
                return Err(
                    format!("row {source_row}: no Table 59 cost account is configured").into(),
                );
            }
            if !is_table59_account(tables, expense) {
                return Err(format!(
                    "row {source_row}: cost account {expense} is not a Table 59 CTA account"
                )
                .into());
            }
            require_posting_account(accounts, expense, source_row, "cost")?;
        }
        if !cell(row, 31).is_empty() && !tables.contains("05", cell(row, 31)) {
            return Err(format!(
                "row {source_row}: unknown Table 05 cost center {}",
                cell(row, 31)
            )
            .into());
        }
        if amount(row, 14)? > 0
            && !purchase.inaffected_center.is_empty()
            && !tables.contains("05", &purchase.inaffected_center)
        {
            return Err(format!(
                "row {source_row}: unknown Table 05 inaffected cost center {}",
                purchase.inaffected_center
            )
            .into());
        }

        for (index, account, role) in [
            (12, self.igv_account.as_deref(), "IGV"),
            (13, self.icbper_account.as_deref(), "ICBPER"),
            (15, self.isc_account.as_deref(), "ISC"),
            (16, self.retention_account.as_deref(), "retention"),
            (17, self.other_tax_account.as_deref(), "other tax"),
        ] {
            if index == 12 && purchase.no_credit_fiscal {
                continue;
            }
            if amount(row, index)? > 0 {
                let account = account
                    .filter(|account| !account.is_empty())
                    .ok_or_else(|| {
                        format!("row {source_row}: Table 53 has no account configured for {role}")
                    })?;
                require_posting_account(accounts, account, source_row, role)?;
            }
        }
        if amount(row, 14)? > 0 {
            let unaffected = if purchase.recovered_layout {
                if purchase.inaffected_account.is_empty() {
                    return Err(format!(
                        "row {source_row}: Valor de las adquisiciones no gravadas requires Número de cuenta contable Inafecta"
                    )
                    .into());
                }
                purchase.inaffected_account.as_str()
            } else {
                self.unaffected_account.as_deref().unwrap_or_default()
            };
            if unaffected.is_empty() {
                return Err(format!(
                    "row {source_row}: Table 53 has no account configured for inaffected purchases"
                )
                .into());
            }
            require_posting_account(accounts, unaffected, source_row, "inaffected")?;
        }
        if amount(row, 21)? > 0 {
            let account = self.detraction_account.as_deref().unwrap_or_default();
            if account.is_empty() {
                return Err(format!("row {source_row}: Table 53 DETCTA is not configured").into());
            }
            require_posting_account(accounts, account, source_row, "detraction")?;
            let document_type = self.detraction_document_type.as_deref().unwrap_or_default();
            let detraction_side = self.detraction_side.as_deref().unwrap_or_default();
            if document_type.is_empty() || !matches!(detraction_side, "D" | "H") {
                return Err(format!(
                    "row {source_row}: Table 53 DETDOC must define a document type and D/H side"
                )
                .into());
            }
            if !tables.contains("28", cell(row, 22)) {
                return Err(format!(
                    "row {source_row}: unknown Table 28 detraction code {}",
                    cell(row, 22)
                )
                .into());
            }
        }
        Ok(())
    }
}

fn configured_account(tables: &TableCatalog, key: &str) -> Option<String> {
    let configured = tables.get("53", key)?;
    Some(field_chars(configured, 9, 12))
}

fn first_payable_account(
    tables: &TableCatalog,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    currency: &str,
) -> Option<String> {
    tables.entries("53").find_map(|entry| {
        if !entry.code.starts_with("CTA") || field_chars(&entry.description, 0, 2) != currency {
            return None;
        }
        let account = field_chars(&entry.description, 9, 12);
        account_is_postable(accounts, &account).then_some(account)
    })
}

fn first_cost_account(
    tables: &TableCatalog,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Option<String> {
    tables.entries("59").find_map(|entry| {
        if !entry.code.starts_with("CTA") {
            return None;
        }
        let account = field_chars(&entry.description, 0, 12);
        account_is_postable(accounts, &account).then_some(account)
    })
}

fn first_prefixed_account(tables: &TableCatalog, prefix: &str) -> Option<String> {
    tables
        .entries("53")
        .find(|entry| entry.code.starts_with(prefix))
        .map(|entry| field_chars(&entry.description, 9, 12))
        .filter(|account| !account.is_empty())
}

fn is_table53_account(tables: &TableCatalog, account: &str, currency: &str) -> bool {
    tables.entries("53").any(|entry| {
        entry.code.starts_with("CTA")
            && field_chars(&entry.description, 0, 2) == currency
            && field_chars(&entry.description, 9, 12) == account
    })
}

fn is_table59_account(tables: &TableCatalog, account: &str) -> bool {
    tables.entries("59").any(|entry| {
        entry.code.starts_with("CTA") && field_chars(&entry.description, 0, 12) == account
    })
}

fn account_is_postable(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
) -> bool {
    accounts.get(account).is_some_and(|settings| {
        settings.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::X
    })
}

fn require_posting_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
    source_row: usize,
    role: &str,
) -> Result<(), Box<dyn Error>> {
    if !account_is_postable(accounts, account) {
        return Err(format!(
            "row {source_row}: {role} account {account} is missing or a title account"
        )
        .into());
    }
    Ok(())
}

fn sunat_document_type(tables: &TableCatalog, code: &str) -> Option<String> {
    tables
        .get("06", code)
        .map(|description| field_chars(description, 58, 2))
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

fn write_voucher_rows(
    writer: &mut Writer<Vec<u8>>,
    purchase: &PurchaseRow,
    source_row: usize,
    config: &PurchaseConfig,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    tables: &TableCatalog,
) -> Result<Option<u16>, Box<dyn Error>> {
    let currency = cell(purchase, 10);
    let document_type = cell(purchase, 5);
    let document_nature = tables
        .entries("53")
        .find(|entry| {
            entry.code.starts_with("DOC") && field_chars(&entry.description, 0, 2) == document_type
        })
        .map(|entry| field_chars(&entry.description, 9, 1))
        .ok_or_else(|| {
            format!("row {source_row}: missing Table 53 nature for document type {document_type}")
        })?;
    let payable_account = match (currency, cell(purchase, 29)) {
        ("MN", "") => config.payable_mn.as_deref().unwrap_or_default(),
        ("US", "") => config.payable_us.as_deref().unwrap_or_default(),
        (_, selected) => selected,
    };
    let payable_settings = accounts
        .get(payable_account)
        .ok_or_else(|| format!("row {source_row}: unknown payable account {payable_account}"))?;
    if !cell(purchase, 32).is_empty() && payable_settings.reference_annex_type.is_empty() {
        return Err(format!(
            "row {source_row}: payable account {payable_account} does not accept a reference annex"
        )
        .into());
    }
    let payable_side = if document_nature == "H" { "H" } else { "D" };
    let contra_side = side_opposite(payable_side);
    let voucher_date = normalized_date(cell(purchase, 2))?;
    let document_date = normalized_date(cell(purchase, 3))?;
    let due_date = if cell(purchase, 4).is_empty() {
        voucher_date.clone()
    } else {
        normalized_date(cell(purchase, 4))?
    };
    let payable_ref_type = payable_settings.reference_annex_type.as_str();
    let payable_annex_type = payable_settings.annex_type.as_str();
    let vendor_annex = cell(purchase, 8);
    let reference_annex = cell(purchase, 32);
    let center = cell(purchase, 31);
    let inaffected_center = if purchase.inaffected_center.is_empty() {
        center
    } else {
        &purchase.inaffected_center
    };
    let name = truncate_chars(cell(purchase, 9), 40);
    let context = VoucherContext {
        subjournal: cell(purchase, 0),
        voucher: cell(purchase, 1),
        voucher_date: &voucher_date,
        currency,
        description: &name,
        conversion_kind: cell(purchase, 23),
        custom_rate: cell(purchase, 24),
        document_type,
        document_number: cell(purchase, 6),
        document_date: &document_date,
        due_date: &due_date,
        igv_rate: cell(purchase, 33),
        vendor_annex,
        reference_annex,
        center,
        inaffected_center,
        payable_annex_type,
        payable_ref_type,
        detraction_code: cell(purchase, 22),
        detraction_certificate: cell(purchase, 19),
        detraction_date: if cell(purchase, 20).is_empty() {
            "".to_owned()
        } else {
            normalized_date(cell(purchase, 20))?
        },
        detraction_document_type: config
            .detraction_document_type
            .as_deref()
            .unwrap_or_default(),
        expense_annex: cell(purchase, 34),
        tables,
    };

    let mut lines = Vec::new();
    if amount(purchase, 12)? > 0 && !purchase.no_credit_fiscal {
        lines.push(posting_line(
            config.igv_account.as_deref().unwrap_or_default(),
            contra_side,
            cell(purchase, 12),
            LineKind::Igv,
        ));
    }
    lines.push(posting_line(
        payable_account,
        payable_side,
        cell(purchase, 18),
        LineKind::Payable,
    ));
    if amount(purchase, 21)? > 0 {
        lines.push(posting_line(
            config.detraction_account.as_deref().unwrap_or_default(),
            config.detraction_side.as_deref().unwrap_or_default(),
            cell(purchase, 21),
            LineKind::Detraction,
        ));
        lines.push(posting_line(
            payable_account,
            side_opposite(config.detraction_side.as_deref().unwrap_or_default()),
            cell(purchase, 21),
            LineKind::Payable,
        ));
    }
    let base_amount = amount(purchase, 11)?;
    let igv_amount = amount(purchase, 12)?;
    let expense_total = if purchase.no_credit_fiscal {
        base_amount
            .checked_add(igv_amount)
            .ok_or_else(|| format!("row {source_row}: purchase amounts overflow"))?
    } else {
        base_amount
    };
    let calculated_expense_amount = purchase.no_credit_fiscal.then(|| money(expense_total));
    let expense_amount = calculated_expense_amount
        .as_deref()
        .unwrap_or_else(|| cell(purchase, 11));
    if expense_total > 0 {
        let expense_account = if cell(purchase, 30).is_empty() {
            config.cost_account.as_deref().unwrap_or_default()
        } else {
            cell(purchase, 30)
        };
        lines.push(posting_line(
            expense_account,
            contra_side,
            expense_amount,
            LineKind::Cost,
        ));
    }
    if amount(purchase, 14)? > 0 {
        let inaffected_account = if purchase.recovered_layout {
            purchase.inaffected_account.as_str()
        } else {
            config.unaffected_account.as_deref().unwrap_or_default()
        };
        lines.push(posting_line(
            inaffected_account,
            contra_side,
            cell(purchase, 14),
            LineKind::Unaffected,
        ));
    }
    for (index, account, role) in [
        (15, config.isc_account.as_deref().unwrap_or_default(), "ISC"),
        (
            13,
            config.icbper_account.as_deref().unwrap_or_default(),
            "ICBPER",
        ),
        (
            16,
            config.retention_account.as_deref().unwrap_or_default(),
            "retention",
        ),
        (
            17,
            config.other_tax_account.as_deref().unwrap_or_default(),
            "other tax",
        ),
    ] {
        if amount(purchase, index)? == 0 {
            continue;
        }
        let kind = if role == "retention" {
            LineKind::Retention
        } else {
            LineKind::Related
        };
        let side = if role == "retention" {
            payable_side
        } else {
            contra_side
        };
        lines.push(posting_line(account, side, cell(purchase, index), kind));
    }
    let reference_sequence = if cell(purchase, 25).is_empty() {
        None
    } else {
        let sequence = lines
            .iter()
            .position(|line| line.kind == LineKind::Payable)
            .ok_or("purchase reference has no payable detail")?
            + 1;
        Some(u16::try_from(sequence).map_err(|_| "purchase detail sequence exceeds CTDOCF")?)
    };
    for line in lines {
        write_detail_line(writer, &context, line, accounts, source_row)?;
    }
    Ok(reference_sequence)
}

struct VoucherContext<'a> {
    subjournal: &'a str,
    voucher: &'a str,
    voucher_date: &'a str,
    currency: &'a str,
    description: &'a str,
    conversion_kind: &'a str,
    custom_rate: &'a str,
    document_type: &'a str,
    document_number: &'a str,
    document_date: &'a str,
    due_date: &'a str,
    igv_rate: &'a str,
    vendor_annex: &'a str,
    reference_annex: &'a str,
    center: &'a str,
    inaffected_center: &'a str,
    payable_annex_type: &'a str,
    payable_ref_type: &'a str,
    detraction_code: &'a str,
    detraction_certificate: &'a str,
    detraction_date: String,
    detraction_document_type: &'a str,
    expense_annex: &'a str,
    tables: &'a TableCatalog,
}

struct PostingLine<'a> {
    account: &'a str,
    side: &'a str,
    amount: &'a str,
    kind: LineKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Payable,
    Cost,
    Unaffected,
    Igv,
    Related,
    Retention,
    Detraction,
}

fn posting_line<'a>(
    account: &'a str,
    side: &'a str,
    amount: &'a str,
    kind: LineKind,
) -> PostingLine<'a> {
    PostingLine {
        account,
        side,
        amount,
        kind,
    }
}

fn write_detail_line(
    writer: &mut Writer<Vec<u8>>,
    context: &VoucherContext<'_>,
    line: PostingLine<'_>,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    source_row: usize,
) -> Result<(), Box<dyn Error>> {
    let settings = accounts.get(line.account).ok_or_else(|| {
        format!(
            "row {source_row}: unknown {} account {}",
            line_role(line.kind),
            line.account
        )
    })?;
    if !matches!(line.side, "D" | "H") {
        return Err(format!("row {source_row}: invalid posting side {}", line.side).into());
    }
    let annex = match line.kind {
        LineKind::Payable => context.vendor_annex,
        LineKind::Cost => context.expense_annex,
        LineKind::Detraction | LineKind::Igv | LineKind::Related | LineKind::Retention => {
            if settings.annex_type.is_empty() {
                ""
            } else if settings.annex_type == context.payable_annex_type {
                context.vendor_annex
            } else {
                return Err(format!("row {source_row}: {} account {} uses annex type {}, which the purchase row cannot supply", line_role(line.kind), line.account, settings.annex_type).into());
            }
        }
        LineKind::Unaffected => {
            if settings.annex_type.is_empty() {
                ""
            } else if settings.annex_type == context.payable_annex_type {
                context.vendor_annex
            } else {
                return Err(format!("inaffected account {} uses annex type {}, which the purchase row cannot supply", line.account, settings.annex_type).into());
            }
        }
    };
    let reference_annex = if settings.reference_annex_type.is_empty() {
        ""
    } else if settings.reference_annex_type == context.payable_ref_type {
        context.reference_annex
    } else {
        return Err(format!("row {source_row}: account {} uses reference-annex type {}, which the purchase row cannot supply", line.account, settings.reference_annex_type).into());
    };
    let source_center = if line.kind == LineKind::Unaffected {
        context.inaffected_center
    } else {
        context.center
    };
    let cost_center = if settings.requires_cost_center {
        if source_center.is_empty() {
            return Err(format!(
                "row {source_row}: account {} requires a cost center",
                line.account
            )
            .into());
        }
        source_center
    } else {
        ""
    };
    let force_document = matches!(line.kind, LineKind::Payable | LineKind::Detraction);
    let include_due_date = force_document
        || line.kind == LineKind::Igv
        || settings.requires_document_reference
        || settings.requires_due_date;
    let (document_type, document_number, document_date) =
        if force_document || settings.requires_document_reference {
            match line.kind {
                LineKind::Detraction => (
                    context.detraction_document_type,
                    context.detraction_certificate,
                    context.detraction_date.as_str(),
                ),
                _ => (
                    context.document_type,
                    context.document_number,
                    context.document_date,
                ),
            }
        } else {
            ("", "", "")
        };
    if settings.requires_document_reference && document_type.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a document reference",
            line.account
        )
        .into());
    }
    if settings.requires_due_date && context.due_date.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a due date",
            line.account
        )
        .into());
    }
    if !settings.annex_type.is_empty() && annex.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires an annex",
            line.account
        )
        .into());
    }
    if !settings.reference_annex_type.is_empty() && reference_annex.is_empty() {
        return Err(format!(
            "row {source_row}: account {} requires a reference annex",
            line.account
        )
        .into());
    }

    let mut output = vec![String::new(); carga_csv::INPUT_HEADERS.len()];
    output[0] = context.subjournal.to_owned();
    output[1] = context.voucher.to_owned();
    output[2] = context.voucher_date.to_owned();
    output[3] = context.currency.to_owned();
    output[4] = context.description.to_owned();
    if context.conversion_kind == "C" {
        output[5] = context.custom_rate.to_owned();
    }
    output[6] = context.conversion_kind.to_owned();
    output[7] = "S".to_owned();
    output[9] = line.account.to_owned();
    output[10] = annex.to_owned();
    output[11] = cost_center.to_owned();
    output[12] = line.side.to_owned();
    output[13] = line.amount.to_owned();
    output[16] = document_type.to_owned();
    output[17] = document_number.to_owned();
    output[18] = document_date.to_owned();
    output[19] = if include_due_date {
        context.due_date.to_owned()
    } else {
        String::new()
    };
    output[21] = truncate_chars(context.description, 30);
    output[22] = reference_annex.to_owned();
    output[39] = context.igv_rate.to_owned();
    if settings.tax_rate_type == Some(crate::contabilidad::plan_de_cuentas::TipoTasaCuenta::Uno)
        && !context.detraction_code.is_empty()
    {
        output[33] = context.detraction_code.to_owned();
        output[34] = table28_rate(context.tables, context.detraction_code)?;
    }
    writer.write_record(output)?;
    Ok(())
}

fn table28_rate(tables: &TableCatalog, code: &str) -> Result<String, Box<dyn Error>> {
    let description = tables
        .get("28", code)
        .ok_or_else(|| format!("unknown Table 28 detraction code {code}"))?;
    let rate = field_chars(description, 55, 5);
    if rate.is_empty() {
        return Err(format!(
            "Table 28 detraction code {code} has no rate in TDESCRI characters 56–60"
        )
        .into());
    }
    Ok(rate)
}

fn line_role(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Payable => "payable",
        LineKind::Cost => "cost",
        LineKind::Unaffected => "inaffected",
        LineKind::Igv => "IGV",
        LineKind::Related => "tax",
        LineKind::Retention => "retention",
        LineKind::Detraction => "detraction",
    }
}

fn truncate_chars(value: &str, maximum: usize) -> String {
    value.chars().take(maximum).collect()
}

fn cell(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default().trim()
}
