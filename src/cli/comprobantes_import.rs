use super::{contabilidad, optional_path};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn dispatch(
    args: &[OsString],
    legacy_import_module: Option<&str>,
) -> Option<Result<(), Box<dyn Error>>> {
    let command = args.get(1)?.to_str()?;
    let result = match command {
        "comprobantes" => {
            let operation = args.get(2)?.to_str()?;
            match (
                operation,
                args.get(3).and_then(|value| value.to_str()),
                args.len(),
            ) {
                ("carga-csv", Some("plantilla"), 4) => {
                    contabilidad::comprobantes::carga_csv::plantilla(io::stdout().lock())
                }
                ("carga-csv", Some("validar"), 18 | 20 | 22) => {
                    cargar_comprobantes_csv(args, legacy_import_module)
                }
                ("carga-csv", Some("importar"), 21 | 23 | 25) => {
                    cargar_comprobantes_csv(args, legacy_import_module)
                }
                ("transferir-csv", Some("mes"), 9) | ("transferir-csv", Some("subdiario"), 12) => {
                    transferir_comprobantes_csv(args)
                }
                ("cargar-transferencia", _, 15 | 16) => cargar_transferencia_csv(args),
                _ => return None,
            }
        }
        "ctmovi32" => match (args.get(2).and_then(|value| value.to_str()), args.len()) {
            (Some("validar"), 17 | 18) => cargar_comprobantes_concar(args),
            (Some("importar"), 19 | 20) => cargar_comprobantes_concar(args),
            (Some("validar-dbf"), 18 | 19) => cargar_comprobantes_concar(args),
            (Some("importar-dbf"), 20 | 21) => cargar_comprobantes_concar(args),
            _ => return None,
        },
        "ctmovi54" => match (args.get(2).and_then(|value| value.to_str()), args.len()) {
            (Some("plantilla"), 3) => contabilidad::ctmovi54::plantilla(io::stdout().lock()),
            (Some("validar"), 18) => cargar_comprobantes_ctmovi54(args),
            (Some("importar"), 21) => cargar_comprobantes_ctmovi54(args),
            _ => return None,
        },
        _ => return None,
    };
    Some(result)
}

fn cargar_comprobantes_csv(
    args: &[std::ffi::OsString],
    legacy_module: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::comprobantes::carga_csv::{self, Numbering, Outputs, Sources};

    let (args, exercise_year) = separar_ejercicio_contable(args)?;
    if let Some(module) = legacy_module.filter(|_| exercise_year.is_none()) {
        return Err(format!("{module} requires --exercise-year YYYY").into());
    }
    if let Some(year) = exercise_year {
        carga_csv::validar_ejercicio(Path::new(&args[7]), year)?;
    }

    let general_tables = optional_path(args, if args[3] == "validar" { 17 } else { 20 })
        .ok_or("a general-tables CSV is required")?;
    let numbering = match args[10].to_str() {
        Some("keep") => {
            if args[11] != "-" {
                return Err("keep numbering requires - in the numbering input field".into());
            }
            Numbering::Preserve
        }
        Some("auto") => Numbering::Generate,
        _ => return Err("numbering mode must be keep or auto".into()),
    };
    let numbering_input =
        (numbering == Numbering::Generate && args[11] != "-").then(|| Path::new(&args[11]));
    let sources = Sources {
        periods: Path::new(&args[4]),
        states: Path::new(&args[5]),
        journal: Path::new(&args[6]),
        input: Path::new(&args[7]),
        accounts: Path::new(&args[8]),
        subjournals: Path::new(&args[9]),
        numbering: numbering_input,
        rates: optional_path(args, 12),
        cost_centers: optional_path(args, if args[3] == "validar" { 13 } else { 16 }),
        annexes: optional_path(args, if args[3] == "validar" { 14 } else { 17 }),
        document_types: optional_path(args, if args[3] == "validar" { 15 } else { 18 }),
        areas: optional_path(args, if args[3] == "validar" { 16 } else { 19 }),
        general_tables,
        bank_accounts: optional_path(args, if args[3] == "validar" { 18 } else { 21 }),
        bank_subjournals: optional_path(args, if args[3] == "validar" { 19 } else { 22 }),
    };
    if args[3] == "validar" {
        return carga_csv::validar(sources, numbering, io::stdout().lock());
    }

    let outputs = Outputs {
        journal: Path::new(&args[13]),
        states: Path::new(&args[14]),
        numbering: if numbering == Numbering::Generate {
            if args[15] == "-" {
                return Err("auto numbering requires a numbering output path".into());
            }
            Some(Path::new(&args[15]))
        } else {
            if args[15] != "-" {
                return Err("keep numbering requires - in the numbering output field".into());
            }
            None
        },
    };
    carga_csv::importar(sources, numbering, outputs, io::stdout().lock())
}

