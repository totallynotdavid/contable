mod contabilidad;
mod export;
mod movements;
mod raw;
mod vouchers;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};

fn inventory(path: &Path, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    writeln!(out, "table,records,field,type,width,decimals")?;
    for file in files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dbf")))
    {
        let bytes = fs::read(file)?;
        let rows = fields(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().unwrap().to_string_lossy();
        let count = u32::from_le_bytes(bytes[4..8].try_into()?);
        for (field, kind, width, decimals) in rows {
            writeln!(
                out,
                "{},{},{},{},{},{}",
                csv(&name),
                count,
                csv(&field),
                csv(&kind.to_string()),
                width,
                decimals
            )?;
        }
    }
    Ok(())
}

fn optional_path(args: &[std::ffi::OsString], index: usize) -> Option<&Path> {
    args.get(index)
        .filter(|path| path.as_os_str() != "-")
        .map(Path::new)
}

fn payment_program_context(
    args: &[std::ffi::OsString],
    marker: usize,
) -> contabilidad::comprobantes::PaymentProgramContext {
    contabilidad::comprobantes::PaymentProgramContext::new(
        Path::new(&args[marker + 1]),
        Path::new(&args[marker + 2]),
        &args[marker + 3].to_string_lossy(),
        &args[marker + 4].to_string_lossy(),
        &args[marker + 5].to_string_lossy(),
    )
}

fn csv(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn emitir_balance_comprobacion(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let month = args[7].to_string_lossy();
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 14 | 15) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let has_filters = references.map_or(matches!(args.len(), 11 | 12), |index| index >= 11);
    let account_start = has_filters.then(|| args[8].to_string_lossy().into_owned());
    let account_end = has_filters.then(|| args[9].to_string_lossy().into_owned());
    let currency = has_filters.then(|| args[10].to_string_lossy().into_owned());
    let cost_center_index = if has_filters { 11 } else { 8 };
    let cost_centers =
        if args.get(cost_center_index).is_some() && references != Some(cost_center_index) {
            optional_path(args, cost_center_index)
        } else {
            None
        };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_comprobacion::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        month.as_ref(),
        contabilidad::balance_comprobacion::Filters {
            account_start: account_start.as_deref(),
            account_end: account_end.as_deref(),
            currency: currency.as_deref(),
        },
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_comprobacion_monedas(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() > 12 {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let has_filters = references.map_or(matches!(args.len(), 11 | 12), |index| index >= 11);
    let account_start = has_filters.then(|| args[9].to_string_lossy().into_owned());
    let account_end = has_filters.then(|| args[10].to_string_lossy().into_owned());
    let cost_center_index = if has_filters { 11 } else { 9 };
    let cost_centers =
        if args.get(cost_center_index).is_some() && references != Some(cost_center_index) {
            optional_path(args, cost_center_index)
        } else {
            None
        };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_comprobacion::emitir_monedas(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        account_start.as_deref(),
        account_end.as_deref(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_comprobacion_ocho(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() > 13 {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let center_index = 12;
    let cost_centers = if args.get(center_index).is_some() && references != Some(center_index) {
        optional_path(args, center_index)
    } else {
        None
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_comprobacion_ocho::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_sumas_saldos(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() > 12 {
        return Err("sumas y saldos reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let include_order_accounts = match args[9].to_str() {
        Some("S") => true,
        Some("N") => false,
        _ => return Err("include-order must be S or N".into()),
    };
    let level = args[10].to_string_lossy();
    let center_index = 11;
    let cost_centers = if args.get(center_index).is_some() && references != Some(center_index) {
        optional_path(args, center_index)
    } else {
        None
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::sumas_saldos::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        include_order_accounts,
        level.as_ref(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_general_analitico(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 15 | 16) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 12 | 13)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(12) {
        None
    } else {
        optional_path(args, 12)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_general_analitico::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_general_analisis(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 16 | 17) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 13 | 14)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let include_acm = match args[12].to_str() {
        Some("S") => true,
        Some("N") => false,
        _ => return Err("include-ACM must be S or N".into()),
    };
    let cost_centers = if references == Some(13) {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_general_analisis::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        include_acm,
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_general_doce_meses(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() == 17 {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 14 | 15)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(14) {
        None
    } else {
        optional_path(args, 14)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_general_doce_meses::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ganancias_perdidas_mes_acumulado(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 16 | 17) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 13 | 14)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(13) {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ganancias_perdidas_mes_acumulado::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ganancias_perdidas_analisis(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 16 | 17) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 13 | 14)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(13) {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ganancias_perdidas_analisis::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 13 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 13) {
        return Err("--references must follow the cost-center range".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost07::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 15) {
        return Err("--references must follow the center range and subtotal choice".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.map(|index| Path::new(&args[index + 1]));
    let document_types = references.map(|index| Path::new(&args[index + 2]));
    contabilidad::ctcost08::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        Path::new(&args[11]),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost31(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 14 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 14) {
        return Err("--references must follow the cost-center and month options".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost31::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_balance_comprobacion_nivel(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 14 | 15) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(11) {
        None
    } else {
        optional_path(args, 11)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_comprobacion::emitir_por_nivel(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_documentos_pendientes(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() == 13 && args[12] != "--cancelados" {
        return Err("the only supported option is --cancelados".into());
    }
    let cutoff = args[6].to_string_lossy();
    let account_start = args[7].to_string_lossy();
    let account_end = args[8].to_string_lossy();
    let cost_centers = optional_path(args, 9);
    let annexes = Path::new(&args[10]);
    let document_types = Path::new(&args[11]);
    let filters = contabilidad::documentos_pendientes::Filters {
        account_start: account_start.as_ref(),
        account_end: account_end.as_ref(),
    };
    if args[2] == "pendientes" {
        contabilidad::documentos_pendientes::pendientes(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            cutoff.as_ref(),
            filters,
            cost_centers,
            Some(annexes),
            Some(document_types),
            args.len() == 13,
            io::stdout().lock(),
        )
    } else {
        if args.len() == 13 {
            return Err("--cancelados is only valid for the pending-document report".into());
        }
        contabilidad::documentos_pendientes::saldo_anexo(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            cutoff.as_ref(),
            filters,
            cost_centers,
            Some(annexes),
            Some(document_types),
            io::stdout().lock(),
        )
    }
}

type Field = (String, char, u8, u8);
fn fields(bytes: &[u8]) -> Result<Vec<Field>, &'static str> {
    if bytes.len() < 33 {
        return Err("truncated DBF header");
    }
    let header_len = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    let record_len = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;
    if header_len > bytes.len() || header_len < 33 {
        return Err("invalid DBF header length");
    }
    let mut result = Vec::new();
    let mut pos = 32;
    let mut width = 1usize;
    while pos < header_len && bytes[pos] != 0x0d {
        if pos + 32 > header_len {
            return Err("truncated field descriptor");
        }
        let raw = &bytes[pos..pos + 11];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let name = std::str::from_utf8(&raw[..end])
            .map_err(|_| "non-ASCII field name")?
            .to_owned();
        let kind = bytes[pos + 11];
        if !kind.is_ascii_graphic() {
            return Err("invalid field type");
        }
        let size = bytes[pos + 16];
        width += size as usize;
        result.push((name, kind as char, size, bytes[pos + 17]));
        pos += 32;
    }
    if pos >= header_len || bytes[pos] != 0x0d {
        return Err("missing field terminator");
    }
    if width != record_len {
        return Err("record length does not match fields");
    }
    Ok(result)
}

const CARGA_INICIAL_USAGE: &str = "contable conciliacion carga-inicial listar ENTRIES [QUERY] | contable conciliacion carga-inicial agregar|modificar ENTRIES BANK_ACCOUNTS DOCUMENT_TYPES BANK DATE VOUCHER SEQUENCE DOCUMENT_TYPE DOCUMENT_NUMBER DOCUMENT_DATE DESCRIPTION AMOUNT | contable conciliacion carga-inicial eliminar ENTRIES BANK VOUCHER SEQUENCE";
const MOVIMIENTOS_CONTABLES_USAGE: &str = "contable conciliacion movimientos corregir MOVEMENTS DOCUMENT_TYPES BANK YYYY-MM DATE SUBJOURNAL VOUCHER SEQUENCE DOCUMENT_TYPE|- DOCUMENT_NUMBER|- DOCUMENT_DATE|- | contable conciliacion movimientos eliminar MOVEMENTS YYYY-MM";
const ESTADOS_CUENTA_USAGE: &str = "contable conciliacion estados agregar|modificar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK NUMBER START_DATE END_DATE BALANCE_DATE CHARGES|- CREDITS|- OPENING_BALANCE|- | contable conciliacion estados eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK NUMBER | contable conciliacion estados consultar BANK_ACCOUNTS STATEMENTS BANK NUMBER | contable conciliacion estados buscar BANK_ACCOUNTS STATEMENTS QUERY";
const ESTADOS_RELACION_USAGE: &str = "contable conciliacion estados relacion BANK_ACCOUNTS STATEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END MN|US|-";
const ESTADOS_IMPRIMIR_USAGE: &str = "contable conciliacion estados imprimir BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END";
const ESTADOS_MOVIMIENTOS_USAGE: &str = "contable conciliacion estados movimientos agregar|modificar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM DATE REFERENCE DOCUMENT_TYPE DOCUMENT_NUMBER AMOUNT | contable conciliacion estados movimientos situacion BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM P|R | contable conciliacion estados movimientos eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM";
const COMPROBANTES_SITUACION_USAGE: &str =
    "contable comprobantes situacion STATES JOURNAL YYYY MM [SUBJOURNAL VOUCHER]";
const COMPROBANTES_COPIAR_USAGE: &str =
    "contable comprobantes copiar JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE";
const COMPROBANTES_RELACION_USAGE: &str = "contable comprobantes relacion STATES JOURNAL mes YYYY-MM todos|pendientes|descuadrados VOUCHER_START VOUCHER_END | contable comprobantes relacion STATES JOURNAL subdiario SUBJOURNAL VOUCHER_START VOUCHER_END";
const COMPROBANTES_TOTALES_USAGE: &str = "contable comprobantes totales STATES JOURNAL";
const COMPROBANTES_FALTANTES_USAGE: &str = "contable comprobantes faltantes STATES YYYY-MM SUBJOURNAL VOUCHER_START VOUCHER_END todos|faltantes";
const COMPROBANTES_ELIMINAR_USAGE: &str = "contable comprobantes eliminar PERIODS STATES JOURNAL SUBJOURNAL VOUCHER JOURNAL_OUT STATES_OUT";
const COMPROBANTES_CONVERTIR_USAGE: &str = "contable comprobantes convertir RATES MN|US M|V VOUCHER | contable comprobantes convertir MN|US C RATE VOUCHER | contable comprobantes convertir RATES MN|US F RATE_DATE buy|sell VOUCHER";
const ASIENTOS_CIERRE_GENERAR_USAGE: &str = "contable asientos-cierre generar PERIODS STATES JOURNAL ACCOUNTS RATES RULES YYYY-12 SEQUENCE [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const COMPROBANTES_CONVERTIR_DETALLE_USAGE: &str =
    "contable comprobantes convertir-detalle RATES VOUCHER";
const COMPROBANTES_REGISTRAR_USAGE: &str = "contable comprobantes registrar PERIODS STATES JOURNAL VOUCHER ACCOUNTS JOURNAL_OUT STATES_OUT SUBJOURNALS [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES]";
const COMPROBANTES_REGISTRAR_AUTO_USAGE: &str = "contable comprobantes registrar-auto PERIODS STATES JOURNAL VOUCHER ACCOUNTS NUMERATION JOURNAL_OUT STATES_OUT NUMERATION_OUT SUBJOURNALS [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES]";
const COMPROBANTES_PAGO_USAGE: &str = "append --payment-program SETTINGS METHODS PGP01|PGP02 SP|CO PROGRAM to comprobantes agregar, agregar-auto, modificar, registrar, or registrar-auto";
const CTBANC01_USAGE: &str = "contable ctbanc01 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD MN|US|XX";
const CTBANC02_USAGE: &str = "contable ctbanc02 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD YYYY-MM-DD BANK_START BANK_END document-date|document-type|voucher-date S|N";
const ESTADO_CONCILIACION_USAGE: &str = "contable conciliacion definitivo BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT HISTORY [MANUAL_PAIRS|-] [INITIAL_ENTRIES|-] | contable conciliacion control consultar HISTORY [QUERY] | contable conciliacion reporte-documentos carga-inicial ENTRIES BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos pendientes MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos estado-cuenta BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos manuales COMPARISON BANK_START BANK_END DATE_START DATE_END | contable conciliacion reportes cancelacion-documentos HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion reportes movimiento-contable-bancario PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] | contable conciliacion reportes resumen-conciliacion HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion reportes pendientes-comparativo HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion consultas movimiento-contable-banco MOVEMENTS HISTORY [QUERY] | contable conciliacion consultas movimientos-estado-banco BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY [QUERY] | contable conciliacion transferir-pendientes HISTORY BANK TARGET_YEAR | contable conciliacion desconciliar HISTORY BANK ultima|todas KEEP_MANUAL:S|N | contable conciliacion manuales exportar HISTORY BANK STATEMENT";

fn carga_inicial(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::conciliacion::carga_inicial;
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let entries = || Path::new(&args[4]);
    let out = io::stdout().lock();
    match (args.get(3).and_then(|verb| verb.to_str()), args.len()) {
        (Some("listar"), 5 | 6) => carga_inicial::listar(
            entries(),
            &args
                .get(5)
                .map(|query| query.to_string_lossy().into_owned())
                .unwrap_or_default(),
            out,
        ),
        (Some(verb @ ("agregar" | "modificar")), 16) => {
            let input = carga_inicial::EntryInput {
                bank: text(7),
                date: text(8),
                voucher: text(9),
                sequence: text(10),
                document_type: text(11),
                document_number: text(12),
                document_date: text(13),
                description: text(14),
                amount: text(15),
            };
            let run = if verb == "agregar" {
                carga_inicial::agregar
            } else {
                carga_inicial::modificar
            };
            run(
                entries(),
                Path::new(&args[5]),
                Path::new(&args[6]),
                &input,
                out,
            )
        }
        (Some("eliminar"), 8) => {
            carga_inicial::eliminar(entries(), &text(5), &text(6), &text(7), out)
        }
        _ => {
            eprintln!("usage: {CARGA_INICIAL_USAGE}");
            std::process::exit(2);
        }
    }
}

fn movimientos_estado_cuenta(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::conciliacion::estados_cuenta;
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let path = |index: usize| Path::new(&args[index]);
    let out = io::stdout().lock();
    match (args.get(4).and_then(|verb| verb.to_str()), args.len()) {
        (Some(verb @ ("agregar" | "modificar")), 17) => {
            let input = estados_cuenta::MovementInput {
                bank: text(9),
                statement: text(10),
                item: text(11),
                date: text(12),
                reference: text(13),
                document_type: text(14),
                document_number: text(15),
                amount: text(16),
            };
            let run = if verb == "agregar" {
                estados_cuenta::agregar_movimiento
            } else {
                estados_cuenta::modificar_movimiento
            };
            run(path(5), path(6), path(7), path(8), &input, out)
        }
        (Some("eliminar"), 12) => estados_cuenta::eliminar_movimiento(
            path(5),
            path(6),
            path(7),
            path(8),
            &text(9),
            &text(10),
            &text(11),
            out,
        ),
        (Some("situacion"), 13) => estados_cuenta::cambiar_situacion(
            path(5),
            path(6),
            path(7),
            path(8),
            &text(9),
            &text(10),
            &text(11),
            &text(12),
            out,
        ),
        _ => {
            eprintln!("usage: {ESTADOS_MOVIMIENTOS_USAGE}");
            std::process::exit(2);
        }
    }
}

fn mantenimiento_estados_cuenta(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::conciliacion::estados_cuenta;
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let optional = |index: usize| {
        let value = text(index);
        (value != "-").then_some(value)
    };
    let path = |index: usize| Path::new(&args[index]);
    let out = io::stdout().lock();
    match (args.get(3).and_then(|verb| verb.to_str()), args.len()) {
        (Some(verb @ ("agregar" | "modificar")), 16) => {
            let input = estados_cuenta::StatementInput {
                bank: text(8),
                number: text(9),
                start_date: text(10),
                end_date: text(11),
                balance_date: text(12),
                charges: optional(13),
                credits: optional(14),
                opening_balance: optional(15),
            };
            let run = if verb == "agregar" {
                estados_cuenta::agregar_estado
            } else {
                estados_cuenta::modificar_estado
            };
            run(path(4), path(5), path(6), path(7), &input, out)
        }
        (Some("buscar"), 7) => estados_cuenta::buscar_estados(path(4), path(5), &text(6), out),
        (Some("consultar"), 8) => {
            estados_cuenta::consultar_estado(path(4), path(5), &text(6), &text(7), out)
        }
        (Some("relacion"), 12) => estados_cuenta::relacion(
            path(4),
            path(5),
            &text(6),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            out,
        ),
        (Some("relacion"), _) => {
            eprintln!("usage: {ESTADOS_RELACION_USAGE}");
            std::process::exit(2);
        }
        (Some("imprimir"), 13) => estados_cuenta::imprimir(
            path(4),
            path(5),
            path(6),
            path(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            &text(12),
            out,
        ),
        (Some("imprimir"), _) => {
            eprintln!("usage: {ESTADOS_IMPRIMIR_USAGE}");
            std::process::exit(2);
        }
        (Some("eliminar"), 10) => estados_cuenta::eliminar_estado(
            path(4),
            path(5),
            path(6),
            path(7),
            &text(8),
            &text(9),
            out,
        ),
        _ => {
            eprintln!(
                "usage: {ESTADOS_CUENTA_USAGE} | {ESTADOS_RELACION_USAGE} | {ESTADOS_IMPRIMIR_USAGE}"
            );
            std::process::exit(2);
        }
    }
}

fn movimientos_contables(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    if args.len() == 6 && args[3] == "eliminar" {
        return contabilidad::conciliacion::movimientos_contables::eliminar(
            Path::new(&args[4]),
            &text(5),
            io::stdout().lock(),
        );
    }
    if args.len() != 15 || args[3] != "corregir" {
        eprintln!("usage: {MOVIMIENTOS_CONTABLES_USAGE}");
        std::process::exit(2);
    }
    let optional = |index: usize| {
        let value = text(index);
        (value != "-").then_some(value)
    };
    let correction = contabilidad::conciliacion::movimientos_contables::Correction {
        bank: text(6),
        month: text(7),
        date: text(8),
        subjournal: text(9),
        voucher: text(10),
        sequence: text(11),
        document_type: optional(12),
        document_number: optional(13),
        document_date: optional(14),
    };
    contabilidad::conciliacion::movimientos_contables::corregir(
        Path::new(&args[4]),
        Path::new(&args[5]),
        &correction,
        io::stdout().lock(),
    )
}

fn estado_conciliacion(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let result = match args.get(2).and_then(|verb| verb.to_str()) {
        Some("control") if matches!(args.len(), 5 | 6) && args[3] == "consultar" => {
            contabilidad::conciliacion::estado::consultar_control(
                Path::new(&args[4]),
                &args
                    .get(5)
                    .map(|query| query.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                io::stdout().lock(),
            )
        }
        Some("reporte-documentos") if args.len() == 9 && args[3] == "carga-inicial" => {
            contabilidad::conciliacion::reporte_documentos::carga_inicial(
                Path::new(&args[4]),
                &text(5),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reporte-documentos") if args.len() == 10 && args[3] == "pendientes" => {
            contabilidad::conciliacion::reporte_documentos::movimientos_pendientes(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                &text(9),
                io::stdout().lock(),
            )
        }
        Some("reporte-documentos") if args.len() == 13 && args[3] == "estado-cuenta" => {
            contabilidad::conciliacion::reporte_documentos::movimientos_estado_cuenta(
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &text(9),
                &text(10),
                &text(11),
                &text(12),
                io::stdout().lock(),
            )
        }
        Some("reporte-documentos") if args.len() == 9 && args[3] == "manuales" => {
            contabilidad::conciliacion::reporte_documentos::movimientos_manuales(
                Path::new(&args[4]),
                &text(5),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "cancelacion-documentos" => {
            contabilidad::conciliacion::reportes::cancelacion_documentos(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "resumen-conciliacion" => {
            contabilidad::conciliacion::resumen_conciliacion::emitir(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "pendientes-comparativo" => {
            contabilidad::conciliacion::pendientes_comparativo::emitir(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("consultas")
            if matches!(args.len(), 6 | 7) && args[3] == "movimiento-contable-banco" =>
        {
            contabilidad::conciliacion::consultas::movimiento_contable_banco(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &args
                    .get(6)
                    .map(|query| query.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                io::stdout().lock(),
            )
        }
        Some("consultas")
            if matches!(args.len(), 9 | 10) && args[3] == "movimientos-estado-banco" =>
        {
            contabilidad::conciliacion::consultas::movimientos_estado_banco(
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &args
                    .get(9)
                    .map(|query| query.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                io::stdout().lock(),
            )
        }
        Some("reportes")
            if matches!(args.len(), 11 | 12 | 14 | 15)
                && args[3] == "movimiento-contable-bancario" =>
        {
            movimiento_contable_bancario(args)
        }
        Some("definitivo") if matches!(args.len(), 11 | 12 | 13) => {
            contabilidad::conciliacion::estado::definitivo(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                &text(8),
                &text(9),
                optional_path(args, 11),
                Path::new(&args[10]),
                optional_path(args, 12),
                io::stdout().lock(),
            )
        }
        Some("desconciliar") if args.len() == 7 => {
            contabilidad::conciliacion::estado::desconciliar(
                Path::new(&args[3]),
                &text(4),
                &text(5),
                &text(6),
                io::stdout().lock(),
            )
        }
        Some("transferir-pendientes") if args.len() == 6 => {
            contabilidad::conciliacion::estado::transferir_pendientes(
                Path::new(&args[3]),
                &text(4),
                &text(5),
                io::stdout().lock(),
            )
        }
        Some("manuales") if args.len() == 7 && args[3] == "exportar" => {
            contabilidad::conciliacion::estado::exportar_manuales(
                Path::new(&args[4]),
                &text(5),
                &text(6),
                io::stdout().lock(),
            )
        }
        _ => {
            eprintln!("usage: {ESTADO_CONCILIACION_USAGE}");
            std::process::exit(2);
        }
    };
    result
}

fn movimiento_contable_bancario(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index < 11 || args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    if references.is_none() && !matches!(args.len(), 11 | 12) {
        return Err("unexpected bank movement report arguments".into());
    }
    let cost_centers = if args.get(11).is_some() && references != Some(11) {
        optional_path(args, 11)
    } else {
        None
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::conciliacion::movimiento_contable_bancario::emitir(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    if args.len() == 8
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && args[3] == "verificar"
    {
        match contabilidad::conciliacion::estados_cuenta::verificar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        ) {
            Ok(true) => return,
            Ok(false) => std::process::exit(1),
            Err(error) => {
                eprintln!("contable: {error}");
                std::process::exit(2);
            }
        }
    }
    if (4..=7).contains(&args.len()) && (args[1] == "journal-check" || args[1] == "journal-totals")
    {
        match contabilidad::comprobantes::run(
            Path::new(&args[2]),
            Path::new(&args[3]),
            args[1] == "journal-totals",
            optional_path(&args, 4),
            optional_path(&args, 5),
            optional_path(&args, 6),
            io::stdout().lock(),
        ) {
            Ok(true) => return,
            Ok(false) => std::process::exit(1),
            Err(error) => {
                eprintln!("contable: {error}");
                std::process::exit(2);
            }
        }
    }
    if args.len() == 4 && args[1] == "check-vouchers" {
        match vouchers::check(
            Path::new(&args[2]),
            Path::new(&args[3]),
            io::stdout().lock(),
        ) {
            Ok(true) => return,
            Ok(false) => std::process::exit(1),
            Err(error) => {
                eprintln!("contable: {error}");
                std::process::exit(2);
            }
        }
    }
    let result = if (10..=13).contains(&args.len())
        && args[1] == "conciliacion"
        && args[2] == "comparar"
    {
        contabilidad::conciliacion::proceso::comparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            optional_path(&args, 10),
            optional_path(&args, 11),
            optional_path(&args, 12),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "conciliacion" && args[2] == "carga-inicial" {
        carga_inicial(&args)
    } else if args.len() >= 4
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && args[3] == "movimientos"
    {
        movimientos_estado_cuenta(&args)
    } else if args.len() >= 4
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && matches!(
            args[3].to_str(),
            Some(
                "agregar"
                    | "modificar"
                    | "eliminar"
                    | "consultar"
                    | "buscar"
                    | "relacion"
                    | "imprimir"
            )
        )
    {
        mantenimiento_estados_cuenta(&args)
    } else if args.len() >= 3 && args[1] == "conciliacion" && args[2] == "movimientos" {
        movimientos_contables(&args)
    } else if args.len() >= 3
        && args[1] == "conciliacion"
        && matches!(
            args[2].to_str(),
            Some(
                "control"
                    | "consultas"
                    | "reporte-documentos"
                    | "reportes"
                    | "definitivo"
                    | "transferir-pendientes"
                    | "desconciliar"
                    | "manuales"
            )
        )
    {
        estado_conciliacion(&args)
    } else if (8..=10).contains(&args.len()) && args[1] == "conciliacion" && args[2] == "acumular" {
        contabilidad::conciliacion::movimientos_contables::acumular(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            optional_path(&args, 8),
            optional_path(&args, 9),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "comprobantes" && args[2] == "reabrir" {
        contabilidad::comprobantes::reabrir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "comprobantes" && args[2] == "convertir-detalle" {
        contabilidad::comprobantes::conversion::convertir_detalle(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && matches!(args[5].to_str(), Some("M" | "V"))
    {
        contabilidad::comprobantes::conversion::convertir(
            Path::new(&args[6]),
            &args[4].to_string_lossy(),
            contabilidad::comprobantes::conversion::TipoConversion::Diaria {
                tasas: Path::new(&args[3]),
                tipo: &args[5].to_string_lossy(),
            },
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && args[4] == "C"
    {
        contabilidad::comprobantes::conversion::convertir(
            Path::new(&args[6]),
            &args[3].to_string_lossy(),
            contabilidad::comprobantes::conversion::TipoConversion::Especial {
                tasa: &args[5].to_string_lossy(),
            },
            io::stdout().lock(),
        )
    } else if args.len() == 9
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && args[5] == "F"
    {
        contabilidad::comprobantes::conversion::convertir(
            Path::new(&args[8]),
            &args[4].to_string_lossy(),
            contabilidad::comprobantes::conversion::TipoConversion::Fecha {
                tasas: Path::new(&args[3]),
                fecha: &args[6].to_string_lossy(),
                seleccion: &args[7].to_string_lossy(),
            },
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "tipo-cambio"
        && args[2] == "resolver"
        && (args[3] == "M" || args[3] == "V")
    {
        contabilidad::tipo_cambio::resolver_diario(
            Path::new(&args[4]),
            &args[3].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "tipo-cambio" && args[2] == "resolver" && args[3] == "F"
    {
        contabilidad::tipo_cambio::resolver_fecha(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "tipo-cambio" && args[2] == "resolver" && args[3] == "C"
    {
        contabilidad::tipo_cambio::resolver_especial(
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "tipo-cambio" && args[2] == "agregar" {
        contabilidad::tipo_cambio::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "tipo-cambio" && args[2] == "modificar" {
        contabilidad::tipo_cambio::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "tipo-cambio" && args[2] == "eliminar" {
        contabilidad::tipo_cambio::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "tipo-cambio" && args[2] == "consultar" {
        contabilidad::tipo_cambio::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "tipo-cambio" && args[2] == "emitir" {
        contabilidad::tipo_cambio::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "anexos" && args[2] == "tipos" && args[3] == "importar"
    {
        contabilidad::anexos::importar_tipos(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "subdiarios" && args[2] == "importar" {
        contabilidad::subdiarios::importar(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "subdiarios" && args[2] == "listar"
    {
        contabilidad::subdiarios::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "subdiarios" && args[2] == "agregar" {
        contabilidad::subdiarios::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "subdiarios" && args[2] == "modificar" {
        contabilidad::subdiarios::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "subdiarios" && args[2] == "eliminar" {
        contabilidad::subdiarios::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "tipos-documento" && args[2] == "importar" {
        contabilidad::tipos_documento::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 5
        && args[1] == "tipo-pago-programa"
        && args[2] == "medios"
        && args[3] == "importar"
    {
        contabilidad::tipos_pago_programa::importar_metodos(
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "tipo-pago-programa" && args[2] == "importar" {
        contabilidad::tipos_pago_programa::importar(
            Path::new(&args[4]),
            &args[3].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "tipo-pago-programa"
        && args[2] == "listar"
    {
        contabilidad::tipos_pago_programa::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "tipo-pago-programa" && args[2] == "configurar" {
        contabilidad::tipos_pago_programa::configurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "conciliacion"
        && args[2] == "rubros"
        && args[3] == "importar"
    {
        contabilidad::conciliacion::importar_rubros(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "cuentas-bancos" && args[2] == "importar" {
        contabilidad::cuentas_bancos::importar(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "cuentas-bancos"
        && args[2] == "listar"
    {
        contabilidad::cuentas_bancos::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 14 && args[1] == "cuentas-bancos" && args[2] == "agregar" {
        contabilidad::cuentas_bancos::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 14 && args[1] == "cuentas-bancos" && args[2] == "modificar" {
        contabilidad::cuentas_bancos::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "cuentas-bancos" && args[2] == "eliminar" {
        contabilidad::cuentas_bancos::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 5 || args.len() == 6)
        && args[1] == "anexos"
        && args[2] == "tipos"
        && args[3] == "listar"
    {
        contabilidad::anexos::listar_tipos(
            Path::new(&args[4]),
            &args
                .get(5)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "anexos" && args[2] == "tipos" && args[3] == "agregar" {
        contabilidad::anexos::agregar_tipo(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "anexos" && args[2] == "importar" {
        contabilidad::anexos::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if (args.len() == 5 || args.len() == 6) && args[1] == "anexos" && args[2] == "listar" {
        contabilidad::anexos::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args
                .get(5)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 12 && args[1] == "anexos" && args[2] == "agregar" {
        contabilidad::anexos::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "anexos" && args[2] == "modificar" {
        contabilidad::anexos::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "anexos" && args[2] == "eliminar" {
        contabilidad::anexos::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 11 | 12 | 15)
        && args[1] == "asientos-apertura"
        && args[2] == "validar"
        && (args.len() != 15 || args[12] == "--references")
    {
        contabilidad::asientos_apertura::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            optional_path(&args, 11),
            (args.len() == 15)
                .then(|| optional_path(&args, 13))
                .flatten(),
            (args.len() == 15)
                .then(|| optional_path(&args, 14))
                .flatten(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 12 | 13 | 16)
        && args[1] == "asientos-apertura"
        && args[2] == "generar"
        && (args.len() != 16 || args[13] == "--references")
        && args
            .iter()
            .position(|argument| argument == "--references")
            .map_or(true, |index| index == 13 && args.len() == index + 3)
    {
        let references = args.iter().position(|argument| argument == "--references");
        let cost_centers = args.get(12).and_then(|_| optional_path(&args, 12));
        let annexes = references.and_then(|index| optional_path(&args, index + 1));
        let document_types = references.and_then(|index| optional_path(&args, index + 2));
        contabilidad::asientos_apertura::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            cost_centers,
            annexes,
            document_types,
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "asientos-fasb52" && args[2] == "importar" {
        contabilidad::asientos_fasb52::importar(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 10 || args.len() == 13)
        && args[1] == "asientos-fasb52"
        && args[2] == "calcular"
        && (args.len() != 13 || args[10] == "--references")
    {
        let references = (args.len() == 13).then_some(10);
        contabilidad::asientos_fasb52::calcular(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if (args.len() == 6 || args.len() == 7)
        && args[1] == "asientos-cierre"
        && args[2] == "importar"
    {
        contabilidad::asientos_cierre::importar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            args.get(6).map(|path| Path::new(path)),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "asientos-cierre"
        && args[2] == "listar"
    {
        contabilidad::asientos_cierre::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "asientos-cierre" && args[2] == "emitir" {
        contabilidad::asientos_cierre::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 11 | 12 | 14 | 15)
        && args[1] == "asientos-cierre"
        && args[2] == "generar"
        && (args.len() != 14 || args[11] == "--references")
        && (args.len() != 15 || args[12] == "--references")
    {
        let references = args.iter().position(|argument| argument == "--references");
        let cost_centers = matches!(args.len(), 12 | 15)
            .then(|| optional_path(&args, 11))
            .flatten();
        contabilidad::asientos_cierre::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            cost_centers,
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "asientos-diferencia-cambio" && args[2] == "importar" {
        contabilidad::asientos_diferencia_cambio::importar(Path::new(&args[3]), io::stdout().lock())
    } else if matches!(args.len(), 10 | 11 | 13 | 14)
        && args[1] == "asientos-diferencia-cambio"
        && args[2] == "generar-diferencia"
        && (args.len() != 13 || args[10] == "--references")
        && (args.len() != 14 || args[11] == "--references")
    {
        let cost_centers = match args.len() {
            11 | 14 => optional_path(&args, 10),
            _ => None,
        };
        let references = match args.len() {
            13 => Some(10),
            14 => Some(11),
            _ => None,
        };
        contabilidad::asientos_diferencia_cambio::generar_diferencia(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            cost_centers,
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if args.len() == 12 && args[1] == "asientos-cierre" && args[2] == "agregar" {
        contabilidad::asientos_cierre::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "asientos-cierre" && args[2] == "modificar" {
        contabilidad::asientos_cierre::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "asientos-cierre" && args[2] == "eliminar" {
        contabilidad::asientos_cierre::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (8..=11).contains(&args.len()) && args[1] == "consolidacion" && args[2] == "verificar"
    {
        contabilidad::consolidacion::verificar_con_referencias(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            optional_path(&args, 8),
            optional_path(&args, 9),
            optional_path(&args, 10),
            io::stdout().lock(),
        )
    } else if (9..=12).contains(&args.len())
        && args[1] == "consolidacion"
        && (args[2] == "previo" || args[2] == "definitivo")
    {
        let command = if args[2] == "previo" {
            contabilidad::consolidacion::previo
        } else {
            contabilidad::consolidacion::definitivo
        };
        command(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            optional_path(&args, 9),
            optional_path(&args, 10),
            optional_path(&args, 11),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "consolidacion" && args[2] == "consultar" {
        contabilidad::periodos::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "consolidacion" && args[2] == "reabrir" {
        contabilidad::consolidacion::reabrir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (9..=12).contains(&args.len()) && args[1] == "comprobantes" && args[2] == "finalizar"
    {
        contabilidad::comprobantes::finalizar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            optional_path(&args, 9),
            optional_path(&args, 10),
            optional_path(&args, 11),
            io::stdout().lock(),
        )
    } else if (9..=12).contains(&args.len()) && args[1] == "comprobantes" && args[2] == "modificar"
    {
        contabilidad::comprobantes::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            optional_path(&args, 9),
            optional_path(&args, 10),
            optional_path(&args, 11),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 18
        && args[1] == "comprobantes"
        && args[2] == "modificar"
        && args[12] == "--payment-program"
    {
        contabilidad::comprobantes::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            optional_path(&args, 9),
            optional_path(&args, 10),
            optional_path(&args, 11),
            Some(payment_program_context(&args, 12)),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "comprobantes" && args[2] == "consultar" {
        contabilidad::comprobantes::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "comprobantes" && args[2] == "copiar" {
        contabilidad::comprobantes::copiar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "comprobantes"
        && args[2] == "relacion"
        && args[5] == "mes"
    {
        contabilidad::comprobantes::relacion::por_mes(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9
        && args[1] == "comprobantes"
        && args[2] == "relacion"
        && args[5] == "subdiario"
    {
        contabilidad::comprobantes::relacion::por_subdiario(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 7 || args.len() == 9)
        && args[1] == "comprobantes"
        && args[2] == "situacion"
    {
        let search = (args.len() == 9).then(|| {
            (
                args[7].to_string_lossy().into_owned(),
                args[8].to_string_lossy().into_owned(),
            )
        });
        contabilidad::comprobantes::situacion(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            search
                .as_ref()
                .map(|(subjournal, voucher)| (subjournal.as_str(), voucher.as_str())),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "comprobantes" && args[2] == "totales" {
        contabilidad::comprobantes::reporte_totales(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "comprobantes" && args[2] == "faltantes" {
        contabilidad::comprobantes::faltantes::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "comprobantes" && args[2] == "eliminar" {
        contabilidad::comprobantes::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            Path::new(&args[8]),
            Path::new(&args[9]),
        )
    } else if (11..=14).contains(&args.len()) && args[1] == "comprobantes" && args[2] == "registrar"
    {
        contabilidad::comprobantes::registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 20
        && args[1] == "comprobantes"
        && args[2] == "registrar"
        && args[14] == "--payment-program"
    {
        contabilidad::comprobantes::registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            Some(payment_program_context(&args, 14)),
            io::stdout().lock(),
        )
    } else if (13..=16).contains(&args.len())
        && args[1] == "comprobantes"
        && args[2] == "registrar-auto"
    {
        contabilidad::comprobantes::registrar_automatico(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(&args, 13),
            optional_path(&args, 14),
            optional_path(&args, 15),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 22
        && args[1] == "comprobantes"
        && args[2] == "registrar-auto"
        && args[16] == "--payment-program"
    {
        contabilidad::comprobantes::registrar_automatico(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(&args, 13),
            optional_path(&args, 14),
            optional_path(&args, 15),
            Some(payment_program_context(&args, 16)),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "plan-cuentas" && args[2] == "modificar" {
        contabilidad::plan_de_cuentas::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "plan-cuentas" && args[2] == "configurar" {
        contabilidad::plan_de_cuentas::configurar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 18 && args[1] == "plan-cuentas" && args[2] == "configurar-control" {
        contabilidad::plan_de_cuentas::configurar_control(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            &args[15].to_string_lossy(),
            &args[16].to_string_lossy(),
            &args[17].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "importar"
    {
        contabilidad::formatos_cuenta::importar(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 11
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "configurar"
    {
        contabilidad::plan_de_cuentas::configurar_formatos(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 12
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "configurar-alternos"
    {
        contabilidad::plan_de_cuentas::configurar_formatos_alternos(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "plan-cuentas" && args[2] == "eliminar" {
        contabilidad::plan_de_cuentas::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (8..=11).contains(&args.len()) && args[1] == "comprobantes" && args[2] == "agregar" {
        contabilidad::comprobantes::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            optional_path(&args, 8),
            optional_path(&args, 9),
            optional_path(&args, 10),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 17
        && args[1] == "comprobantes"
        && args[2] == "agregar"
        && args[11] == "--payment-program"
    {
        contabilidad::comprobantes::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            optional_path(&args, 8),
            optional_path(&args, 9),
            optional_path(&args, 10),
            Some(payment_program_context(&args, 11)),
            io::stdout().lock(),
        )
    } else if (11..=14).contains(&args.len())
        && args[1] == "comprobantes"
        && args[2] == "agregar-auto"
    {
        contabilidad::comprobantes::agregar_automatico(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 20
        && args[1] == "comprobantes"
        && args[2] == "agregar-auto"
        && args[14] == "--payment-program"
    {
        contabilidad::comprobantes::agregar_automatico(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            Some(payment_program_context(&args, 14)),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "plan-cuentas" && args[2] == "agregar" {
        contabilidad::plan_de_cuentas::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "plan-cuentas"
        && args[2] == "consultar"
    {
        contabilidad::plan_de_cuentas::consultar(
            Path::new(&args[3]),
            &args.get(4).map(|v| v.to_string_lossy()).unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if (4..=7).contains(&args.len()) && args[1] == "journal-ledger" {
        contabilidad::libro_mayor::render(
            Path::new(&args[2]),
            Path::new(&args[3]),
            optional_path(&args, 4),
            optional_path(&args, 5),
            optional_path(&args, 6),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "centros-costo"
        && args[2] == "listar"
    {
        contabilidad::centros_costo::consultar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "centros-costo" && args[2] == "agregar" {
        contabilidad::centros_costo::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "centros-costo" && args[2] == "modificar" {
        contabilidad::centros_costo::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "centros-costo" && args[2] == "eliminar" {
        contabilidad::centros_costo::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            (args[5] != "-").then(|| Path::new(&args[5])),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 6 || args.len() == 7)
        && args[1] == "transferencias"
        && args[2] == "listar"
    {
        contabilidad::transferencias::consultar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args
                .get(6)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "transferencias" && args[2] == "agregar" {
        contabilidad::transferencias::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "transferencias" && args[2] == "modificar" {
        contabilidad::transferencias::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "transferencias" && args[2] == "eliminar" {
        contabilidad::transferencias::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "numeracion-comprobantes"
        && args[2] == "listar"
    {
        contabilidad::numeracion_comprobantes::consultar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "numeracion-comprobantes" && args[2] == "agregar" {
        contabilidad::numeracion_comprobantes::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "numeracion-comprobantes" && args[2] == "modificar" {
        contabilidad::numeracion_comprobantes::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "numeracion-comprobantes" && args[2] == "eliminar" {
        contabilidad::numeracion_comprobantes::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "import-accounts" {
        contabilidad::plan_de_cuentas::import_accounts(Path::new(&args[2]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "account-totals" {
        movements::summarize(
            Path::new(&args[2]),
            Path::new(&args[3]),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctbanc01" {
        contabilidad::ctbanc01::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "ctbanc02" {
        contabilidad::ctbanc02::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 11 | 12 | 13 | 14 | 15) && args[1] == "sumas-saldos" {
        emitir_sumas_saldos(&args)
    } else if matches!(args.len(), 12 | 13 | 15 | 16)
        && args[1] == "balance-general"
        && args[2] == "analitico"
    {
        emitir_balance_general_analitico(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "balance-general"
        && args[2] == "analisis"
    {
        emitir_balance_general_analisis(&args)
    } else if matches!(args.len(), 14 | 15 | 17 | 18)
        && args[1] == "balance-general"
        && args[2] == "doce-meses"
    {
        emitir_balance_general_doce_meses(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "ganancias-perdidas"
        && args[2] == "mes-acumulado"
    {
        emitir_ganancias_perdidas_mes_acumulado(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "ganancias-perdidas"
        && args[2] == "analisis"
    {
        emitir_ganancias_perdidas_analisis(&args)
    } else if matches!(args.len(), 13 | 16) && args[1] == "ctcost07" {
        emitir_ctcost07(&args)
    } else if matches!(args.len(), 15 | 18)
        && args[1] == "costos"
        && args[2] == "centro-rubro-cuenta"
    {
        emitir_ctcost08(&args)
    } else if matches!(args.len(), 14 | 17) && args[1] == "ctcost31" {
        emitir_ctcost31(&args)
    } else if matches!(args.len(), 12 | 13 | 14 | 15 | 16)
        && args[1] == "balance-comprobacion"
        && args[2] == "ocho"
    {
        emitir_balance_comprobacion_ocho(&args)
    } else if matches!(args.len(), 9 | 10 | 11 | 12 | 13 | 14 | 15)
        && args[1] == "balance-comprobacion"
        && args[2] == "monedas"
    {
        emitir_balance_comprobacion_monedas(&args)
    } else if matches!(args.len(), 11 | 12 | 14 | 15)
        && args[1] == "balance-comprobacion"
        && args[2] == "nivel"
    {
        emitir_balance_comprobacion_nivel(&args)
    } else if matches!(args.len(), 8 | 9 | 11 | 12 | 14 | 15) && args[1] == "balance-comprobacion" {
        emitir_balance_comprobacion(&args)
    } else if matches!(args.len(), 12 | 13)
        && args[1] == "documentos"
        && matches!(args[2].to_str(), Some("pendientes" | "saldo-anexo"))
    {
        emitir_documentos_pendientes(&args)
    } else if args.len() == 3 && args[1] == "inventory" {
        inventory(Path::new(&args[2]), &mut io::stdout().lock())
    } else if args.len() == 3 && args[1] == "export-raw" {
        raw::export(Path::new(&args[2]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "export" {
        export::export(
            Path::new(&args[3]),
            &args[2].to_string_lossy(),
            io::stdout().lock(),
        )
    } else {
        eprintln!(
            "usage: {CARGA_INICIAL_USAGE} | {MOVIMIENTOS_CONTABLES_USAGE} | {ESTADOS_CUENTA_USAGE} | {ESTADOS_RELACION_USAGE} | {ESTADOS_IMPRIMIR_USAGE} | {ESTADOS_MOVIMIENTOS_USAGE} | {ESTADO_CONCILIACION_USAGE} | contable conciliacion estados verificar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS | contable conciliacion acumular JOURNAL ACCOUNTS BANK_ACCOUNTS DOCUMENT_TYPES YYYY-MM [COST_CENTERS|-] [ANNEXES|-] | contable conciliacion comparar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT [MANUAL_PAIRS|-] [HISTORY|-] [INITIAL_ENTRIES|-] | contable comprobantes reabrir PERIODS STATES SUBJOURNAL VOUCHER | contable tipo-cambio resolver M|V RATES DATE CURRENCY | contable tipo-cambio resolver F RATES DATE CURRENCY RATE_DATE buy|sell | contable tipo-cambio resolver C DATE CURRENCY RATE | contable tipo-cambio agregar RATES DATE CURRENCY BUY SELL | contable tipo-cambio modificar RATES DATE CURRENCY BUY SELL | contable tipo-cambio eliminar RATES DATE CURRENCY | contable tipo-cambio consultar RATES DATE CURRENCY | contable tipo-cambio emitir RATES DATE | contable anexos tipos importar CTG.csv | contable anexos tipos listar TYPES.csv [QUERY] | contable anexos tipos agregar TYPES.csv CODE NAME | contable anexos importar CAN.csv TYPES.csv | contable anexos listar ANNEXES.csv TYPES.csv [QUERY] | contable anexos agregar ANNEXES.csv ANNEXES.csv TYPES.csv TYPE CODE NAME REFERENCE|- RUC|- CURRENCY|- V|A | contable anexos modificar ANNEXES.csv TYPES.csv ROW TYPE CODE NAME REFERENCE|- RUC|- CURRENCY|- V|A | contable anexos eliminar ANNEXES.csv TYPES.csv ROW | contable subdiarios importar CTG.csv | contable subdiarios listar SUBJOURNALS.csv [QUERY] | contable subdiarios agregar SUBJOURNALS.csv CODE NAME | contable subdiarios modificar SUBJOURNALS.csv CODE NAME | contable subdiarios eliminar SUBJOURNALS.csv JOURNAL.csv NUMERATION.csv CODE | contable tipos-documento importar CTG.csv | contable conciliacion rubros importar CTG.csv | contable cuentas-bancos importar PCU.csv | contable cuentas-bancos agregar BANK_ACCOUNTS.csv ACCOUNTS.csv CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER CURRENCY FINANCIAL_ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | contable cuentas-bancos modificar BANK_ACCOUNTS.csv ACCOUNTS.csv CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER CURRENCY FINANCIAL_ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | contable cuentas-bancos eliminar BANK_ACCOUNTS.csv CODE | contable asientos-apertura validar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS OPENING_DATE [PRIOR_COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES] | contable asientos-cierre importar cp1252|cp850 CCI.dbf CID.dbf [ACCOUNTS.csv] | contable asientos-cierre listar RULES.csv [QUERY] | contable asientos-cierre emitir RULES.csv SEQUENCE | contable asientos-cierre agregar RULES.csv ACCOUNTS.csv SEQUENCE RULE DESCRIPTION VOUCHER T|S|X ACCOUNT TARGET|- | contable asientos-cierre modificar RULES.csv ACCOUNTS.csv ROW SEQUENCE RULE DESCRIPTION VOUCHER T|S|X ACCOUNT TARGET|- | contable asientos-cierre eliminar RULES.csv ROW | contable asientos-diferencia-cambio importar CTG.csv | contable asientos-diferencia-cambio generar-diferencia PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM [COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES] | contable consolidacion verificar STATES JOURNAL ACCOUNTS RATES YYYY-MM [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable consolidacion previo|definitivo PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable consolidacion consultar PERIODS YYYY-MM | contable consolidacion reabrir PERIODS YYYY-MM | contable comprobantes finalizar PERIODS STATES JOURNAL ACCOUNTS SUBJOURNAL VOUCHER [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable comprobantes modificar PERIODS STATES JOURNAL VOUCHER ACCOUNTS SUBJOURNALS [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable comprobantes consultar JOURNAL SUBJOURNAL VOUCHER | {COMPROBANTES_REGISTRAR_USAGE} | contable plan-cuentas modificar ACCOUNTS JOURNAL CODE NAME TYPE | contable plan-cuentas configurar ACCOUNTS CODE REQUIRES_COST_CENTER M|A DEBIT_DESTINATION|- CREDIT_DESTINATION|- | contable plan-cuentas configurar-control ACCOUNTS TYPES CODE LEVEL|- ANNEX|- REFERENCE_ANNEX|- DOCREF:S|N DUE:S|N DOCREF2:S|N CURRENCY:MN|US|- BANK_RECON:S|N AREA:S|N INFLATION_ADJUSTMENT:S|N PAYMENT_METHOD:S|N TAX_RATE:1|2|- | contable plan-cuentas formatos importar CTG.csv | contable plan-cuentas formatos configurar ACCOUNTS.csv FORMATS.csv CODE BALANCE|- FUNCTION|- NATURE|- COST|- | contable plan-cuentas formatos configurar-alternos ACCOUNTS.csv FORMATS.csv CODE INCOME_EXPENSES|- COSTS|- BALANCE|- FUNCTION|- NATURE|- | contable comprobantes agregar PERIODS JOURNAL.csv VOUCHER.csv ACCOUNTS.csv SUBJOURNALS.csv [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable comprobantes agregar-auto PERIODS JOURNAL VOUCHER ACCOUNTS NUMERATION.csv JOURNAL_OUT.csv NUMERATION_OUT.csv SUBJOURNALS.csv [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable plan-cuentas agregar ACCOUNTS.csv CODE NAME TYPE | contable plan-cuentas consultar ACCOUNTS.csv [QUERY] | contable centros-costo listar COST_CENTROS.csv [QUERY] | contable transferencias agregar TRANSFERS.csv CENTERS.csv ACCOUNTS.csv CENTER DEBIT CREDIT FACTOR | contable transferencias modificar TRANSFERS.csv CENTERS.csv ACCOUNTS.csv ROW CENTER DEBIT CREDIT FACTOR | contable transferencias eliminar TRANSFERS.csv ROW | contable numeracion-comprobantes listar NUMERATION.csv [QUERY] | contable numeracion-comprobantes agregar NUMERATION.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL LAST_NUMBER | contable numeracion-comprobantes modificar NUMERATION.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL LAST_NUMBER | contable numeracion-comprobantes eliminar NUMERATION.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL | contable balance-comprobacion PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES] | contable balance-comprobacion nivel PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM 2|3|4 MN|US [COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES] | contable documentos pendientes|saldo-anexo STATES JOURNAL ACCOUNTS YYYY-MM-DD ACCOUNT_START ACCOUNT_END COST_CENTERS|- ANNEXES DOCUMENT_TYPES [--cancelados] | contable inventory DBF_DIRECTORY | contable export cp1252|cp850 TABLE.dbf | contable export-raw TABLE.dbf | contable check-vouchers DETAILS.csv ACCOUNTS.csv | contable account-totals DETAILS.csv ACCOUNTS.csv | contable journal-check JOURNAL.csv ACCOUNTS.csv [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES] | contable import-accounts CPL.csv | contable journal-ledger JOURNAL.csv ACCOUNTS.csv [COST_CENTERS] [ANNEXES] [DOCUMENT_TYPES]"
        );
        eprintln!("       {COMPROBANTES_SITUACION_USAGE}");
        eprintln!("       {COMPROBANTES_COPIAR_USAGE}");
        eprintln!("       {COMPROBANTES_CONVERTIR_USAGE}");
        eprintln!("       {COMPROBANTES_CONVERTIR_DETALLE_USAGE}");
        eprintln!("       {COMPROBANTES_RELACION_USAGE}");
        eprintln!("       {COMPROBANTES_TOTALES_USAGE}");
        eprintln!("       {COMPROBANTES_FALTANTES_USAGE}");
        eprintln!("       {COMPROBANTES_ELIMINAR_USAGE}");
        eprintln!("       {COMPROBANTES_REGISTRAR_USAGE}");
        eprintln!("       {COMPROBANTES_REGISTRAR_AUTO_USAGE}");
        eprintln!("       {COMPROBANTES_PAGO_USAGE}");
        eprintln!("       {CTBANC01_USAGE}");
        eprintln!("       {CTBANC02_USAGE}");
        eprintln!(
            "       contable tipo-pago-programa medios importar CTG.csv | contable tipo-pago-programa importar PGP01|PGP02 PGP.csv | contable tipo-pago-programa listar SETTINGS.csv [QUERY] | contable tipo-pago-programa configurar SETTINGS.csv METHODS.csv PGP01|PGP02 SP|CO PROGRAM USER YYYY-MM-DD SELECTION.csv"
        );
        eprintln!(
            "       contable asientos-apertura generar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS OPENING_DATE MN|US|AMBAS [PRIOR_COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {ASIENTOS_CIERRE_GENERAR_USAGE}");
        eprintln!(
            "       contable asientos-fasb52 importar CTG.csv | contable asientos-fasb52 calcular PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-comprobacion monedas PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [ACCOUNT_START ACCOUNT_END] [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-comprobacion ocho PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable sumas-saldos PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US S|N registral|2|3|4 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-general analitico PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-general analisis PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-general doce-meses PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 S|M 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ganancias-perdidas mes-acumulado PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 11|13|21|23 mes|acumulado|ambos [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ganancias-perdidas analisis PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 11|13|21|23 S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost07 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable costos centro-rubro-cuenta PERIODS STATES JOURNAL ACCOUNTS FORMATS RATES YYYY-MM MN|US COST_CENTERS CENTER_START CENTER_END rubro|cuenta [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost31 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END S|N [--references ANNEXES DOCUMENT_TYPES]"
        );
        std::process::exit(2);
    };
    if let Err(error) = result {
        if error
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return;
        }
        eprintln!("contable: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_descriptor_and_rejects_bad_record_length() {
        let mut dbf = vec![0; 65];
        dbf[8..10].copy_from_slice(&65u16.to_le_bytes());
        dbf[10..12].copy_from_slice(&11u16.to_le_bytes());
        dbf[32..36].copy_from_slice(b"CODE");
        dbf[43] = b'C';
        dbf[48] = 10;
        dbf[64] = 13;
        assert_eq!(fields(&dbf).unwrap(), vec![("CODE".into(), 'C', 10, 0)]);
        dbf[10] = 12;
        assert!(fields(&dbf).is_err());
    }
    #[test]
    fn quotes_csv() {
        assert_eq!(csv("a,\"b"), "\"a,\"\"b\"");
    }
}
