use crate::contabilidad;
use std::{
    error::Error,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

const CTFOES01_USAGE: &str = "contable ctfoes01 listar CTFOES.csv CTTABL.csv | crear CTFOES.csv CTFESC.csv CTFESD.csv CTTABL.csv CODE NAME BANK_CODE FILE USER YYYY-MM-DD OUT_DIR | modificar CTFOES.csv CTFESC.csv CTFESD.csv CTTABL.csv CODE NAME BANK_CODE FILE USER YYYY-MM-DD OUT_DIR | configurar-mapeo CTFOES.csv CTFESC.csv CTFESD.csv MODEL_CODE CTFESC-DRAFT.csv CTFESD-DRAFT.csv USER YYYY-MM-DD OUT_DIR | validar-preliminar CTFOES.csv CTFESC.csv MODEL_CODE | copiar CTFOES.csv CTFESC.csv CTFESD.csv SOURCE_CODE DEST_CODE DEST_NAME USER YYYY-MM-DD OUT_DIR | eliminar CTFOES.csv CTFESC.csv CTFESD.csv MODEL_CODE OUT_DIR | importar CTFOES.csv CTFESC.csv CTFESD.csv INPUT.sql OUT_DIR";
const CTFOES02_USAGE: &str = "contable ctfoes02 extraer-parametros WORKBOOK CTFESC.csv FORMAT [--sheet NAME] | extraer-mapeo WORKBOOK CTFESC.csv FORMAT [--sheet NAME] | extraer-movimientos WORKBOOK CTFESC.csv CTFESD.csv|- FORMAT [--sheet NAME] [--tables CTTABL.csv] [--max-invalid-date-rows N] [--sin-consolidar-itf] | validar BANK_ACCOUNTS DOCUMENT_TYPES BANK SOURCE_ACCOUNT_NUMBER SOURCE.csv [--column-map COLUMNS.csv] [--sin-consolidar-itf] | validar-workbook BANK_ACCOUNTS DOCUMENT_TYPES BANK WORKBOOK CTFESC.csv CTFESD.csv|- FORMAT [--sheet NAME] [--tables CTTABL.csv] [--max-invalid-date-rows N] [--sin-consolidar-itf] | importar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT SOURCE_ACCOUNT_NUMBER OPENING_BALANCE SOURCE.csv STATEMENTS_OUT.csv MOVEMENTS_OUT.csv [--column-map COLUMNS.csv] [--sin-consolidar-itf] | importar-workbook BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT WORKBOOK CTFESC.csv CTFESD.csv|- FORMAT STATEMENTS_OUT.csv MOVEMENTS_OUT.csv [--sheet NAME] [--tables CTTABL.csv] [--max-invalid-date-rows N] [--sin-consolidar-itf] | proyectar-sql BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT USER CREATED_DATE CTESTC_OUT.csv CTESTD_OUT.csv [--allow-duplicate-period]";
const CTFOES03_USAGE: &str = "contable ctfoes03 previsualizar|validar BANK_ACCOUNTS DOCUMENT_TYPES BANK WORKBOOK CTFESC.csv CTFESD.csv FORMAT [--sheet NAME] [--tables CTTABL.csv] [--max-invalid-date-rows N] [--sin-consolidar-itf]";
const CTFOES04_USAGE: &str = "contable ctfoes04 previsualizar BANK_ACCOUNTS.csv DOCUMENT_TYPES.csv BANK SOURCE_ACCOUNT_NUMBER OPENING_BALANCE YYYY SOURCE.csv [--sin-consolidar-itf]";
const CTCONC10_USAGE: &str = "contable ctconc10 importar BANK_ACCOUNTS.csv DOCUMENT_TYPES.csv STATEMENTS.csv MOVEMENTS.csv BANK STATEMENT SOURCE_ACCOUNT_NUMBER OPENING_BALANCE SOURCE.csv STATEMENTS_OUT.csv MOVEMENTS_OUT.csv [--column-map COLUMNS.csv] [--consolidar-itf|--sin-consolidar-itf]";
const CTBCP10_USAGE: &str = "contable ctbcp10 importar BANK_ACCOUNTS.csv DOCUMENT_TYPES.csv STATEMENTS.csv MOVEMENTS.csv BANK STATEMENT SOURCE_ACCOUNT_NUMBER OPENING_BALANCE SOURCE.csv STATEMENTS_OUT.csv MOVEMENTS_OUT.csv [--column-map COLUMNS.csv] [--consolidar-itf|--sin-consolidar-itf]";
const CTCIBK10_USAGE: &str = "contable ctcibk10 importar BANK_ACCOUNTS.csv DOCUMENT_TYPES.csv STATEMENTS.csv MOVEMENTS.csv BANK STATEMENT SOURCE_ACCOUNT_NUMBER OPENING_BALANCE SOURCE.csv STATEMENTS_OUT.csv MOVEMENTS_OUT.csv [--column-map COLUMNS.csv] [--consolidar-itf|--sin-consolidar-itf]";
const CTFOES041_USAGE: &str =
    "contable ctfoes041 listar BANK_ACCOUNTS.csv STATEMENTS.csv BANK YYYY-MM";
const CTFOES042_USAGE: &str = "contable ctfoes042 consultar BANK_ACCOUNTS.csv DOCUMENT_TYPES.csv STATEMENTS.csv MOVEMENTS.csv BANK STATEMENT";
const CTFOES043_USAGE: &str = "contable ctfoes043 validar DOCUMENT_TYPES.csv SOURCE_ROW SEQUENCE DATE DOCUMENT_TYPE DOCUMENT_NUMBER";
const CTFOES044_USAGE: &str = "contable ctfoes044 crear | agregar CTFESD.csv DOCUMENT_TYPES.csv FORMAT REFERENCE_KEYWORD DOC_TYPE_CODE NUMBER_COLUMN|- | modificar CTFESD.csv DOCUMENT_TYPES.csv FORMAT REFERENCE_KEYWORD DOC_TYPE_CODE NUMBER_COLUMN|-";
const CTFOES045_USAGE: &str = "contable ctfoes045 listar CTFESD.csv FORMAT";

pub(super) fn matches(args: &[OsString]) -> bool {
    args.len() >= 3
        && args
            .get(1)
            .and_then(|command| command.to_str())
            .is_some_and(|command| {
                matches!(
                    command,
                    "ctfoes01"
                        | "ctfoes02"
                        | "ctfoes03"
                        | "ctfoes04"
                        | "ctfoes041"
                        | "ctfoes042"
                        | "ctfoes043"
                        | "ctfoes044"
                        | "ctfoes045"
                        | "ctconc10"
                        | "ctbcp10"
                        | "ctcibk10"
                )
            })
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(1).and_then(|command| command.to_str()) {
        Some("ctfoes01") => ejecutar_ctfoes01(args),
        Some("ctfoes02") => ejecutar_ctfoes02(args),
        Some("ctfoes03") => ejecutar_ctfoes03(args),
        Some("ctfoes04") => ejecutar_ctfoes04(args),
        Some("ctconc10") => ejecutar_ctconc10(args),
        Some("ctbcp10") => ejecutar_ctbcp10(args),
        Some("ctcibk10") => ejecutar_ctcibk10(args),
        Some("ctfoes041") => ejecutar_ctfoes041(args),
        Some("ctfoes042") => ejecutar_ctfoes042(args),
        Some("ctfoes043") => ejecutar_ctfoes043(args),
        Some("ctfoes044") => ejecutar_ctfoes044(args),
        Some("ctfoes045") => ejecutar_ctfoes045(args),
        _ => Err("unknown CTFOES command".into()),
    }
}

type ImportadorCsvEstadoCuenta = for<'a> fn(
    contabilidad::conciliacion::ctfoes02::CsvImportInput<'a>,
    contabilidad::conciliacion::ctfoes02::CsvItfMode,
) -> Result<(), Box<dyn Error>>;

