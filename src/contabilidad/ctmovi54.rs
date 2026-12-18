use super::comprobantes::carga_csv::{
    self, CTMOVI32_METADATA_HEADERS, CTMOVI54_DETAIL_METADATA_HEADERS, Numbering, Outputs, Sources,
};
use crate::{
    contabilidad::importes::cents,
    contabilidad::{anexos, tipo_cambio},
};
use csv::{ReaderBuilder, StringRecord, Trim, Writer};
use std::{error::Error, fs, io::Write, path::Path};
use time::{Date, format_description::parse_borrowed};

const HEADERS: [&str; 42] = [
    "Sub Diario",
    "Número de Comprobante",
    "Fecha de Comprobante",
    "Código de Moneda",
    "Glosa Principal",
    "Tipo de Cambio",
    "Tipo de Conversión",
    "Flag de Conversión de Moneda",
    "Fecha Tipo de Cambio",
    "Código de proveedor",
    "Cuenta Contable",
    "Código de Anexo",
    "Código de Centro de Costo",
    "Debe / Haber",
    "Adquisiciones Gravadas Soles",
    "Adquisiciones Gravadas Dólares",
    "Importe no gravado Soles o Dólares",
    "Tipo de Documento",
    "Número de Documento",
    "Fecha de Documento",
    "Fecha de Vencimiento",
    "Código de Área",
    "Glosa Detalle",
    "Código de Anexo Auxiliar",
    "Medio de Pago",
    "Tipo de Documento de Referencia",
    "Número de Documento de Referencia",
    "Fecha Documento de Referencia",
    "Nro. Maq. Registradora Tipo Doc. Ref.",
    "Base Imponible Documento Referencia",
    "IGV Documento Provisión",
    "Tipo Referencia en estado MQ",
    "Numero Serie Caja Registradora",
    "Fecha de Operación",
    "Tipo de Tasa",
    "Tasa Detracción/Percepción",
    "Importe Base Detracción/Percepción dólares",
    "Importe Base Detracción/Percepción Soles",
    "Tipo Cambio para F",
    "Tasa IGV",
    "Columna Registro Compras",
    "Excluir del Registro de Compras",
];

const MAX_AMOUNT_CENTS: i128 = 9_999_999_999_999;

struct Prepared {
    input: Vec<u8>,
    issues: Vec<RowIssue>,
}

struct RowIssue {
    source_row: usize,
    subjournal: String,
    voucher: String,
    errors: Vec<String>,
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

pub fn validar(
    input_path: &Path,
    numbering: Numbering,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(input_path, rate_selection, sources.annexes)?;
    if !prepared.issues.is_empty() {
        write_validation_issues(&prepared.issues, &mut out)?;
        return Err(format!(
            "CTMOVI54 found {} invalid purchase row(s)",
            prepared.issues.len()
        )
        .into());
    }
    carga_csv::validar_desde_entrada(
        sources,
        numbering,
        &prepared.input,
        &[input_path],
        &[],
        &mut out,
    )
}

pub fn importar(
    input_path: &Path,
    numbering: Numbering,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(input_path, rate_selection, sources.annexes)?;
    if !prepared.issues.is_empty() {
        write_validation_issues(&prepared.issues, &mut out)?;
        return Err(format!(
            "CTMOVI54 found {} invalid purchase row(s)",
            prepared.issues.len()
        )
        .into());
    }
    carga_csv::importar_desde_entrada(
        sources,
        numbering,
        &prepared.input,
        &[input_path],
        &[],
        outputs,
        &mut out,
    )
}

fn preparar(
    input_path: &Path,
    rate_selection: Option<&str>,
    annexes_path: Option<&Path>,
) -> Result<Prepared, Box<dyn Error>> {
    if let Some(selection) = rate_selection
        && !matches!(selection, "buy" | "sell")
    {
        return Err("F conversion rate selection must be buy or sell".into());
    }
    let mut reader = ReaderBuilder::new()
        .trim(Trim::All)
        .flexible(false)
        .from_path(input_path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(HEADERS) {
        return Err("CTMOVI54 CSV header must match `contable ctmovi54 plantilla`".into());
    }
    let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        return Err("CTMOVI54 CSV has no voucher details".into());
    }
    let mut row_errors = validate_suppliers(&rows, annexes_path)?;

    let mut writer = Writer::from_writer(Vec::new());
    let mut output_headers = carga_csv::INPUT_HEADERS.to_vec();
    output_headers.extend(CTMOVI32_METADATA_HEADERS);
    output_headers.extend(CTMOVI54_DETAIL_METADATA_HEADERS);
    writer.write_record(output_headers)?;

    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        match map_row(row, row_number, rate_selection) {
            Ok(values) => writer.write_record(values)?,
            Err(error) => row_errors[index].push(error.to_string()),
        }
    }
    writer.flush()?;
    let issues = rows
        .iter()
        .zip(row_errors)
        .enumerate()
        .filter_map(|(index, (row, errors))| {
            (!errors.is_empty()).then(|| RowIssue {
                source_row: index + 2,
                subjournal: cell(row, 0).to_owned(),
                voucher: cell(row, 1).to_owned(),
                errors,
            })
        })
        .collect();
    Ok(Prepared {
        input: writer.into_inner()?,
        issues,
    })
}

