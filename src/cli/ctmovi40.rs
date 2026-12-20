use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi40 plantilla cc|cd | plantilla year-map YYYY | previsualizar YYYY CC.csv CD.csv YEAR_MAP.csv [--subjournal CODE] [--te-currency CODE] | validar YYYY CC.csv CD.csv YEAR_MAP.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [--subjournal CODE] [--te-currency CODE] [--anexos CAN.csv ANNEX_TYPES.csv] | importar YYYY CC.csv CD.csv YEAR_MAP.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [--subjournal CODE] [--te-currency CODE] [--anexos CAN.csv ANNEX_TYPES.csv ANNEXES_OUT.csv]";

#[derive(Clone, Copy)]
enum Mode {
    Validate,
    Import,
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(2).and_then(|value| value.to_str()) {
        Some("plantilla") => plantilla(args),
        Some("previsualizar") => previsualizar(args),
        Some("validar" | "importar") => ejecutar(args),
        _ => Err(USAGE.into()),
    }
}

pub(super) fn previsualizar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() < 7 {
        return Err(USAGE.into());
    }
    let mut subjournal = None;
    let mut te_currency = None;
    let mut index = 7;
    while index < args.len() {
        match args[index]
            .to_str()
            .ok_or("CTMOVI40 options must be UTF-8")?
        {
            "--subjournal" => {
                if subjournal.is_some() {
                    return Err("CTMOVI40 accepts --subjournal once".into());
                }
                let code = args
                    .get(index + 1)
                    .and_then(|value| value.to_str())
                    .ok_or("--subjournal needs a UTF-8 code")?;
                if code.is_empty() {
                    return Err("--subjournal code cannot be empty".into());
                }
                subjournal = Some(code.to_owned());
                index += 2;
            }
            "--te-currency" => {
                if te_currency.is_some() {
                    return Err("CTMOVI40 accepts --te-currency once".into());
                }
                te_currency = Some(te_currency_code(args, index)?);
                index += 2;
            }
            option => return Err(format!("unsupported CTMOVI40 option: {option}").into()),
        }
    }
    let exercise = args[3]
        .to_str()
        .ok_or("exercise must be a four-digit year")?;
    contabilidad::ctmovi40::previsualizar(
        exercise,
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        subjournal.as_deref(),
        te_currency.as_deref(),
        io::stdout().lock(),
    )
}

pub(super) fn plantilla(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let kind = args.get(3).and_then(|value| value.to_str()).ok_or(USAGE)?;
    let exercise = if kind == "year-map" {
        if args.len() != 5 {
            return Err(USAGE.into());
        }
        Some(args.get(4).and_then(|value| value.to_str()).ok_or(USAGE)?)
    } else {
        if args.len() != 4 {
            return Err(USAGE.into());
        }
        None
    };
    contabilidad::ctmovi40::plantilla(kind, exercise, io::stdout().lock())
}

fn options<'a>(
    args: &'a [OsString],
    start: usize,
    mode: Mode,
) -> Result<
    (
        Option<contabilidad::ctmovi40::SqlAnnexImport<'a>>,
        Option<String>,
        Option<String>,
    ),
    Box<dyn Error>,
> {
    let mut annex_import = None;
    let mut subjournal = None;
    let mut te_currency = None;
    let mut index = start;
    while index < args.len() {
        match args[index]
            .to_str()
            .ok_or("CTMOVI40 options must be UTF-8")?
        {
            "--anexos" => {
                if annex_import.is_some() {
                    return Err("CTMOVI40 accepts --anexos once".into());
                }
                let path_count = match mode {
                    Mode::Validate => 2,
                    Mode::Import => 3,
                };
                if args.len() < index + 1 + path_count {
                    return Err("--anexos is missing its CSV paths".into());
                }
                annex_import = Some(contabilidad::ctmovi40::SqlAnnexImport {
                    can: Path::new(&args[index + 1]),
                    types: Path::new(&args[index + 2]),
                    output: match mode {
                        Mode::Validate => None,
                        Mode::Import => Some(Path::new(&args[index + 3])),
                    },
                });
                index += 1 + path_count;
            }
            "--subjournal" => {
                if subjournal.is_some() {
                    return Err("CTMOVI40 accepts --subjournal once".into());
                }
                let value = args
                    .get(index + 1)
                    .and_then(|value| value.to_str())
                    .ok_or("--subjournal needs a UTF-8 code")?;
                if value.is_empty() {
                    return Err("--subjournal code cannot be empty".into());
                }
                subjournal = Some(value.to_owned());
                index += 2;
            }
            "--te-currency" => {
                if te_currency.is_some() {
                    return Err("CTMOVI40 accepts --te-currency once".into());
                }
                te_currency = Some(te_currency_code(args, index)?);
                index += 2;
            }
            option => return Err(format!("unsupported CTMOVI40 option: {option}").into()),
        }
    }
    Ok((annex_import, subjournal, te_currency))
}

fn te_currency_code(args: &[OsString], index: usize) -> Result<String, Box<dyn Error>> {
    let code = args
        .get(index + 1)
        .and_then(|value| value.to_str())
        .ok_or("--te-currency needs a UTF-8 code")?;
    if code.is_empty() {
        return Err("--te-currency code cannot be empty".into());
    }
    if matches!(code, "MN" | "US") {
        return Err("--te-currency must name a third currency, not MN or US".into());
    }
    Ok(code.to_owned())
}

pub(super) fn ejecutar(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    use contabilidad::comprobantes::carga_csv::{Outputs, Sources};

    let command = args.get(2).and_then(|value| value.to_str()).ok_or(USAGE)?;
    let import = command == "importar";
    if (import && args.len() < 19) || (!import && args.len() < 17) {
        return Err(USAGE.into());
    }
    let (cost_center_index, annex_index, document_type_index, area_index, general_table_index) =
        if import {
            (14, 15, 16, 17, 18)
        } else {
            (12, 13, 14, 15, 16)
        };
    let sources = Sources {
        periods: Path::new(&args[7]),
        states: Path::new(&args[8]),
        journal: Path::new(&args[9]),
        input: Path::new(&args[4]),
        accounts: Path::new(&args[10]),
        subjournals: Path::new(&args[11]),
        numbering: None,
        rates: None,
        cost_centers: super::optional_path(args, cost_center_index),
        annexes: super::optional_path(args, annex_index),
        document_types: super::optional_path(args, document_type_index),
        areas: super::optional_path(args, area_index),
        general_tables: Path::new(&args[general_table_index]),
        bank_accounts: None,
        bank_subjournals: None,
    };
    let exercise = args[3]
        .to_str()
        .ok_or("exercise must be a four-digit year")?;
    let headers = Path::new(&args[4]);
    let details = Path::new(&args[5]);
    let year_map = Path::new(&args[6]);
    let option_start = if import { 19 } else { 17 };
    let mode = if import { Mode::Import } else { Mode::Validate };
    let (annex_import, subjournal, te_currency) = options(args, option_start, mode)?;
    if !import {
        return contabilidad::ctmovi40::validar(
            exercise,
            headers,
            details,
            year_map,
            sources,
            annex_import,
            subjournal.as_deref(),
            te_currency.as_deref(),
            io::stdout().lock(),
        );
    }
    let outputs = Outputs {
        journal: Path::new(&args[12]),
        states: Path::new(&args[13]),
        numbering: None,
    };
    contabilidad::ctmovi40::importar(
        exercise,
        headers,
        details,
        year_map,
        sources,
        outputs,
        annex_import,
        subjournal.as_deref(),
        te_currency.as_deref(),
        io::stdout().lock(),
    )
}