fn opciones_importar_estado_cuenta(
    args: &[std::ffi::OsString],
    start: usize,
    usage: &'static str,
) -> Result<
    (
        Option<PathBuf>,
        contabilidad::conciliacion::ctfoes02::CsvItfMode,
    ),
    &'static str,
> {
    let mut column_map = None;
    let mut itf_mode = contabilidad::conciliacion::ctfoes02::CsvItfMode::KeepSeparate;
    let mut seen_consolidation = false;
    let mut index = start;
    while index < args.len() {
        match args[index].to_str() {
            Some("--consolidar-itf") if !seen_consolidation => {
                itf_mode = contabilidad::conciliacion::ctfoes02::CsvItfMode::Consolidate;
                seen_consolidation = true;
                index += 1;
            }
            Some("--sin-consolidar-itf") if !seen_consolidation => {
                seen_consolidation = true;
                index += 1;
            }
            Some("--column-map") if column_map.is_none() && index + 1 < args.len() => {
                let path = &args[index + 1];
                if path.to_string_lossy().starts_with("--") {
                    return Err(usage);
                }
                column_map = Some(PathBuf::from(path));
                index += 2;
            }
            _ => return Err(usage),
        }
    }
    Ok((column_map, itf_mode))
}

fn ejecutar_importar_estado_cuenta(
    args: &[std::ffi::OsString],
    usage: &'static str,
    importar: ImportadorCsvEstadoCuenta,
) -> Result<(), Box<dyn Error>> {
    if !(14..=17).contains(&args.len())
        || args.get(2).and_then(|arg| arg.to_str()) != Some("importar")
    {
        return Err(usage.into());
    }
    let (column_map, itf_mode) = opciones_importar_estado_cuenta(args, 14, usage)?;
    importar(
        contabilidad::conciliacion::ctfoes02::CsvImportInput {
            bank_accounts: Path::new(&args[3]),
            document_types: Path::new(&args[4]),
            statements: Path::new(&args[5]),
            movements: Path::new(&args[6]),
            bank: &args[7].to_string_lossy(),
            statement: &args[8].to_string_lossy(),
            source_account_number: &args[9].to_string_lossy(),
            opening_balance: &args[10].to_string_lossy(),
            source: Path::new(&args[11]),
            column_map: column_map.as_deref(),
            statements_out: Path::new(&args[12]),
            movements_out: Path::new(&args[13]),
        },
        itf_mode,
    )
}

