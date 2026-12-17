use crate::contabilidad;
use std::{
    io,
    path::{Path, PathBuf},
};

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

pub(super) fn emitir_ctbalc01(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if !(6..=9).contains(&args.len()) {
        return Err(
            "ctbalc01 needs journal, accounts, month, currency, and optional report flags".into(),
        );
    }
    let mut include_movements = false;
    let mut include_movements_seen = false;
    let mut balances = None;
    let mut balances_seen = false;
    let mut index = 6;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--incluir-movimientos" if !include_movements_seen => {
                include_movements = true;
                include_movements_seen = true;
                index += 1;
            }
            "--balances" if !balances_seen && index + 1 < args.len() => {
                balances = Some(Path::new(&args[index + 1]));
                balances_seen = true;
                index += 2;
            }
            "--balances" => {
                return Err("--balances needs a CTBALH CSV path and may appear once".into());
            }
            "--incluir-movimientos" => {
                return Err("--incluir-movimientos may appear only once".into());
            }
            option => return Err(format!("unsupported ctbalc01 option {option}").into()),
        }
    }
    contabilidad::ctbalc01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        include_movements,
        balances,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc01_detalle(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 8 {
        return Err(
            "ctbalc01 detalle needs journal, accounts, month, currency, and account".into(),
        );
    }
    let mut annexes = None;
    let mut general_tables = None;
    let mut annexes_seen = false;
    let mut general_tables_seen = false;
    let mut index = 8;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => {
                return Err("--annexes needs an annexes CSV path and may appear once".into());
            }
            "--tables" if !general_tables_seen && index + 1 < args.len() => {
                general_tables = Some(Path::new(&args[index + 1]));
                general_tables_seen = true;
                index += 2;
            }
            "--tables" => {
                return Err("--tables needs a general-table CSV path and may appear once".into());
            }
            option => return Err(format!("unsupported ctbalc01 detalle option {option}").into()),
        }
    }
    contabilidad::ctbalc01::emitir_detalle(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        annexes,
        general_tables,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc01_anexos(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 8 {
        return Err("ctbalc01 anexos needs journal, accounts, month, currency, and account".into());
    }
    let mut annexes = None;
    let mut include_movements = false;
    let mut annexes_seen = false;
    let mut include_movements_seen = false;
    let mut index = 8;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => {
                return Err("--annexes needs an annexes CSV path and may appear once".into());
            }
            "--incluir-movimientos" if !include_movements_seen => {
                include_movements = true;
                include_movements_seen = true;
                index += 1;
            }
            "--incluir-movimientos" => {
                return Err("--incluir-movimientos may appear only once".into());
            }
            option => return Err(format!("unsupported ctbalc01 anexos option {option}").into()),
        }
    }
    contabilidad::ctbalc01::emitir_anexos(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        include_movements,
        annexes,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc13(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() >= 3 && args[2] == "resultados" {
        return emitir_ctbalc13_resultados(args);
    }
    if args.len() < 10 || args[2] != "detalle" {
        return Err(
            "ctbalc13 detalle needs journal, accounts, month, currency, account, annex type, and annex"
                .into(),
        );
    }
    let mut annexes = None;
    let mut tables = None;
    let mut annexes_seen = false;
    let mut tables_seen = false;
    let mut index = 10;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => return Err("--annexes needs a path and may appear once".into()),
            "--tables" if !tables_seen && index + 1 < args.len() => {
                tables = Some(Path::new(&args[index + 1]));
                tables_seen = true;
                index += 2;
            }
            "--tables" => return Err("--tables needs a path and may appear once".into()),
            option => return Err(format!("unsupported ctbalc13 option {option}").into()),
        }
    }
    contabilidad::ctbalc13::emitir_ctbalc13_detalle(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        annexes,
        tables,
        io::stdout().lock(),
    )
}

