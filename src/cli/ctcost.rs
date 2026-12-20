use super::{contabilidad, optional_path};
use std::{error::Error, ffi::OsString, io, path::Path};

pub const CTCOST28_USAGE: &str = "usage: contable ctcost28 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS ANNEXES DOCUMENT_TYPES YYYY-MM MN|US CENTER_START CENTER_END detallado|resumen voucher|document [--annex-range TYPE_START CODE_START TYPE_END CODE_END]";

pub(super) fn dispatch(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    let command = args.get(1)?.to_str()?;
    let result = match command {
        "ctcost28" => emitir_ctcost28(args),
        "ctcost13" => emitir_ctcost13(args),
        "ctcost14" => emitir_ctcost14(args),
        "ctcost30" if matches!(args.len(), 15 | 18) => emitir_ctcost30(args),
        "ctcost31" if matches!(args.len(), 14 | 17) => emitir_ctcost31(args),
        "ctcost32" if matches!(args.len(), 15 | 18) => emitir_ctcost32(args),
        "ctcost33" if matches!(args.len(), 11 | 14) => emitir_ctcost33(args),
        "ctcost34" if matches!(args.len(), 14 | 17) => emitir_ctcost34(args),
        "ctcost35" if matches!(args.len(), 13 | 16) => emitir_ctcost35(args),
        _ => return None,
    };
    Some(result)
}

fn emitir_ctcost28(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if !matches!(args.len(), 17 | 22) {
        return Err(CTCOST28_USAGE.into());
    }
    let annex_type_start;
    let annex_code_start;
    let annex_type_end;
    let annex_code_end;
    let annex_range = if args.len() == 22 {
        if args[17] != "--annex-range" {
            return Err("--annex-range must follow the report options".into());
        }
        annex_type_start = args[18].to_string_lossy().into_owned();
        annex_code_start = args[19].to_string_lossy().into_owned();
        annex_type_end = args[20].to_string_lossy().into_owned();
        annex_code_end = args[21].to_string_lossy().into_owned();
        Some(contabilidad::ctcost28::AnnexRange {
            type_start: &annex_type_start,
            code_start: &annex_code_start,
            type_end: &annex_type_end,
            code_end: &annex_code_end,
        })
    } else {
        None
    };
    contabilidad::ctcost28::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Path::new(&args[10]),
        contabilidad::ctcost28::Selection {
            month: &args[11].to_string_lossy(),
            currency: &args[12].to_string_lossy(),
            center_start: &args[13].to_string_lossy(),
            center_end: &args[14].to_string_lossy(),
            detail_mode: &args[15].to_string_lossy(),
            date_basis: &args[16].to_string_lossy(),
            annex_range,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost13(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 9 {
        return Err(contabilidad::ctcost13::USAGE.into());
    }
    contabilidad::ctcost13::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctcost14(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 13 {
        return Err(contabilidad::ctcost14::USAGE.into());
    }
    contabilidad::ctcost14::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctcost14::Selection {
            period_start: &args[5].to_string_lossy(),
            period_end: &args[6].to_string_lossy(),
            currency: &args[7].to_string_lossy(),
            account_start: &args[8].to_string_lossy(),
            account_end: &args[9].to_string_lossy(),
            breakdown: &args[10].to_string_lossy(),
            consolidate_class6: &args[11].to_string_lossy(),
            page_break: &args[12].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost30(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 15 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 15) {
        return Err("--references must follow the subtotal and pagination options".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let subtotals = match args[13].to_string_lossy().as_ref() {
        "rubro" => contabilidad::ctcost30::Subtotals::Rubric,
        "cuenta" => contabilidad::ctcost30::Subtotals::Account,
        _ => return Err("subtotals must be rubro or cuenta".into()),
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost30::emitir(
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
        subtotals,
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

fn emitir_ctcost32(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 15 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 15) {
        return Err("--references must follow the cost-center, account, and glosa options".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost32::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        contabilidad::ctcost32::Selection {
            month: &args[8].to_string_lossy(),
            center_start: &args[9].to_string_lossy(),
            center_end: &args[10].to_string_lossy(),
            account_start: &args[11].to_string_lossy(),
            account_end: &args[12].to_string_lossy(),
            glosa: &args[13].to_string_lossy(),
            opposite_sign: &args[14].to_string_lossy(),
        },
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost33(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 11 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 11) {
        return Err("--references must follow the currency option".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost33::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost34(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 14 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 14) {
        return Err("--references must follow the cost-center level".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    let center_start = args[11].to_string_lossy().into_owned();
    let center_end = args[12].to_string_lossy().into_owned();
    let level = args[13].to_string_lossy().parse::<usize>()?;
    contabilidad::ctcost34::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        contabilidad::ctcost34::Centers {
            start: &center_start,
            end: &center_end,
            level,
        },
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost35(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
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
    contabilidad::ctcost35::emitir(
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