fn ejecutar_ctconc10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    ejecutar_importar_estado_cuenta(
        args,
        CTCONC10_USAGE,
        contabilidad::conciliacion::ctconc10::importar,
    )
}

fn ejecutar_ctbcp10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    ejecutar_importar_estado_cuenta(
        args,
        CTBCP10_USAGE,
        contabilidad::conciliacion::ctbcp10::importar,
    )
}

fn ejecutar_ctcibk10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn Error>> {
    ejecutar_importar_estado_cuenta(
        args,
        CTCIBK10_USAGE,
        contabilidad::conciliacion::ctcibk10::importar,
    )
}

fn opciones_ctfoes02(
    args: &[std::ffi::OsString],
    start: usize,
) -> Result<(Option<PathBuf>, bool), &'static str> {
    let mut column_map = None;
    let mut consolidate_itf = true;
    let mut seen_consolidation = false;
    let mut index = start;
    while index < args.len() {
        match args[index].to_str() {
            Some("--sin-consolidar-itf") if !seen_consolidation => {
                consolidate_itf = false;
                seen_consolidation = true;
                index += 1;
            }
            Some("--column-map") if column_map.is_none() && index + 1 < args.len() => {
                let path = &args[index + 1];
                if path.to_string_lossy().starts_with("--") {
                    return Err(CTFOES02_USAGE);
                }
                column_map = Some(PathBuf::from(path));
                index += 2;
            }
            _ => return Err(CTFOES02_USAGE),
        }
    }
    Ok((column_map, consolidate_itf))
}

fn opcion_hoja_ctfoes02(
    args: &[std::ffi::OsString],
    start: usize,
) -> Result<Option<String>, &'static str> {
    if start == args.len() {
        return Ok(None);
    }
    if start + 2 != args.len() || args[start].to_str() != Some("--sheet") {
        return Err(CTFOES02_USAGE);
    }
    let sheet = args[start + 1].to_string_lossy().into_owned();
    if sheet.is_empty() || sheet.starts_with("--") {
        return Err(CTFOES02_USAGE);
    }
    Ok(Some(sheet))
}

fn opciones_importar_workbook_ctfoes02(
    args: &[std::ffi::OsString],
    start: usize,
) -> Result<(Option<String>, Option<PathBuf>, Option<usize>, bool), Box<dyn std::error::Error>> {
    let mut sheet = None;
    let mut tables = None;
    let mut max_invalid_date_rows = None;
    let mut consolidate_itf = true;
    let mut index = start;
    while index < args.len() {
        match args[index].to_str() {
            Some("--sheet") if sheet.is_none() && index + 1 < args.len() => {
                let value = args[index + 1].to_string_lossy().into_owned();
                if value.is_empty() || value.starts_with("--") {
                    return Err(CTFOES02_USAGE.into());
                }
                sheet = Some(value);
                index += 2;
            }
            Some("--tables") if tables.is_none() && index + 1 < args.len() => {
                let value = &args[index + 1];
                if value.to_string_lossy().is_empty() || value.to_string_lossy().starts_with("--") {
                    return Err(CTFOES02_USAGE.into());
                }
                tables = Some(PathBuf::from(value));
                index += 2;
            }
            Some("--max-invalid-date-rows")
                if max_invalid_date_rows.is_none() && index + 1 < args.len() =>
            {
                let value = args[index + 1]
                    .to_string_lossy()
                    .parse::<usize>()
                    .map_err(|_| "maximum invalid date rows must be a nonnegative integer")?;
                max_invalid_date_rows = Some(value);
                index += 2;
            }
            Some("--sin-consolidar-itf") if consolidate_itf => {
                consolidate_itf = false;
                index += 1;
            }
            _ => return Err(CTFOES02_USAGE.into()),
        }
    }
    Ok((sheet, tables, max_invalid_date_rows, consolidate_itf))
}