fn emitir_ctbalc13_resultados(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 12 || args[2] != "resultados" {
        return Err(
            "ctbalc13 resultados needs journal, accounts, month, currency, route, scope, account, annex type, and annex"
                .into(),
        );
    }
    let route = args[7].to_string_lossy();
    let cost_center = match route.as_ref() {
        "02" => None,
        "03" if args.len() >= 13 => Some(args[12].to_string_lossy()),
        "03" => return Err("ctbalc13 route 03 needs a cost center".into()),
        _ => return Err("ctbalc13 route must be 02 or 03".into()),
    };
    let mut annexes = None;
    let mut tables = None;
    let mut annexes_seen = false;
    let mut tables_seen = false;
    let mut index = if cost_center.is_some() { 13 } else { 12 };
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => return Err("--annexes needs a path and may appear once".into()),
            "--tables" if !tables_seen && index + 1 < args.len() => {
                tables = Some(Path::new(&args[index + 1]));
                tables_seen = true;
                index += 2;
            }
            "--tables" => return Err("--tables needs a path and may appear once".into()),
            option => return Err(format!("unsupported ctbalc13 option {option}").into()),
        }
    }
    contabilidad::ctbalc13::emitir_ctbalc13_resultados(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        route.as_ref(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_center.as_deref(),
        annexes,
        tables,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc14(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 13 || args[2] != "detalle" {
        return Err("ctbalc14 detalle needs journal, accounts, month, currency, mode, account, annex type/code, and document type/number".into());
    }
    let mut annexes = None;
    let mut tables = None;
    let mut annexes_seen = false;
    let mut tables_seen = false;
    let mut index = 13;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => return Err("--annexes needs a path and may appear once".into()),
            "--tables" if !tables_seen && index + 1 < args.len() => {
                tables = Some(Path::new(&args[index + 1]));
                tables_seen = true;
                index += 2;
            }
            "--tables" => return Err("--tables needs a path and may appear once".into()),
            option => return Err(format!("unsupported ctbalc14 option {option}").into()),
        }
    }
    contabilidad::ctbalc14::emitir_detalle(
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
        annexes,
        tables,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc16(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 8 || args[2] != "detalle" {
        return Err(
            "ctbalc16 detalle needs CTCOMC, CTCOMD, UTFREC|- and a subjournal/voucher key".into(),
        );
    }
    let utfrec = (args[5] != "-").then(|| Path::new(&args[5]));
    contabilidad::ctbalc16::emitir_detalle(
        Path::new(&args[3]),
        Path::new(&args[4]),
        utfrec,
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc17(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 10 || args[2] != "detalle" {
        return Err(
            "ctbalc17 detalle needs CTCOMD, optional CTPLAN/CTANEX/CTTABL (use - when absent), and a subjournal/voucher/sequence key"
                .into(),
        );
    }
    contabilidad::ctbalc17::emitir_detalle(
        Path::new(&args[3]),
        (args[4] != "-").then(|| Path::new(&args[4])),
        (args[5] != "-").then(|| Path::new(&args[5])),
        (args[6] != "-").then(|| Path::new(&args[6])),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalc18(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() >= 3 && args[2] == "resultados" {
        return emitir_ctbalc18_resultados(args);
    }
    if args.len() < 10 || args[2] != "detalle" {
        return Err(
            "ctbalc18 detalle needs journal, accounts, month, currency, account, annex type, and annex"
                .into(),
        );
    }
    let mut annexes = None;
    let mut annexes_seen = false;
    let mut index = 10;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => return Err("--annexes needs a path and may appear once".into()),
            option => return Err(format!("unsupported ctbalc18 option {option}").into()),
        }
    }
    contabilidad::ctbalc18::emitir_ctbalc18_saldos_documento(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        annexes,
        io::stdout().lock(),
    )
}

fn emitir_ctbalc18_resultados(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 12 {
        return Err(
            "ctbalc18 resultados needs journal, accounts, month, currency, route, scope, account, annex type, and annex"
                .into(),
        );
    }
    let route = args[7].to_string_lossy();
    let (cost_center, options_start) = match route.as_ref() {
        "02" if args.len() >= 12 => (None, 12),
        "03" if args.len() >= 13 => (Some(args[12].to_string_lossy()), 13),
        "02" => return Err("ctbalc18 route 02 is missing selection arguments".into()),
        "03" => return Err("ctbalc18 route 03 needs a cost center".into()),
        _ => return Err("ctbalc18 route must be 02 or 03".into()),
    };
    let mut annexes = None;
    let mut annexes_seen = false;
    let mut index = options_start;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--annexes" if !annexes_seen && index + 1 < args.len() => {
                annexes = Some(Path::new(&args[index + 1]));
                annexes_seen = true;
                index += 2;
            }
            "--annexes" => return Err("--annexes needs a path and may appear once".into()),
            option => return Err(format!("unsupported ctbalc18 option {option}").into()),
        }
    }
    contabilidad::ctbalc18::emitir_ctbalc18_resultados(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &route,
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_center.as_deref(),
        annexes,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctbalh11(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 9 {
        return Err(
            "ctbalh11 needs CTPLAN, initial/final period, currency, account range, and CTBALH CSV"
                .into(),
        );
    }
    let mut balance_paths = Vec::new();
    let mut closing_inputs = Vec::new();
    let mut include_opening = false;
    let mut opening_seen = false;
    let mut index = 8;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--saldo-inicial" if !opening_seen => {
                include_opening = true;
                opening_seen = true;
                index += 1;
            }
            "--saldo-inicial" => {
                return Err("--saldo-inicial may appear once".into());
            }
            "--cierre" if index + 3 < args.len() => {
                let year_text = args[index + 1].to_string_lossy();
                if year_text.len() != 4 || !year_text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err("--cierre year must be a four-digit year".into());
                }
                let year = year_text.parse::<u16>()?;
                closing_inputs.push(contabilidad::ctbalh11::ClosingInput {
                    year,
                    headers: PathBuf::from(&args[index + 2]),
                    details: PathBuf::from(&args[index + 3]),
                });
                index += 4;
            }
            "--cierre" => return Err("--cierre needs YEAR CTCOMC.csv CTCOMD.csv".into()),
            option if option.starts_with("--") => {
                return Err(format!("unsupported ctbalh11 option {option}").into());
            }
            _ => {
                balance_paths.push(PathBuf::from(&args[index]));
                index += 1;
            }
        }
    }
    if balance_paths.is_empty() {
        return Err("ctbalh11 needs at least one CTBALH CSV".into());
    }
    contabilidad::ctbalh11::emitir(
        Path::new(&args[2]),
        &balance_paths,
        &closing_inputs,
        &args[3].to_string_lossy(),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        include_opening,
        io::stdout().lock(),
    )
}