fn write_validation_issues(issues: &[RowIssue], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    writer.write_record(["source_row", "subjournal", "voucher", "status", "errors"])?;
    for issue in issues {
        writer.write_record([
            issue.source_row.to_string(),
            issue.subjournal.clone(),
            issue.voucher.clone(),
            "invalid".to_owned(),
            issue.errors.join("; "),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_suppliers(
    rows: &[StringRecord],
    annexes_path: Option<&Path>,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut row_errors = vec![Vec::new(); rows.len()];
    let mut suppliers = None;
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        let supplier = cell(row, 9);
        let excluded = cell(row, 41);
        if !matches!(excluded, "" | "S") {
            row_errors[index].push(format!(
                "row {row_number}: Excluir del Registro de Compras must be blank or S"
            ));
        }
        if cell(row, 40) != "1" && cell(row, 40) != "2" {
            row_errors[index].push(format!(
                "row {row_number}: Columna Registro Compras must be 1 or 2"
            ));
        }
        if excluded == "S" {
            if !supplier.is_empty() {
                row_errors[index].push(format!(
                    "row {row_number}: excluded purchase rows must have an empty supplier code"
                ));
            }
            continue;
        }
        if supplier.is_empty() {
            row_errors[index].push(format!(
                "row {row_number}: Código de proveedor is required for purchase-register rows"
            ));
            continue;
        }
        let annexes_path = annexes_path.ok_or(
            "supplier codes require the ANNEXES CSV so CTMOVI54 can verify provider type P",
        )?;
        if suppliers.is_none() {
            let data = fs::read(annexes_path)?;
            suppliers = Some(anexos::load_names(&data, "P")?);
        }
        if !suppliers
            .as_ref()
            .is_some_and(|suppliers| suppliers.contains_key(supplier))
        {
            row_errors[index].push(format!(
                "row {row_number}: supplier annex {supplier} is missing or is not type P"
            ));
        }
    }
    Ok(row_errors)
}

fn map_row(
    row: &StringRecord,
    row_number: usize,
    rate_selection: Option<&str>,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut errors = Vec::new();
    let subjournal = cell(row, 0);
    let voucher = cell(row, 1);
    let currency = cell(row, 3);
    let conversion_kind = cell(row, 6);
    let conversion_flag = cell(row, 7);
    let currency_valid = matches!(currency, "MN" | "US");
    if subjournal.is_empty() || subjournal.chars().count() > 4 {
        errors.push(format!(
            "row {row_number}: Sub Diario must contain 1 to 4 characters"
        ));
    }
    if voucher.is_empty() {
        errors.push(format!(
            "row {row_number}: Número de Comprobante is required"
        ));
    }
    if !currency_valid {
        errors.push(format!(
            "row {row_number}: Código de Moneda must be MN or US"
        ));
    }
    let date = collect_validation(
        required_date(row, 2, "Fecha de Comprobante", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    let description = cell(row, 4);
    collect_validation(
        validate_text(description, "Glosa Principal", 40, true, row_number),
        &mut errors,
    );
    let conversion_kind_valid = matches!(conversion_kind, "C" | "M" | "V" | "F");
    if !conversion_kind_valid {
        errors.push(format!(
            "row {row_number}: Tipo de Conversión must be C, M, V, or F"
        ));
    }
    let conversion_flag_valid = matches!(conversion_flag, "S" | "N");
    if !conversion_flag_valid {
        errors.push(format!(
            "row {row_number}: Flag de Conversión de Moneda must be S or N"
        ));
    }
    if conversion_kind == "C" {
        collect_validation(
            parse_rate(cell(row, 5), "Tipo de Cambio", row_number, true),
            &mut errors,
        );
    }
    let conversion_date = collect_validation(
        optional_date(row, 8, "Fecha Tipo de Cambio", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    let f_rate_field = cell(row, 38);
    let f_rate_field_valid = matches!(f_rate_field, "" | "-" | "M" | "V");
    if !f_rate_field_valid {
        errors.push(format!(
            "row {row_number}: Tipo Cambio para F must be blank, M, or V"
        ));
    }
    if conversion_flag == "S" && conversion_kind == "F" {
        if cell(row, 8).is_empty() {
            errors.push(format!(
                "row {row_number}: Fecha Tipo de Cambio is required for F conversion"
            ));
        }
    }

    let account = cell(row, 10);
    collect_validation(
        validate_text(account, "Cuenta Contable", 12, true, row_number),
        &mut errors,
    );
    let side = cell(row, 13);
    if !matches!(side, "D" | "H") {
        errors.push(format!("row {row_number}: Debe / Haber must be D or H"));
    }
    let taxed_mn = collect_validation(
        required_amount(row, 14, "Adquisiciones Gravadas Soles", row_number),
        &mut errors,
    );
    let taxed_us = collect_validation(
        required_amount(row, 15, "Adquisiciones Gravadas Dólares", row_number),
        &mut errors,
    );
    let untaxed = collect_validation(
        parse_amount(row, 16, "Importe no gravado Soles o Dólares", row_number),
        &mut errors,
    );
    let amount_fields_valid = taxed_mn.is_some() && taxed_us.is_some() && untaxed.is_some();
    let taxed_mn = taxed_mn.unwrap_or_default();
    let taxed_us = taxed_us.unwrap_or_default();
    let untaxed = untaxed.unwrap_or_default();
    let mn_amount = taxed_mn + if currency == "MN" { untaxed } else { 0 };
    let us_amount = taxed_us + if currency == "US" { untaxed } else { 0 };
    let original_amount = if currency == "MN" {
        mn_amount
    } else {
        us_amount
    };
    if amount_fields_valid && currency_valid {
        if mn_amount > MAX_AMOUNT_CENTS || us_amount > MAX_AMOUNT_CENTS {
            errors.push(format!(
                "row {row_number}: combined detail amount is outside its allowed range"
            ));
        } else if original_amount == 0 {
            errors.push(format!(
                "row {row_number}: purchase detail amount must be positive"
            ));
        }
    }

    let document_date = collect_validation(
        optional_date(row, 19, "Fecha de Documento", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    let due_date = collect_validation(
        optional_date(row, 20, "Fecha de Vencimiento", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    let reference_date = collect_validation(
        optional_date(row, 27, "Fecha Documento de Referencia", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    let operation_date = collect_validation(
        optional_date(row, 33, "Fecha de Operación", row_number),
        &mut errors,
    )
    .unwrap_or_default();
    collect_validation(
        optional_amount(row, 35, "Tasa Detracción/Percepción", row_number, 99_999),
        &mut errors,
    );
    collect_validation(
        parse_amount(
            row,
            36,
            "Importe Base Detracción/Percepción dólares",
            row_number,
        ),
        &mut errors,
    );
    collect_validation(
        parse_amount(
            row,
            37,
            "Importe Base Detracción/Percepción Soles",
            row_number,
        ),
        &mut errors,
    );
    let igv_rate = collect_validation(parse_amount(row, 39, "Tasa IGV", row_number), &mut errors);
    if igv_rate.is_some_and(|rate| !matches!(rate, 0 | 1_000 | 1_800)) {
        errors.push(format!("row {row_number}: Tasa IGV must be 0, 10, or 18"));
    }
    collect_validation(
        parse_amount(row, 29, "Base Imponible Documento Referencia", row_number),
        &mut errors,
    );
    collect_validation(
        parse_amount(row, 30, "IGV Documento Provisión", row_number),
        &mut errors,
    );
    let selected_rate = if conversion_flag == "S" && conversion_kind == "F" && f_rate_field_valid {
        collect_validation(
            select_f_rate(f_rate_field, rate_selection, row_number),
            &mut errors,
        )
        .unwrap_or_default()
    } else {
        String::new()
    };

    let mut output = vec![String::new(); carga_csv::INPUT_HEADERS.len() + 5 + 7];
    output[0] = subjournal.to_owned();
    output[1] = voucher.to_owned();
    output[2] = date;
    output[3] = currency.to_owned();
    output[4] = description.to_owned();
    output[5] = cell(row, 5).to_owned();
    output[6] = conversion_kind.to_owned();
    output[7] = conversion_flag.to_owned();
    output[8] = conversion_date;
    output[9] = account.to_owned();
    output[10] = cell(row, 11).to_owned();
    output[11] = cell(row, 12).to_owned();
    output[12] = side.to_owned();
    output[13] = money(original_amount);
    if conversion_flag == "N" {
        output[14] = money(us_amount);
        output[15] = money(mn_amount);
    }
    output[16] = cell(row, 17).to_owned();
    output[17] = cell(row, 18).to_owned();
    output[18] = document_date;
    output[19] = due_date;
    output[20] = cell(row, 21).to_owned();
    output[21] = cell(row, 22).to_owned();
    output[22] = cell(row, 23).to_owned();
    output[23] = cell(row, 24).to_owned();
    output[24] = cell(row, 25).to_owned();
    output[25] = cell(row, 26).to_owned();
    output[26] = reference_date;
    output[27] = cell(row, 28).to_owned();
    output[28] = cell(row, 29).to_owned();
    output[29] = cell(row, 30).to_owned();
    output[30] = cell(row, 31).to_owned();
    output[31] = cell(row, 32).to_owned();
    output[32] = operation_date;
    output[33] = cell(row, 34).to_owned();
    output[34] = cell(row, 35).to_owned();
    output[35] = cell(row, 36).to_owned();
    output[36] = cell(row, 37).to_owned();
    output[37] = selected_rate;
    output[38] = String::new();
    output[39] = cell(row, 39).to_owned();

    let metadata_start = carga_csv::INPUT_HEADERS.len();
    output[metadata_start] = "XL".to_owned();
    output[metadata_start + 1] = String::new();
    output[metadata_start + 2] = String::new();
    output[metadata_start + 3] = String::new();
    output[metadata_start + 4] = String::new();
    let detail_start = metadata_start + CTMOVI32_METADATA_HEADERS.len();
    output[detail_start] = cell(row, 9).to_owned();
    output[detail_start + 1] = cell(row, 40).to_owned();
    output[detail_start + 2] = cell(row, 41).to_owned();
    output[detail_start + 3] = cell(row, 38).to_owned();
    output[detail_start + 4] = cell(row, 14).to_owned();
    output[detail_start + 5] = cell(row, 15).to_owned();
    output[detail_start + 6] = cell(row, 16).to_owned();
    for (index, label, max, required) in [
        (9, "Código de proveedor", 18, false),
        (11, "Código de Anexo", 18, false),
        (12, "Código de Centro de Costo", 6, false),
        (18, "Número de Documento", 20, false),
        (22, "Glosa Detalle", 30, false),
        (23, "Código de Anexo Auxiliar", 18, false),
        (24, "Medio de Pago", 8, false),
        (26, "Número de Documento de Referencia", 20, false),
        (28, "Nro. Maq. Registradora Tipo Doc. Ref.", 20, false),
        (32, "Numero Serie Caja Registradora", 15, false),
        (34, "Tipo de Tasa", 5, false),
    ] {
        collect_validation(
            validate_text(cell(row, index), label, max, required, row_number),
            &mut errors,
        );
    }
    if errors.is_empty() {
        Ok(output)
    } else {
        Err(errors.join("; ").into())
    }
}

fn collect_validation<T>(result: Result<T, Box<dyn Error>>, errors: &mut Vec<String>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            errors.push(error.to_string());
            None
        }
    }
}

fn select_f_rate(
    field: &str,
    fallback: Option<&str>,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    let field_selection = match field {
        "M" => Some("buy"),
        "V" => Some("sell"),
        "" | "-" => None,
        _ => {
            return Err(
                format!("row {row_number}: Tipo Cambio para F must be blank, M, or V").into(),
            );
        }
    };
    if let Some(selection) = field_selection {
        if fallback.is_some_and(|fallback| fallback != selection) {
            return Err(format!(
                "row {row_number}: file-level rate selection conflicts with Tipo Cambio para F"
            )
            .into());
        }
        return Ok(selection.to_owned());
    }
    fallback.map(str::to_owned).ok_or_else(|| {
        format!(
            "row {row_number}: F conversion needs Tipo Cambio para F M or V, or a file-level buy or sell selection"
        )
        .into()
    })
}

fn cell(row: &StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or_default()
}

fn required_date(
    row: &StringRecord,
    index: usize,
    label: &str,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    if cell(row, index).is_empty() {
        return Err(format!("row {row_number}: {label} is required").into());
    }
    parse_date(cell(row, index))
        .map(|date| date.to_string())
        .ok_or_else(|| format!("row {row_number}: {label} must use DD/MM/YYYY").into())
}

fn optional_date(
    row: &StringRecord,
    index: usize,
    label: &str,
    row_number: usize,
) -> Result<String, Box<dyn Error>> {
    let value = cell(row, index);
    if value.is_empty() {
        return Ok(String::new());
    }
    parse_date(value)
        .map(|date| date.to_string())
        .ok_or_else(|| format!("row {row_number}: {label} must use DD/MM/YYYY").into())
}

fn parse_date(value: &str) -> Option<Date> {
    let format = parse_borrowed::<3>("[day]/[month]/[year]").ok()?;
    Date::parse(value, &format).ok()
}

fn validate_text(
    value: &str,
    label: &str,
    max: usize,
    required: bool,
    row: usize,
) -> Result<(), Box<dyn Error>> {
    if (required && value.is_empty()) || value.chars().count() > max || value.contains(['\n', '\r'])
    {
        return Err(format!(
            "row {row}: {label} must contain {} to {max} characters on one line",
            if required { 1 } else { 0 }
        )
        .into());
    }
    Ok(())
}

fn parse_amount(
    row: &StringRecord,
    index: usize,
    label: &str,
    row_number: usize,
) -> Result<i128, Box<dyn Error>> {
    optional_amount(row, index, label, row_number, MAX_AMOUNT_CENTS)
}

fn required_amount(
    row: &StringRecord,
    index: usize,
    label: &str,
    row_number: usize,
) -> Result<i128, Box<dyn Error>> {
    if cell(row, index).is_empty() {
        return Err(format!("row {row_number}: {label} is required").into());
    }
    parse_amount(row, index, label, row_number)
}

fn optional_amount(
    row: &StringRecord,
    index: usize,
    label: &str,
    row_number: usize,
    maximum: i128,
) -> Result<i128, Box<dyn Error>> {
    let value = cell(row, index);
    if value.is_empty() {
        return Ok(0);
    }
    let amount =
        cents(value).map_err(|error| format!("row {row_number}: invalid {label}: {error}"))?;
    if amount < 0 || amount > maximum {
        return Err(format!("row {row_number}: {label} is outside its allowed range").into());
    }
    Ok(amount)
}

fn parse_rate(value: &str, label: &str, row: usize, required: bool) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        if required {
            return Err(format!("row {row}: {label} is required").into());
        }
        return Ok(());
    }
    tipo_cambio::custom_rate_units(value)
        .map_err(|error| format!("row {row}: invalid {label}: {error}"))?;
    Ok(())
}

fn money(amount: i128) -> String {
    format!("{}.{:02}", amount / 100, amount % 100)
}
