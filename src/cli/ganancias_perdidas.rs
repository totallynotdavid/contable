use super::optional_path;
use crate::contabilidad;
use std::{io, path::Path};

pub(super) fn emitir_ganancias_perdidas_mes_acumulado(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let ctgyp01 = args[1] == "ctgyp01";
    let (format_table, columns_index) = if ctgyp01 {
        match args[11].to_string_lossy().as_ref() {
            "11" | "13" | "21" | "23" => (args[11].to_string_lossy().into_owned(), 12),
            "mes" | "acumulado" | "ambos" => ("11".to_owned(), 11),
            _ => {
                return Err(
                    "ctgyp01 format table must be 11, 13, 21, or 23; omit it to use 11".into(),
                );
            }
        }
    } else {
        (args[11].to_string_lossy().into_owned(), 12)
    };
    let cost_center_index = if ctgyp01 { columns_index + 1 } else { 13 };
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none()
        && (if ctgyp01 {
            args.len() != cost_center_index && args.len() != cost_center_index + 1
        } else {
            matches!(args.len(), 16 | 17)
        })
    {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != cost_center_index && index != cost_center_index + 1)
    {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(cost_center_index) {
        None
    } else {
        optional_path(args, cost_center_index)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    let emitir = if ctgyp01 {
        contabilidad::ctgyp01::emitir
    } else {
        contabilidad::ganancias_perdidas_mes_acumulado::emitir
    };
    emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &format_table,
        &args[columns_index].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ganancias_perdidas_rubros(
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
    contabilidad::ganancias_perdidas_rubros::emitir(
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

pub(super) fn emitir_ctlist10(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 11 | 12) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 11 | 12)) {
        return Err("--references must follow the optional cost-center CSV".into());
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
    contabilidad::ctlist10::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlist11(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 11 | 12) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 11 | 12)) {
        return Err("--references must follow the optional cost-center CSV".into());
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
    contabilidad::ctlist11::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctlist12(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 12 | 13) {
        return Err("extra reference arguments require --references".into());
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
    contabilidad::ctlist12::emitir(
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

pub(super) fn emitir_ganancias_perdidas_analisis(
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

pub(super) fn emitir_ctgyp05(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let (format_table, include_acm_index) = match args[11].to_string_lossy().as_ref() {
        "11" | "13" | "21" | "23" => (args[11].to_string_lossy().into_owned(), 12),
        "S" | "N" => ("11".to_owned(), 11),
        _ => return Err("format table must be 11, 13, 21, or 23; omit it to use 11".into()),
    };
    let cost_center_index = include_acm_index + 1;
    let references = args.iter().position(|argument| argument == "--references");
    if let Some(index) = references {
        if index != cost_center_index && index != cost_center_index + 1 {
            return Err("--references must follow the optional cost-center CSV".into());
        }
        if args.len() != index + 3 {
            return Err("--references needs annex and document type CSV paths".into());
        }
    } else if args.len() != cost_center_index && args.len() != cost_center_index + 1 {
        return Err(
            "ctgyp05 expects an optional format table, ACM choice, and optional cost-center CSV"
                .into(),
        );
    }
    let cost_centers = if references == Some(cost_center_index) {
        None
    } else {
        optional_path(args, cost_center_index)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctgyp05::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &format_table,
        &args[include_acm_index].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ganancias_perdidas_historico_ajustado(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 16 | 17) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 16 | 17)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(16) {
        None
    } else {
        optional_path(args, 16)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    let emitir = if args[1] == "ctgyp02" {
        contabilidad::ctgyp02::emitir
    } else {
        contabilidad::ganancias_perdidas_historico_ajustado::emitir
    };
    emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        &args[15].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctgyp_comparativo(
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
    contabilidad::ctgyp07::emitir(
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

pub(super) fn emitir_ctgyp70(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut general_tables = None;
    let mut references = None;
    let mut index = 20;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--titles" if general_tables.is_none() && index + 1 < args.len() => {
                general_tables = Some(index + 1);
                index += 2;
            }
            "--references" if references.is_none() && index + 2 < args.len() => {
                references = Some(index + 1);
                index += 3;
            }
            "--titles" => return Err("--titles needs a general-table CSV path".into()),
            "--references" => {
                return Err("--references needs annex and document type CSV paths".into());
            }
            _ => return Err("unexpected CTGYP70 arguments".into()),
        }
    }
    contabilidad::ctgyp70::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        general_tables.map(|index| Path::new(&args[index])),
        contabilidad::ctgyp70::Selection {
            initial_month: &args[9].to_string_lossy(),
            final_month: &args[10].to_string_lossy(),
            currency: &args[11].to_string_lossy(),
            report_title: &args[12].to_string_lossy(),
            statement: &args[13].to_string_lossy(),
            format_variant: &args[14].to_string_lossy(),
            center_mode: &args[15].to_string_lossy(),
            center_initial: &args[16].to_string_lossy(),
            center_final: &args[17].to_string_lossy(),
            columns: &args[18].to_string_lossy(),
            order: &args[19].to_string_lossy(),
        },
        references.and_then(|index| optional_path(args, index)),
        references.and_then(|index| optional_path(args, index + 1)),
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctgyp15b(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctgyp15b::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        optional_path(args, 12),
        optional_path(args, 13),
        contabilidad::ctgyp15b::Selection {
            initial_month: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
            delegation: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

pub(super) fn emitir_ctgyp13(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ctgyp_linea(args, "ctgyp13")
}

pub(super) fn emitir_ctgyp08(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ctgyp_linea(args, "ctgyp08")
}

fn emitir_ctgyp_linea(
    args: &[std::ffi::OsString],
    command: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 16 {
        return Err(format!("{command} expects 14 arguments after the command").into());
    }
    if references != references.filter(|index| *index == 16) {
        return Err(format!("--references must follow the {command} selections").into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    let month = args[10].to_string_lossy();
    let currency = args[11].to_string_lossy();
    let statement = args[12].to_string_lossy();
    let format_variant = args[13].to_string_lossy();
    let line_code = args[14].to_string_lossy();
    let columns = args[15].to_string_lossy();
    let selection = contabilidad::ctgyp13::Selection {
        month: &month,
        currency: &currency,
        statement: &statement,
        format_variant: &format_variant,
        line_code: &line_code,
        columns: &columns,
    };
    let paths = (
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
    );
    if command == "ctgyp08" {
        contabilidad::ctgyp08::emitir(
            paths.0,
            paths.1,
            paths.2,
            paths.3,
            paths.4,
            paths.5,
            paths.6,
            paths.7,
            selection,
            annexes,
            document_types,
            io::stdout().lock(),
        )
    } else {
        contabilidad::ctgyp13::emitir(
            paths.0,
            paths.1,
            paths.2,
            paths.3,
            paths.4,
            paths.5,
            paths.6,
            paths.7,
            selection,
            annexes,
            document_types,
            io::stdout().lock(),
        )
    }
}
