use super::{contabilidad, optional_path};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn dispatch(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    let command = args.get(1)?.to_str()?;
    let result = match command {
        "ctcost13" => emitir_ctcost13(args),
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