fn separar_ejercicio_contable(
    args: &[std::ffi::OsString],
) -> Result<(&[std::ffi::OsString], Option<&str>), Box<dyn std::error::Error>> {
    let Some(index) = args
        .iter()
        .position(|argument| argument == "--exercise-year")
    else {
        return Ok((args, None));
    };
    if index + 2 != args.len() {
        return Err("--exercise-year YYYY must be the final command option".into());
    }
    let year = args[index + 1]
        .to_str()
        .ok_or("exercise year must be four digits between 0001 and 9999")?;
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) || year == "0000" {
        return Err("exercise year must be four digits between 0001 and 9999".into());
    }
    Ok((&args[..index], Some(year)))
}

fn cargar_comprobantes_concar(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::comprobantes::carga_csv::{Outputs, Sources};

    let operation = args[2].to_str().ok_or("unknown CTMOVI32 operation")?;
    let dbf = matches!(operation, "validar-dbf" | "importar-dbf");
    let import = matches!(operation, "importar" | "importar-dbf");
    let input_offset = usize::from(dbf);
    let encoding = if dbf {
        Some(
            args[4]
                .to_str()
                .ok_or("DBF encoding must be cp1252 or cp850")?,
        )
    } else {
        None
    };
    let (cost_center_index, annex_index, document_type_index, area_index, general_table_index) =
        if import {
            (
                14 + input_offset,
                15 + input_offset,
                16 + input_offset,
                17 + input_offset,
                18 + input_offset,
            )
        } else {
            (
                12 + input_offset,
                13 + input_offset,
                14 + input_offset,
                15 + input_offset,
                16 + input_offset,
            )
        };
    let sources = Sources {
        periods: Path::new(&args[6 + input_offset]),
        states: Path::new(&args[7 + input_offset]),
        journal: Path::new(&args[8 + input_offset]),
        input: Path::new(&args[4 + input_offset]),
        accounts: Path::new(&args[9 + input_offset]),
        subjournals: Path::new(&args[10 + input_offset]),
        numbering: None,
        rates: optional_path(args, 11 + input_offset),
        cost_centers: optional_path(args, cost_center_index),
        annexes: optional_path(args, annex_index),
        document_types: optional_path(args, document_type_index),
        areas: optional_path(args, area_index),
        general_tables: Path::new(&args[general_table_index]),
        bank_accounts: None,
        bank_subjournals: None,
    };
    let rate_selection_index = if import {
        19 + input_offset
    } else {
        17 + input_offset
    };
    let rate_selection = match args.get(rate_selection_index) {
        None => None,
        Some(value) if value == "-" => None,
        Some(value) => Some(
            value
                .to_str()
                .ok_or("F conversion rate selection must be UTF-8")?,
        ),
    };
    let exercise = args[3]
        .to_str()
        .ok_or("exercise must be a four-digit year")?;
    let headers = Path::new(&args[4 + input_offset]);
    let details = Path::new(&args[5 + input_offset]);
    if !import {
        if let Some(encoding) = encoding {
            return contabilidad::ctmovi32::validar_dbf(
                exercise,
                encoding,
                headers,
                details,
                rate_selection,
                sources,
                io::stdout().lock(),
            );
        }
        return contabilidad::ctmovi32::validar(
            exercise,
            headers,
            details,
            rate_selection,
            sources,
            io::stdout().lock(),
        );
    }
    let outputs = Outputs {
        journal: Path::new(&args[12 + input_offset]),
        states: Path::new(&args[13 + input_offset]),
        numbering: None,
    };
    if let Some(encoding) = encoding {
        return contabilidad::ctmovi32::importar_dbf(
            exercise,
            encoding,
            headers,
            details,
            rate_selection,
            sources,
            outputs,
            io::stdout().lock(),
        );
    }
    contabilidad::ctmovi32::importar(
        exercise,
        headers,
        details,
        rate_selection,
        sources,
        outputs,
        io::stdout().lock(),
    )
}

