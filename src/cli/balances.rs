use crate::contabilidad;
use std::{io, path::Path};

use super::optional_path;

pub(super) fn emitir_balance_comprobacion(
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

pub(super) fn emitir_balance_comprobacion_monedas(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let exchange_rate_flag = std::ffi::OsStr::new("--exchange-rate");
    let exchange_rate_count = args
        .iter()
        .filter(|argument| argument.as_os_str() == exchange_rate_flag)
        .count();
    if exchange_rate_count > 1 {
        return Err("--exchange-rate may be supplied only once".into());
    }
    let include_exchange_rate = exchange_rate_count == 1;
    let normalized_args = args
        .iter()
        .filter(|argument| argument.as_os_str() != exchange_rate_flag)
        .cloned()
        .collect::<Vec<_>>();
    let args = normalized_args.as_slice();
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
        include_exchange_rate,
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_balance_comprobacion_ocho(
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

pub(super) fn emitir_sumas_saldos(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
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

pub(super) fn emitir_balance_general_analitico(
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

pub(super) fn emitir_balance_general_analisis(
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

pub(super) fn emitir_balance_general_doce_meses(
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
