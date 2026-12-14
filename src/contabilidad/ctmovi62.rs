use crate::vouchers::cents;
use csv::{ReaderBuilder, StringRecord, Trim, Writer};
use std::{collections::HashSet, error::Error, io::Write, path::Path};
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
            errors.push("duplicate subjournal and voucher in CSV".to_owned());
        }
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
        "C" => match parse_rate(cell(row, 21)) {
            Some(rate) if rate > 0 && rate <= 9_999_999_999 => {}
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
    let document_type = cell(row, 5);
    if matches!(document_type, "07" | "08") && present != indexes.len() {
        errors.push(
            "document types 07 and 08 require all modified-document reference fields".to_owned(),
        );
    } else if !matches!(document_type, "07" | "08") && present != 0 {
        errors.push(
            "modified-document references are only accepted for document types 07 and 08"
                .to_owned(),
        );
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

fn legacy_len(value: &str) -> usize {
    value.encode_utf16().count()
}

fn cell(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default().trim()
}