fn cargar_comprobantes_ctmovi54(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::comprobantes::carga_csv::{Numbering, Outputs, Sources};

    let import = args[2] == "importar";
    let (rate_index, general_tables_index) = if import { (20, 19) } else { (17, 16) };
    let mode = args[9]
        .to_str()
        .ok_or("numbering mode must be keep or auto")?;
    let numbering = match mode {
        "keep" => {
            if args[10] != "-" {
                return Err("keep numbering uses - instead of a numbering input".into());
            }
            Numbering::Preserve
        }
        "auto" => Numbering::Generate,
        _ => return Err("numbering mode must be keep or auto".into()),
    };
    let rate_selection = match args[rate_index].to_str() {
        Some("-") => None,
        Some(selection @ ("buy" | "sell")) => Some(selection),
        _ => return Err("F conversion rate selection must be buy, sell, or -".into()),
    };
    let sources = Sources {
        periods: Path::new(&args[4]),
        states: Path::new(&args[5]),
        journal: Path::new(&args[6]),
        input: Path::new(&args[3]),
        accounts: Path::new(&args[7]),
        subjournals: Path::new(&args[8]),
        numbering: if numbering == Numbering::Generate {
            optional_path(args, 10)
        } else {
            None
        },
        rates: optional_path(args, 11),
        cost_centers: optional_path(args, if import { 15 } else { 12 }),
        annexes: optional_path(args, if import { 16 } else { 13 }),
        document_types: optional_path(args, if import { 17 } else { 14 }),
        areas: optional_path(args, if import { 18 } else { 15 }),
        general_tables: Path::new(&args[general_tables_index]),
        bank_accounts: None,
        bank_subjournals: None,
    };
    let input_path = Path::new(&args[3]);
    if !import {
        return contabilidad::ctmovi54::validar(
            input_path,
            numbering,
            rate_selection,
            sources,
            io::stdout().lock(),
        );
    }
    let numbering_output = optional_path(args, 14);
    if numbering == Numbering::Preserve && numbering_output.is_some() {
        return Err("keep numbering uses - instead of a numbering output".into());
    }
    let outputs = Outputs {
        journal: Path::new(&args[12]),
        states: Path::new(&args[13]),
        numbering: numbering_output,
    };
    contabilidad::ctmovi54::importar(
        input_path,
        numbering,
        rate_selection,
        sources,
        outputs,
        io::stdout().lock(),
    )
}

fn transferir_comprobantes_csv(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::comprobantes::transferencia_csv;

    match args[3].to_str() {
        Some("mes") => transferencia_csv::por_mes(
            Path::new(&args[4]),
            Path::new(&args[5]),
            args[6].to_str().ok_or("month must be UTF-8")?,
            Path::new(&args[7]),
            Path::new(&args[8]),
            io::stdout().lock(),
        ),
        Some("subdiario") => transferencia_csv::por_subdiario(
            Path::new(&args[4]),
            Path::new(&args[5]),
            args[6].to_str().ok_or("year must be UTF-8")?,
            args[7].to_str().ok_or("subjournal must be UTF-8")?,
            args[8].to_str().ok_or("voucher start must be UTF-8")?,
            args[9].to_str().ok_or("voucher end must be UTF-8")?,
            Path::new(&args[10]),
            Path::new(&args[11]),
            io::stdout().lock(),
        ),
        _ => Err("transfer selection must be mes or subdiario".into()),
    }
}

fn cargar_transferencia_csv(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::comprobantes::transferencia_csv::cargar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Path::new(&args[10]),
        Path::new(&args[11]),
        optional_path(args, 12),
        optional_path(args, 13),
        optional_path(args, 14),
        optional_path(args, 15),
        io::stdout().lock(),
    )
}
