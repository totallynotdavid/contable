use crate::vouchers::cents;
use csv::{ReaderBuilder, StringRecord, Trim, Writer};
use std::{collections::HashSet, error::Error, io::Write, path::Path};
use time::{Date, format_description::parse_borrowed};

const HEADERS: [&str; 36] = [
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

pub fn plantilla(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn validar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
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
        return Err("CTMOVI61 CSV header must match `contable ctmovi61 plantilla`".into());
    }

    let rows = reader.records().take(2001).collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Err("CTMOVI61 CSV has no purchase rows".into());
    }
    if rows.len() > 2000 {
        return Err("CTMOVI61 accepts at most 2000 purchase vouchers per block".into());
    }

    let mut seen = HashSet::new();
    let mut invalid_rows = 0;
    let mut writer = Writer::from_writer(out);
    writer.write_record(["source_row", "subjournal", "voucher", "status", "errors"])?;
    for (index, row) in rows.iter().enumerate() {
        let source_row = index + 2;
        let subjournal = cell(row, 0);
        let voucher = cell(row, 1);
        let mut errors = validate_row(row);
        if !subjournal.is_empty()
            && !voucher.is_empty()
            && !seen.insert((subjournal.to_owned(), voucher.to_owned()))
        {
            errors.push("duplicate subjournal and voucher".to_owned());
        }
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
        (17, "Importe total"),
        (22, "Tipo de Conversión"),
        (34, "Tasa IGV"),
    ] {
        if cell(row, index).is_empty() {
            errors.push(format!("{name} is required"));
        }
    }

    let subjournal = cell(row, 0);
    if !subjournal.is_empty() && subjournal.len() > 2 {
        errors.push("SubDiario must be at most 2 characters".to_owned());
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
        parse_amount(row, 16, "Otros tributos y cargos", false, &mut errors),
        parse_amount(row, 17, "Importe total", true, &mut errors),
        parse_amount(row, 20, "Importe detracción", false, &mut errors),
    ];
    if amounts.iter().all(Option::is_some) {
        let source_total = amounts[..6]
            .iter()
            .flatten()
            .try_fold(0i128, |total, amount| total.checked_add(*amount));
        let declared_total = amounts[6].unwrap_or_default();
        match source_total {
            Some(source_total) if source_total != declared_total => {
                errors.push("taxable and other amounts must sum to Importe total".to_owned());
            }
            None => errors.push("purchase amounts overflow the supported range".to_owned()),
            _ => {}
        }
    }

    let detraction_fields = [18, 19, 20, 21];
    let detraction_count = detraction_fields
        .iter()
        .filter(|index| !cell(row, **index).is_empty())
        .count();
    if detraction_count != 0 && detraction_count != detraction_fields.len() {
        errors.push("detracción requires certificate, date, amount, and code".to_owned());
    }
    validate_date(
        row,
        19,
        "Fecha de emisión de constancia de depósito de detracción",
        false,
        &mut errors,
    );
    if cell(row, 18).len() > 12 {
        errors.push("detracción certificate number must be at most 12 characters".to_owned());
    }
    if cell(row, 21).len() > 5 {
        errors.push("Código detracción must be at most 5 characters".to_owned());
    }

    match cell(row, 22) {
        "M" | "V" if !cell(row, 23).is_empty() => {
            errors.push("Tipo de cambio must be blank for M or V conversion".to_owned())
        }
        "M" | "V" => {}
        "C" => match parse_rate(cell(row, 23)) {
            Some(rate) if rate > 0 && rate <= 9_999_999_999 => {}
            _ => errors.push("C conversion requires a positive rate up to 9999.999999".to_owned()),
        },
        "" => {}
        _ => errors.push("Tipo de Conversión must be M, V, or C".to_owned()),
    }

    validate_reference_fields(row, &mut errors);
    if !matches!(cell(row, 34), "0" | "10" | "10.5" | "18") && !cell(row, 34).is_empty() {
        errors.push("Tasa IGV must be 0, 10, 10.5, or 18".to_owned());
    }
    if !cell(row, 35).is_empty() && !cell(row, 35).eq_ignore_ascii_case("S") {
        errors.push("Sin Derecho a Crédito Fiscal must be blank or S".to_owned());
    }
    for (index, name, max) in [
        (28, "cuenta por pagar", 8),
        (29, "cuenta de costo o gasto", 8),
        (30, "centro de costo", 6),
        (31, "cuenta inafecta", 8),
        (32, "centro de costo inafecta", 6),
        (33, "anexo de referencia", 18),
    ] {
        if cell(row, index).len() > max {
            errors.push(format!("{name} must be at most {max} characters"));
        }
    }
    errors
}

fn validate_reference_fields(row: &StringRecord, errors: &mut Vec<String>) {
    let indexes = [24, 25, 26, 27];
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
        24,
        "Referencia del comprobante de pago que se modifica Fecha",
        false,
        errors,
    );
    if cell(row, 25).len() > 2 {
        errors.push("referenced document type must be at most 2 characters".to_owned());
    }
    if cell(row, 26).len() > 20 {
        errors.push("referenced document series must be at most 20 characters".to_owned());
    }
    if cell(row, 27).len() > 20 {
        errors.push("referenced document number must be at most 20 characters".to_owned());
    }
    if format!("{} - {}", cell(row, 26), cell(row, 27)).len() > 20 {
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

fn parse_rate(value: &str) -> Option<u64> {
    let (whole, fractional) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || whole.len() > 4
        || fractional.len() > 6
        || (value.ends_with('.') && fractional.is_empty())
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fractional.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<u64>().ok()?;
    let fraction = if fractional.is_empty() {
        0
    } else {
        fractional.parse::<u64>().ok()? * 10u64.pow((6 - fractional.len()) as u32)
    };
    whole.checked_mul(1_000_000)?.checked_add(fraction)
}

fn cell(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default().trim()
}