fn ejecutar_ctfoes01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args.get(2).and_then(|arg| arg.to_str()) {
        Some("listar") if args.len() == 5 => contabilidad::conciliacion::ctfoes01::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        Some("crear") if args.len() == 14 => contabilidad::conciliacion::ctfoes01::crear(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            &text(12),
            Path::new(&args[13]),
        ),
        Some("modificar") if args.len() == 14 => contabilidad::conciliacion::ctfoes01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            &text(12),
            Path::new(&args[13]),
        ),
        Some("configurar-mapeo") if args.len() == 12 => {
            contabilidad::conciliacion::ctfoes01::configurar_mapeo(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &text(9),
                &text(10),
                Path::new(&args[11]),
            )
        }
        Some("validar-preliminar") if args.len() == 6 => {
            contabilidad::conciliacion::ctfoes01::validar_preliminar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &text(5),
                io::stdout().lock(),
            )
        }
        Some("copiar") if args.len() == 12 => contabilidad::conciliacion::ctfoes01::copiar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &text(6),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            Path::new(&args[11]),
        ),
        Some("eliminar") if args.len() == 8 => contabilidad::conciliacion::ctfoes01::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &text(6),
            Path::new(&args[7]),
        ),
        Some("importar") if args.len() == 8 => contabilidad::conciliacion::ctfoes01::importar_sql(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        ),
        _ => Err(CTFOES01_USAGE.into()),
    }
}

