use crate::contabilidad;
use std::{ffi::OsString, io, path::Path};

fn optional_path(args: &[OsString], index: usize) -> Option<&Path> {
    args.get(index)
        .filter(|path| path.as_os_str() != "-")
        .map(Path::new)
}

pub(super) fn emitir_ctlibr51(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let states = optional_path(args, 5);
    contabilidad::ctlibr51::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        states,
        contabilidad::ctlibr51::Selection {
            currency: &args[6].to_string_lossy(),
            subjournal_start: &args[7].to_string_lossy(),
            subjournal_end: &args[8].to_string_lossy(),
            glosa: &args[9].to_string_lossy(),
            voucher_totals: &args[10].to_string_lossy(),
            extended_name: &args[11].to_string_lossy(),
            print_date: &args[12].to_string_lossy(),
            report_date: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr52(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr52::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctlibr52::Selection {
            month: &args[6].to_string_lossy(),
            currency: &args[7].to_string_lossy(),
            subjournal_start: &args[8].to_string_lossy(),
            subjournal_end: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr32(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 13 | 14) {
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
    contabilidad::ctlibr32::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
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

pub(super) fn emitir_ctlibr33(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr33 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr33 requires the annex CSV for client identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr33::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr34(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr34 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr34 requires the annex CSV for report identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr34::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr35(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr35 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr35 requires the annex CSV for report identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr35::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr36(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr36 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr36 requires the annex CSV for consolidation")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr36::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr89(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr89 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 15 | 16) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 15 {
        None
    } else {
        optional_path(args, 15)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr89 requires the annex CSV for consolidation")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr89::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Path::new(&args[10]),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn ejecutar_ctlibr89(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    match args.get(2).map(|value| value.to_string_lossy().into_owned()).as_deref() {
        Some("emitir") if matches!(args.len(), 18 | 19) => emitir_ctlibr89(args),
        Some("cuentas") => {
            let operation = args.get(3).map(|value| value.to_string_lossy().into_owned());
            let output = io::stdout().lock();
            match operation.as_deref() {
                Some("crear") if args.len() == 4 => contabilidad::ctlibr89::crear_cuentas(output),
                Some("listar") if args.len() == 6 => contabilidad::ctlibr89::listar_cuentas(
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    output,
                ),
                Some("consultar") if args.len() == 7 => {
                    contabilidad::ctlibr89::consultar_cuenta(
                        Path::new(&args[4]),
                        &args[5].to_string_lossy(),
                        Path::new(&args[6]),
                        output,
                    )
                }
                Some("agregar") | Some("modificar") if args.len() == 8 => {
                    let operation = args[3].to_string_lossy();
                    let function = if operation == "agregar" {
                        contabilidad::ctlibr89::agregar_cuenta
                    } else {
                        contabilidad::ctlibr89::modificar_cuenta
                    };
                    function(
                        Path::new(&args[4]),
                        &args[5].to_string_lossy(),
                        &args[6].to_string_lossy(),
                        Path::new(&args[7]),
                        output,
                    )
                }
                Some("eliminar") if args.len() == 7 => {
                    contabilidad::ctlibr89::eliminar_cuenta(
                        Path::new(&args[4]),
                        &args[5].to_string_lossy(),
                        output,
                    )
                }
                _ => Err("usage: contable ctlibr89 cuentas crear|listar|consultar|agregar|modificar|eliminar ...".into()),
            }
        }
        _ => Err("usage: contable ctlibr89 emitir ... | cuentas crear|listar|consultar|agregar|modificar|eliminar ...".into()),
    }
}

pub(super) fn emitir_ctlibr311(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr311 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 12 | 13) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 12 {
        None
    } else {
        optional_path(args, 12)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr311 requires the annex CSV for worker identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr311::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr312(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr312 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr312 requires the annex CSV for provider identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr312::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr313(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr313 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 13 | 14) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 13 {
        None
    } else {
        optional_path(args, 13)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr313 requires the annex CSV for identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr313::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr314(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr314 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 11 | 12) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 11 {
        None
    } else {
        optional_path(args, 11)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr314 requires the annex CSV for worker identities")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr314::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr315(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr315 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 10 | 11) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 10 {
        None
    } else {
        optional_path(args, 10)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr315 requires the annex CSV for level 3 balances")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr315::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        annexes,
        document_types,
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        cost_centers,
        io::stdout().lock(),
    )
}

pub(super) fn ejecutar_ctlibr315(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).is_some_and(|value| value == "configuracion") {
        let operation = args
            .get(3)
            .map(|value| value.to_string_lossy().into_owned());
        let output = io::stdout().lock();
        return match operation.as_deref() {
            Some("crear") if args.len() == 4 => {
                contabilidad::ctlibr315::crear_configuracion(output)
            }
            Some("listar") if args.len() == 6 => {
                contabilidad::ctlibr315::listar_configuracion(
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    output,
                )
            }
            Some("consultar") if args.len() == 7 => {
                contabilidad::ctlibr315::consultar_configuracion(
                    Path::new(&args[4]),
                    &args[5].to_string_lossy(),
                    Path::new(&args[6]),
                    output,
                )
            }
            Some("agregar") if args.len() == 8 => {
                contabilidad::ctlibr315::agregar_configuracion(
                    Path::new(&args[4]),
                    &args[5].to_string_lossy(),
                    &args[6].to_string_lossy(),
                    Path::new(&args[7]),
                    output,
                )
            }
            Some("modificar") if args.len() == 9 => {
                contabilidad::ctlibr315::modificar_configuracion(
                    Path::new(&args[4]),
                    &args[5].to_string_lossy(),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    Path::new(&args[8]),
                    output,
                )
            }
            Some("eliminar") if args.len() == 6 => {
                contabilidad::ctlibr315::eliminar_configuracion(
                    Path::new(&args[4]),
                    &args[5].to_string_lossy(),
                    output,
                )
            }
            _ => Err("usage: contable ctlibr315 configuracion crear|listar|consultar|agregar|modificar|eliminar ...".into()),
        };
    }
    if matches!(args.len(), 13 | 14) {
        return emitir_ctlibr315(args);
    }
    Err("usage: contable ctlibr315 PERIODS STATES JOURNAL ACCOUNTS RATES CONFIGURATION YYYY-MM MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES | configuracion crear|listar|consultar|agregar|modificar|eliminar ...".into())
}

pub(super) fn emitir_ctlibr317(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let (cost_centers, annexes, document_types) = match references {
        Some(10 | 11) if args.len() == references.unwrap() + 3 => {
            let references = references.unwrap();
            let cost_centers = if references == 10 {
                None
            } else {
                optional_path(args, 10)
            };
            (
                cost_centers,
                optional_path(args, references + 1),
                optional_path(args, references + 2),
            )
        }
        None if args.len() == 10 => (None, None, None),
        None if args.len() == 11 => (optional_path(args, 10), None, None),
        _ => {
            return Err("ctlibr317 accepts an optional cost-center CSV and optional --references ANNEXES DOCUMENT_TYPES".into());
        }
    };
    contabilidad::ctlibr317::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr316(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    let Some(references) = references else {
        return Err("ctlibr316 requires --references ANNEXES DOCUMENT_TYPES".into());
    };
    if !matches!(references, 12 | 13) || args.len() != references + 3 {
        return Err("--references must follow the optional cost-center CSV and needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == 12 {
        None
    } else {
        optional_path(args, 12)
    };
    let annexes = optional_path(args, references + 1)
        .ok_or("ctlibr316 requires the shareholder annex CSV")?;
    let document_types = optional_path(args, references + 2);
    contabilidad::ctlibr316::emitir(
        Path::new(&args[2]),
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
}

pub(super) fn ejecutar_ctlibr316(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).is_some_and(|value| value == "configuracion") {
        let section = args
            .get(3)
            .map(|value| value.to_string_lossy().into_owned());
        let operation = args
            .get(4)
            .map(|value| value.to_string_lossy().into_owned());
        let output = io::stdout().lock();
        return match (section.as_deref(), operation.as_deref()) {
            (Some("capital"), Some("crear")) if args.len() == 5 => {
                contabilidad::ctlibr316::crear_capital_configuracion(output)
            }
            (Some("capital"), Some("listar")) if args.len() == 6 => {
                contabilidad::ctlibr316::listar_capital_configuracion(Path::new(&args[5]), output)
            }
            (Some("capital"), Some("consultar")) if args.len() == 7 => {
                contabilidad::ctlibr316::consultar_capital_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    output,
                )
            }
            (Some("capital"), Some("agregar")) if args.len() == 11 => {
                contabilidad::ctlibr316::agregar_capital_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    &args[9].to_string_lossy(),
                    &args[10].to_string_lossy(),
                    output,
                )
            }
            (Some("capital"), Some("modificar")) if args.len() == 12 => {
                contabilidad::ctlibr316::modificar_capital_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    &args[9].to_string_lossy(),
                    &args[10].to_string_lossy(),
                    &args[11].to_string_lossy(),
                    output,
                )
            }
            (Some("capital"), Some("eliminar")) if args.len() == 7 => {
                contabilidad::ctlibr316::eliminar_capital_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    output,
                )
            }
            (Some("accionistas"), Some("crear")) if args.len() == 5 => {
                contabilidad::ctlibr316::crear_accionistas_configuracion(output)
            }
            (Some("accionistas"), Some("listar")) if args.len() == 8 => {
                contabilidad::ctlibr316::listar_accionistas_configuracion(
                    Path::new(&args[5]),
                    Path::new(&args[6]),
                    Path::new(&args[7]),
                    output,
                )
            }
            (Some("accionistas"), Some("consultar")) if args.len() == 9 => {
                contabilidad::ctlibr316::consultar_accionista_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    Path::new(&args[7]),
                    Path::new(&args[8]),
                    output,
                )
            }
            (Some("accionistas"), Some("agregar")) if args.len() == 11 => {
                contabilidad::ctlibr316::agregar_accionista_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    Path::new(&args[9]),
                    Path::new(&args[10]),
                    output,
                )
            }
            (Some("accionistas"), Some("modificar")) if args.len() == 12 => {
                contabilidad::ctlibr316::modificar_accionista_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    &args[9].to_string_lossy(),
                    Path::new(&args[10]),
                    Path::new(&args[11]),
                    output,
                )
            }
            (Some("accionistas"), Some("eliminar")) if args.len() == 7 => {
                contabilidad::ctlibr316::eliminar_accionista_configuracion(
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    output,
                )
            }
            _ => Err("usage: contable ctlibr316 configuracion capital|accionistas crear|listar|consultar|agregar|modificar|eliminar ...".into()),
        };
    }
    if matches!(args.len(), 15 | 16) {
        return emitir_ctlibr316(args);
    }
    Err("usage: contable ctlibr316 PERIODS STATES JOURNAL ACCOUNTS RATES CAPITAL_CONFIG SHAREHOLDERS SHARE_TYPES YYYY MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES | configuracion capital|accionistas ...".into())
}

pub(super) fn emitir_ctlibr61(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr61::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 5),
        contabilidad::ctlibr61::Selection {
            currency: &args[6].to_string_lossy(),
            account_start: &args[7].to_string_lossy(),
            account_end: &args[8].to_string_lossy(),
            glosa: &args[9].to_string_lossy(),
            extended_name: &args[10].to_string_lossy(),
            print_date: &args[11].to_string_lossy(),
            report_date: &args[12].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr11(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr11::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctlibr11::Selection {
            month: &args[7].to_string_lossy(),
            account_start: &args[8].to_string_lossy(),
            account_end: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
            glosa: &args[11].to_string_lossy(),
            extended_name: &args[12].to_string_lossy(),
            print_date: &args[13].to_string_lossy(),
            report_date: &args[14].to_string_lossy(),
            contra_summary: &args[15].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr12(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 14 || args.len() != 17)
        || (references.is_none() && args.len() != 14)
    {
        return Err("ctlibr12 references must be --references ANNEXES|- DOCUMENT_TYPES|-".into());
    }
    contabilidad::ctlibr12::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        references.and_then(|index| optional_path(args, index + 1)),
        references.and_then(|index| optional_path(args, index + 2)),
        contabilidad::ctlibr12::Selection {
            month: &args[8].to_string_lossy(),
            bank_code: &args[9].to_string_lossy(),
            glosa: &args[10].to_string_lossy(),
            extended_name: &args[11].to_string_lossy(),
            print_date: &args[12].to_string_lossy(),
            report_date: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn ejecutar_ctlibr82(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    match (
        args.get(2)
            .map(|value| value.to_string_lossy().into_owned())
            .as_deref(),
        args.len(),
    ) {
        (Some("inicializar"), 3) => contabilidad::ctlibr82::inicializar(io::stdout().lock()),
        (Some("preparar-ctgnd"), 5) => contabilidad::ctlibr82::preparar_ctgnd(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("preparar-ctgnd"), 6) => {
            contabilidad::ctlibr82::preparar_ctgnd_con_correcciones(
                Path::new(&args[3]),
                Some(Path::new(&args[5])),
                &args[4].to_string_lossy(),
                io::stdout().lock(),
            )
        }
        (Some("emitir"), 7) => contabilidad::ctlibr82::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        ),
        _ => Err("usage: contable ctlibr82 inicializar | preparar-ctgnd CTGND.csv YYYY-MM [CTLIBC82.csv] | emitir PLE82.csv YYYY-MM RUC OUTPUT_DIR".into()),
    }
}

pub(super) fn emitir_ctlibr101(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let output = io::stdout().lock();
    let operation = args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned());
    match operation.as_deref() {
        Some("crear") if args.len() == 3 => contabilidad::ctlibr101::crear(output),
        Some("listar") if args.len() == 4 => {
            contabilidad::ctlibr101::listar(Path::new(&args[3]), output)
        }
        Some("consultar") if args.len() == 5 => contabilidad::ctlibr101::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            output,
        ),
        Some("agregar") if args.len() == 10 => contabilidad::ctlibr101::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            output,
        ),
        Some("modificar") if args.len() == 10 => contabilidad::ctlibr101::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            output,
        ),
        Some("eliminar") if args.len() == 5 => contabilidad::ctlibr101::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            output,
        ),
        _ => Err(
            "usage: contable ctlibr101 crear|listar|consultar|agregar|modificar|eliminar ..."
                .into(),
        ),
    }
}

pub(super) fn emitir_ctlibr1013(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr1013::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr102(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr102::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlibr103(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr103::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        io::stdout().lock(),
    )
}

pub(super) fn plantilla_ctlibr103() -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctlibr103::plantilla_rubros(io::stdout().lock())
}