fn ejecutar_ctfoes02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) == Some("extraer-parametros") {
        if args.len() < 6 {
            return Err(CTFOES02_USAGE.into());
        }
        let sheet = opcion_hoja_ctfoes02(args, 6)?;
        return contabilidad::conciliacion::ctfoes02::extraer_parametros(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            sheet.as_deref(),
            io::stdout().lock(),
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("extraer-mapeo") {
        if args.len() < 6 {
            return Err(CTFOES02_USAGE.into());
        }
        let sheet = opcion_hoja_ctfoes02(args, 6)?;
        return contabilidad::conciliacion::ctfoes02::extraer_mapeo(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            sheet.as_deref(),
            io::stdout().lock(),
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("extraer-movimientos") {
        if args.len() < 7 {
            return Err(CTFOES02_USAGE.into());
        }
        let (sheet, tables, max_invalid_date_rows, consolidate_itf) =
            opciones_importar_workbook_ctfoes02(args, 7)?;
        return contabilidad::conciliacion::ctfoes02::extraer_movimientos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            max_invalid_date_rows,
            tables.as_deref(),
            sheet.as_deref(),
            consolidate_itf,
            io::stdout().lock(),
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("validar-workbook") {
        if args.len() < 10 {
            return Err(CTFOES02_USAGE.into());
        }
        let (sheet, tables, max_invalid_date_rows, consolidate_itf) =
            opciones_importar_workbook_ctfoes02(args, 10)?;
        return contabilidad::conciliacion::ctfoes02::validar_workbook(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            max_invalid_date_rows,
            tables.as_deref(),
            sheet.as_deref(),
            consolidate_itf,
            io::stdout().lock(),
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("importar-workbook") {
        if args.len() < 15 {
            return Err(CTFOES02_USAGE.into());
        }
        let (sheet, tables, max_invalid_date_rows, consolidate_itf) =
            opciones_importar_workbook_ctfoes02(args, 15)?;
        return contabilidad::conciliacion::ctfoes02::importar_workbook(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            &args[12].to_string_lossy(),
            max_invalid_date_rows,
            tables.as_deref(),
            sheet.as_deref(),
            Path::new(&args[13]),
            Path::new(&args[14]),
            consolidate_itf,
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("proyectar-sql") {
        if !(13..=14).contains(&args.len())
            || (args.len() == 14 && args[13].to_str() != Some("--allow-duplicate-period"))
        {
            return Err(CTFOES02_USAGE.into());
        }
        return contabilidad::conciliacion::ctfoes02::proyectar_tablas_sql(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            args.len() == 14,
            Path::new(&args[11]),
            Path::new(&args[12]),
        );
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("validar") {
        if !(8..=11).contains(&args.len()) {
            return Err(CTFOES02_USAGE.into());
        }
        let (column_map, consolidate_itf) =
            opciones_ctfoes02(args, 8).map_err(|_| CTFOES02_USAGE)?;
        return contabilidad::conciliacion::ctfoes02::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            Path::new(&args[7]),
            column_map.as_deref(),
            consolidate_itf,
            io::stdout().lock(),
        );
    }
    if !(14..=17).contains(&args.len())
        || args.get(2).and_then(|arg| arg.to_str()) != Some("importar")
    {
        return Err(CTFOES02_USAGE.into());
    }
    let (column_map, consolidate_itf) = opciones_ctfoes02(args, 14).map_err(|_| CTFOES02_USAGE)?;
    contabilidad::conciliacion::ctfoes02::importar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        Path::new(&args[11]),
        column_map.as_deref(),
        Path::new(&args[12]),
        Path::new(&args[13]),
        consolidate_itf,
    )
}

fn ejecutar_ctfoes04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !(10..=11).contains(&args.len())
        || args.get(2).and_then(|arg| arg.to_str()) != Some("previsualizar")
        || (args.len() == 11 && args[10].to_str() != Some("--sin-consolidar-itf"))
    {
        return Err(CTFOES04_USAGE.into());
    }
    contabilidad::conciliacion::ctfoes04::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        Path::new(&args[9]),
        if args.len() == 10 {
            contabilidad::conciliacion::ctfoes02::ConsolidationMode::Consolidate
        } else {
            contabilidad::conciliacion::ctfoes02::ConsolidationMode::KeepSeparate
        },
        io::stdout().lock(),
    )
}

fn ejecutar_ctfoes03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let Some(action @ ("previsualizar" | "validar")) = args.get(2).and_then(|arg| arg.to_str())
    else {
        return Err(CTFOES03_USAGE.into());
    };
    if args.len() < 10 {
        return Err(CTFOES03_USAGE.into());
    }
    let (sheet, tables, max_invalid_date_rows, consolidate_itf) =
        opciones_importar_workbook_ctfoes02(args, 10).map_err(|_| CTFOES03_USAGE)?;
    if action == "validar" {
        return contabilidad::conciliacion::ctfoes02::validar_workbook(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            max_invalid_date_rows,
            tables.as_deref(),
            sheet.as_deref(),
            consolidate_itf,
            io::stdout().lock(),
        );
    }
    contabilidad::conciliacion::ctfoes03::previsualizar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        max_invalid_date_rows,
        tables.as_deref(),
        sheet.as_deref(),
        if consolidate_itf {
            contabilidad::conciliacion::ctfoes02::ConsolidationMode::Consolidate
        } else {
            contabilidad::conciliacion::ctfoes02::ConsolidationMode::KeepSeparate
        },
        io::stdout().lock(),
    )
}

fn ejecutar_ctfoes041(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 || args.get(2).and_then(|arg| arg.to_str()) != Some("listar") {
        return Err(CTFOES041_USAGE.into());
    }
    contabilidad::conciliacion::ctfoes041::listar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn ejecutar_ctfoes042(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 9 || args.get(2).and_then(|arg| arg.to_str()) != Some("consultar") {
        return Err(CTFOES042_USAGE.into());
    }
    contabilidad::conciliacion::ctfoes042::consultar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn ejecutar_ctfoes043(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 9 || args.get(2).and_then(|arg| arg.to_str()) != Some("validar") {
        return Err(CTFOES043_USAGE.into());
    }
    contabilidad::conciliacion::ctfoes043::validar(
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn ejecutar_ctfoes044(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args.get(2).and_then(|arg| arg.to_str()) {
        Some("crear") if args.len() == 3 => {
            contabilidad::conciliacion::ctfoes044::crear(io::stdout().lock())
        }
        Some("agregar") if args.len() == 9 => contabilidad::conciliacion::ctfoes044::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            &text(7),
            &text(8),
            io::stdout().lock(),
        ),
        Some("modificar") if args.len() == 9 => contabilidad::conciliacion::ctfoes044::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            &text(7),
            &text(8),
            io::stdout().lock(),
        ),
        _ => Err(CTFOES044_USAGE.into()),
    }
}

fn ejecutar_ctfoes045(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 5 || args.get(2).and_then(|arg| arg.to_str()) != Some("listar") {
        return Err(CTFOES045_USAGE.into());
    }
    contabilidad::conciliacion::ctfoes045::listar(
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        io::stdout().lock(),
    )
}
