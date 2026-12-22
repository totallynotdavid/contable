use super::{
    CARGA_INICIAL_USAGE, ESTADO_CONCILIACION_USAGE, ESTADOS_CUENTA_USAGE, ESTADOS_IMPRIMIR_USAGE,
    ESTADOS_MOVIMIENTOS_USAGE, ESTADOS_RELACION_USAGE, MOVIMIENTOS_CONTABLES_USAGE,
    date_match_mode, optional_path, usage_error,
};
use crate::contabilidad;
use std::{ffi::OsString, io, path::Path};

const CTCONE01_USAGE: &str = "contable ctcone01 agregar|modificar|eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK NUMBER ... | contable ctcone01 movimientos agregar|modificar|eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM ...";
const CTCONE02_USAGE: &str = "contable ctcone02 consultar BANK_ACCOUNTS STATEMENTS BANK NUMBER | contable ctcone02 buscar BANK_ACCOUNTS STATEMENTS QUERY";
const CTCONE03_USAGE: &str = "contable ctcone03 relacion BANK_ACCOUNTS STATEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END MN|US|-";
const CTCONE04_USAGE: &str = "contable ctcone04 imprimir BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END";
const CTCONE05_USAGE: &str = "contable ctcone05 situacion BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM P|R";
const CTCONE12_USAGE: &str = "contable ctcone12 consultar BANK_ACCOUNTS STATEMENTS BANK NUMBER | contable ctcone12 buscar BANK_ACCOUNTS STATEMENTS QUERY";
const CTCONE13_USAGE: &str = "contable ctcone13 relacion BANK_ACCOUNTS STATEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END MN|US|-";
const CTCONP01_USAGE: &str = "contable ctconp01 JOURNAL ACCOUNTS BANK_ACCOUNTS DOCUMENT_TYPES YYYY-MM [COST_CENTERS|-] [ANNEXES|-]";
const CTCONP02_USAGE: &str = "contable ctconp02 consultar NEXT_CONTROL HISTORY [QUERY]";
const CTCONP03_USAGE: &str = "contable ctconp03 corregir MOVEMENTS DOCUMENT_TYPES BANK YYYY-MM DATE SUBJOURNAL VOUCHER SEQUENCE DOCUMENT_TYPE|- DOCUMENT_NUMBER|- DOCUMENT_DATE|-";
const CTCONP04_USAGE: &str = "contable ctconp04 comparar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT [MANUAL_PAIRS|-] [HISTORY|-] [INITIAL_ENTRIES|-] [DATE_MODE:1|2] | contable ctconp04 definitivo BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT HISTORY [MANUAL_PAIRS|-] [INITIAL_ENTRIES|-] [DATE_MODE:1|2]";
const CTCONP05_USAGE: &str =
    "contable ctconp05 desconciliar HISTORY BANK ultima|todas KEEP_MANUAL:S|N";
const CTCONP06_USAGE: &str = "contable ctconp06 comparar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT MANUAL_PAIRS [HISTORY|-] [INITIAL_ENTRIES|-] [DATE_MODE:1|2] | contable ctconp06 buscar COMPARISON.csv QUERY | contable ctconp06 listar MANUAL_PAIRS BANK STATEMENT | contable ctconp06 seleccionar MANUAL_PAIRS|- BANK STATEMENT ITEM SUBJOURNAL VOUCHER SEQUENCE | contable ctconp06 deseleccionar MANUAL_PAIRS BANK STATEMENT ITEM";
const CTCONP07_USAGE: &str = "contable ctconp07 eliminar MOVEMENTS YYYY-MM";
const CTCONP08_USAGE: &str = "contable ctconp08 listar ENTRIES [QUERY] | imprimir ENTRIES | agregar|modificar ENTRIES BANK_ACCOUNTS DOCUMENT_TYPES BANK DATE VOUCHER SEQUENCE DOCUMENT_TYPE DOCUMENT_NUMBER DOCUMENT_DATE DESCRIPTION AMOUNT | eliminar ENTRIES BANK VOUCHER SEQUENCE";
const CTCONP09_USAGE: &str = "contable ctconp09 carga-inicial ENTRIES BANK_START BANK_END DATE_START DATE_END | pendientes MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | estado-cuenta BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | manuales COMPARISON BANK_START BANK_END DATE_START DATE_END";
const CTCONP10_USAGE: &str = "contable ctconp10 carga-inicial ENTRIES BANK_START BANK_END DATE_START DATE_END | pendientes MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | estado-cuenta BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | manuales COMPARISON BANK_START BANK_END DATE_START DATE_END";
const CTCONR01_USAGE: &str = "contable ctconr01 HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END";
const CTCONR02_USAGE: &str = "contable ctconr02 PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTCONR03_USAGE: &str = "contable ctconr03 HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END";
const CTCONR04_USAGE: &str = "contable ctconr04 HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END";
const CTCONR05_USAGE: &str = "contable ctconr05 HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END";
const CTCONC01_USAGE: &str = "contable ctconc01 MOVEMENTS HISTORY [QUERY]";
const CTCONC02_USAGE: &str =
    "contable ctconc02 BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY [QUERY]";
const CTCONM01_USAGE: &str = "contable ctconm01 HISTORY BANK TARGET_YEAR";

pub(super) fn carga_inicial(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let entries = || Path::new(&args[4]);
    let out = io::stdout().lock();
    match (args.get(3).and_then(|verb| verb.to_str()), args.len()) {
        (Some("listar"), 5 | 6) => contabilidad::conciliacion::ctconp08::listar(
            entries(),
            &args
                .get(5)
                .map(|query| query.to_string_lossy().into_owned())
                .unwrap_or_default(),
            out,
        ),
        (Some(verb @ ("agregar" | "modificar")), 16) => {
            let input = contabilidad::conciliacion::ctconp08::EntryInput {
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
                contabilidad::conciliacion::ctconp08::agregar
            } else {
                contabilidad::conciliacion::ctconp08::modificar
            };
            run(
                entries(),
                Path::new(&args[5]),
                Path::new(&args[6]),
                &input,
                out,
            )
        }
        (Some("eliminar"), 8) => contabilidad::conciliacion::ctconp08::eliminar(
            entries(),
            &text(5),
            &text(6),
            &text(7),
            out,
        ),
        _ => Err(usage_error(format!("usage: {CARGA_INICIAL_USAGE}"))),
    }
}

pub(super) fn movimientos_estado_cuenta(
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
                contabilidad::conciliacion::ctcone01::agregar_movimiento
            } else {
                contabilidad::conciliacion::ctcone01::modificar_movimiento
            };
            run(path(5), path(6), path(7), path(8), &input, out)
        }
        (Some("eliminar"), 12) => contabilidad::conciliacion::ctcone01::eliminar_movimiento(
            path(5),
            path(6),
            path(7),
            path(8),
            &text(9),
            &text(10),
            &text(11),
            out,
        ),
        (Some("situacion"), 13) => contabilidad::conciliacion::ctcone05::cambiar_situacion(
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
        _ => Err(usage_error(format!("usage: {ESTADOS_MOVIMIENTOS_USAGE}"))),
    }
}

fn argumentos_conciliacion_legacy(
    args: &[std::ffi::OsString],
    prefix: &[&str],
) -> Vec<std::ffi::OsString> {
    let mut rewritten = Vec::with_capacity(args.len() + prefix.len() - 1);
    rewritten.push(args[0].clone());
    rewritten.extend(prefix.iter().map(|part| std::ffi::OsString::from(*part)));
    rewritten.extend(args.iter().skip(2).cloned());
    rewritten
}

fn ejecutar_ctcone01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(
        args.get(2).and_then(|arg| arg.to_str()),
        Some("agregar" | "modificar" | "eliminar" | "movimientos")
    ) {
        return Err(CTCONE01_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "estados"]);
    if args.get(2).is_some_and(|arg| arg == "movimientos") {
        movimientos_estado_cuenta(&rewritten)
    } else {
        mantenimiento_estados_cuenta(&rewritten)
    }
}

fn ejecutar_ctcone02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(
        args.get(2).and_then(|arg| arg.to_str()),
        Some("consultar" | "buscar")
    ) {
        return Err(CTCONE02_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "estados"]);
    mantenimiento_estados_cuenta(&rewritten)
}

fn ejecutar_ctcone03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("relacion") {
        return Err(CTCONE03_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "estados"]);
    mantenimiento_estados_cuenta(&rewritten)
}

fn ejecutar_ctcone04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("imprimir") {
        return Err(CTCONE04_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "estados"]);
    mantenimiento_estados_cuenta(&rewritten)
}

fn ejecutar_ctcone05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("situacion") {
        return Err(CTCONE05_USAGE.into());
    }
    let rewritten =
        argumentos_conciliacion_legacy(args, &["conciliacion", "estados", "movimientos"]);
    movimientos_estado_cuenta(&rewritten)
}

fn ejecutar_ctcone12(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let path = |index: usize| Path::new(&args[index]);
    let out = io::stdout().lock();
    match (args.get(2).and_then(|arg| arg.to_str()), args.len()) {
        (Some("buscar"), 6) => {
            contabilidad::conciliacion::ctcone12::buscar_estados(path(3), path(4), &text(5), out)
        }
        (Some("consultar"), 7) => contabilidad::conciliacion::ctcone12::consultar_estado(
            path(3),
            path(4),
            &text(5),
            &text(6),
            out,
        ),
        _ => Err(CTCONE12_USAGE.into()),
    }
}

fn ejecutar_ctcone13(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("relacion") || args.len() != 11 {
        return Err(CTCONE13_USAGE.into());
    }
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    contabilidad::conciliacion::ctcone13::relacion(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &text(5),
        &text(6),
        &text(7),
        &text(8),
        &text(9),
        &text(10),
        io::stdout().lock(),
    )
}

fn ejecutar_ctconp01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !(7..=9).contains(&args.len()) {
        return Err(CTCONP01_USAGE.into());
    }
    contabilidad::conciliacion::ctconp01::acumular(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        optional_path(args, 7),
        optional_path(args, 8),
        io::stdout().lock(),
    )
}

fn ejecutar_ctconp02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 5 | 6) || args[2] != "consultar" {
        return Err(CTCONP02_USAGE.into());
    }
    contabilidad::conciliacion::ctconp02::consultar_control(
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args
            .get(5)
            .map(|query| query.to_string_lossy().into_owned())
            .unwrap_or_default(),
        io::stdout().lock(),
    )
}

fn ejecutar_ctconp03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("corregir") || args.len() != 14 {
        return Err(CTCONP03_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "movimientos"]);
    movimientos_contables(&rewritten)
}

fn ejecutar_ctconp05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("desconciliar") || args.len() != 7 {
        return Err(CTCONP05_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion"]);
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconp06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match args.get(2).and_then(|arg| arg.to_str()) {
        Some("comparar") if (11..=14).contains(&args.len()) && args[10] != "-" => {
            contabilidad::conciliacion::ctconp06::comparar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                &args[8].to_string_lossy(),
                &args[9].to_string_lossy(),
                Path::new(&args[10]),
                optional_path(args, 11),
                optional_path(args, 12),
                &date_match_mode(args, 13),
                io::stdout().lock(),
            )
        }
        Some("listar") if args.len() == 6 => contabilidad::conciliacion::ctconp06::listar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        Some("buscar") if args.len() == 5 => contabilidad::conciliacion::ctconp06::buscar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        Some("seleccionar") if args.len() == 10 => {
            contabilidad::conciliacion::ctconp06::seleccionar(
                optional_path(args, 3),
                &args[4].to_string_lossy(),
                &args[5].to_string_lossy(),
                &args[6].to_string_lossy(),
                &args[7].to_string_lossy(),
                &args[8].to_string_lossy(),
                &args[9].to_string_lossy(),
                io::stdout().lock(),
            )
        }
        Some("deseleccionar") if args.len() == 7 => {
            contabilidad::conciliacion::ctconp06::deseleccionar(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                &args[5].to_string_lossy(),
                &args[6].to_string_lossy(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTCONP06_USAGE.into()),
    }
}

fn ejecutar_ctconp07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).and_then(|arg| arg.to_str()) != Some("eliminar") || args.len() != 5 {
        return Err(CTCONP07_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "movimientos"]);
    movimientos_contables(&rewritten)
}

fn ejecutar_ctconp08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(
        args.get(2).and_then(|arg| arg.to_str()),
        Some("listar" | "imprimir" | "agregar" | "modificar" | "eliminar")
    ) {
        return Err(CTCONP08_USAGE.into());
    }
    if args.get(2).and_then(|arg| arg.to_str()) == Some("imprimir") {
        return if args.len() == 4 {
            contabilidad::conciliacion::ctconp08::imprimir(Path::new(&args[3]), io::stdout().lock())
        } else {
            Err(CTCONP08_USAGE.into())
        };
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "carga-inicial"]);
    carga_inicial(&rewritten)
}

fn ejecutar_ctconp09(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    ejecutar_ctconp(args, CTCONP09_USAGE, false)
}

fn ejecutar_ctconp10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    ejecutar_ctconp(args, CTCONP10_USAGE, true)
}

fn ejecutar_ctconp(
    args: &[std::ffi::OsString],
    usage: &str,
    use_ctconp10: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(
        args.get(2).and_then(|arg| arg.to_str()),
        Some("carga-inicial" | "pendientes" | "estado-cuenta" | "manuales")
    ) {
        return Err(usage.into());
    }
    let rewritten = argumentos_conciliacion_legacy(args, &["conciliacion", "reporte-documentos"]);
    if use_ctconp10 {
        estado_conciliacion_ctconp10(&rewritten)
    } else {
        estado_conciliacion(&rewritten)
    }
}

fn ejecutar_ctconr01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 {
        return Err(CTCONR01_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(
        args,
        &["conciliacion", "reportes", "cancelacion-documentos"],
    );
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconr02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 9 | 10 | 12 | 13) {
        return Err(CTCONR02_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(
        args,
        &["conciliacion", "reportes", "movimiento-contable-bancario"],
    );
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconr03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 {
        return Err(CTCONR03_USAGE.into());
    }
    let rewritten =
        argumentos_conciliacion_legacy(args, &["conciliacion", "reportes", "resumen-conciliacion"]);
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconr04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 {
        return Err(CTCONR04_USAGE.into());
    }
    let rewritten =
        argumentos_conciliacion_legacy(args, &["conciliacion", "reportes", "pendientes-rubro"]);
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconr05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 {
        return Err(CTCONR05_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(
        args,
        &["conciliacion", "reportes", "pendientes-comparativo"],
    );
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconc01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 4 | 5) {
        return Err(CTCONC01_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(
        args,
        &["conciliacion", "consultas", "movimiento-contable-banco"],
    );
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconc02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 7 | 8) {
        return Err(CTCONC02_USAGE.into());
    }
    let rewritten = argumentos_conciliacion_legacy(
        args,
        &["conciliacion", "consultas", "movimientos-estado-banco"],
    );
    estado_conciliacion(&rewritten)
}

fn ejecutar_ctconm01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 5 {
        return Err(CTCONM01_USAGE.into());
    }
    let rewritten =
        argumentos_conciliacion_legacy(args, &["conciliacion", "transferir-pendientes"]);
    estado_conciliacion(&rewritten)
}

pub(super) fn mantenimiento_estados_cuenta(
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
                contabilidad::conciliacion::ctcone01::agregar_estado
            } else {
                contabilidad::conciliacion::ctcone01::modificar_estado
            };
            run(path(4), path(5), path(6), path(7), &input, out)
        }
        (Some("buscar"), 7) => {
            contabilidad::conciliacion::ctcone02::buscar_estados(path(4), path(5), &text(6), out)
        }
        (Some("consultar"), 8) => contabilidad::conciliacion::ctcone02::consultar_estado(
            path(4),
            path(5),
            &text(6),
            &text(7),
            out,
        ),
        (Some("relacion"), 12) => contabilidad::conciliacion::ctcone03::relacion(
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
        (Some("relacion"), _) => Err(usage_error(format!("usage: {ESTADOS_RELACION_USAGE}"))),
        (Some("imprimir"), 13) => contabilidad::conciliacion::ctcone04::imprimir(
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
        (Some("imprimir"), _) => Err(usage_error(format!("usage: {ESTADOS_IMPRIMIR_USAGE}"))),
        (Some("eliminar"), 10) => contabilidad::conciliacion::ctcone01::eliminar_estado(
            path(4),
            path(5),
            path(6),
            path(7),
            &text(8),
            &text(9),
            out,
        ),
        _ => Err(usage_error(format!(
            "usage: {ESTADOS_CUENTA_USAGE} | {ESTADOS_RELACION_USAGE} | {ESTADOS_IMPRIMIR_USAGE}"
        ))),
    }
}

pub(super) fn movimientos_contables(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    if args.len() == 6 && args[3] == "eliminar" {
        return contabilidad::conciliacion::ctconp07::eliminar(
            Path::new(&args[4]),
            &text(5),
            io::stdout().lock(),
        );
    }
    if args.len() != 15 || args[3] != "corregir" {
        return Err(usage_error(format!("usage: {MOVIMIENTOS_CONTABLES_USAGE}")));
    }
    let optional = |index: usize| {
        let value = text(index);
        (value != "-").then_some(value)
    };
    let correction = contabilidad::conciliacion::ctconp03::Correction {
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
    contabilidad::conciliacion::ctconp03::corregir(
        Path::new(&args[4]),
        Path::new(&args[5]),
        &correction,
        io::stdout().lock(),
    )
}

pub(super) fn estado_conciliacion(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    estado_conciliacion_con_alias(args, false)
}

fn estado_conciliacion_ctconp10(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    estado_conciliacion_con_alias(args, true)
}

fn estado_conciliacion_con_alias(
    args: &[std::ffi::OsString],
    use_ctconp10: bool,
) -> Result<(), Box<dyn std::error::Error>> {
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
        Some("reporte-documentos") => ejecutar_reporte_documentos(args, use_ctconp10),
        Some("reportes") if args.len() == 9 && args[3] == "cancelacion-documentos" => {
            contabilidad::conciliacion::ctconr01::cancelacion_documentos(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "resumen-conciliacion" => {
            contabilidad::conciliacion::ctconr03::emitir(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "pendientes-comparativo" => {
            contabilidad::conciliacion::ctconr05::emitir(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &text(6),
                &text(7),
                &text(8),
                io::stdout().lock(),
            )
        }
        Some("reportes") if args.len() == 9 && args[3] == "pendientes-rubro" => {
            contabilidad::conciliacion::ctconr04::emitir(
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
            contabilidad::conciliacion::ctconc01::movimiento_contable_banco(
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
            contabilidad::conciliacion::ctconc02::movimientos_estado_banco(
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
        Some("definitivo") if (11..=14).contains(&args.len()) => {
            contabilidad::conciliacion::ctconp04::definitivo(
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
                &date_match_mode(args, 13),
                io::stdout().lock(),
            )
        }
        Some("desconciliar") if args.len() == 7 => {
            contabilidad::conciliacion::ctconp05::desconciliar(
                Path::new(&args[3]),
                &text(4),
                &text(5),
                &text(6),
                io::stdout().lock(),
            )
        }
        Some("transferir-pendientes") if args.len() == 6 => {
            contabilidad::conciliacion::ctconm01::transferir_pendientes(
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
        _ => Err(usage_error(format!("usage: {ESTADO_CONCILIACION_USAGE}"))),
    };
    result
}

fn ejecutar_reporte_documentos(
    args: &[std::ffi::OsString],
    use_ctconp10: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let usage = if use_ctconp10 {
        CTCONP10_USAGE
    } else {
        CTCONP09_USAGE
    };
    let result = match (args.get(3).and_then(|verb| verb.to_str()), args.len()) {
        (Some("carga-inicial"), 9) => {
            if use_ctconp10 {
                contabilidad::conciliacion::ctconp10::carga_inicial(
                    Path::new(&args[4]),
                    &text(5),
                    &text(6),
                    &text(7),
                    &text(8),
                    io::stdout().lock(),
                )
            } else {
                contabilidad::conciliacion::ctconp09::carga_inicial(
                    Path::new(&args[4]),
                    &text(5),
                    &text(6),
                    &text(7),
                    &text(8),
                    io::stdout().lock(),
                )
            }
        }
        (Some("pendientes"), 10) => {
            if use_ctconp10 {
                contabilidad::conciliacion::ctconp10::movimientos_pendientes(
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    &text(6),
                    &text(7),
                    &text(8),
                    &text(9),
                    io::stdout().lock(),
                )
            } else {
                contabilidad::conciliacion::ctconp09::movimientos_pendientes(
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    &text(6),
                    &text(7),
                    &text(8),
                    &text(9),
                    io::stdout().lock(),
                )
            }
        }
        (Some("estado-cuenta"), 13) => {
            if use_ctconp10 {
                contabilidad::conciliacion::ctconp10::movimientos_estado_cuenta(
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
            } else {
                contabilidad::conciliacion::ctconp09::movimientos_estado_cuenta(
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
        }
        (Some("manuales"), 9) => {
            if use_ctconp10 {
                contabilidad::conciliacion::ctconp10::movimientos_manuales(
                    Path::new(&args[4]),
                    &text(5),
                    &text(6),
                    &text(7),
                    &text(8),
                    io::stdout().lock(),
                )
            } else {
                contabilidad::conciliacion::ctconp09::movimientos_manuales(
                    Path::new(&args[4]),
                    &text(5),
                    &text(6),
                    &text(7),
                    &text(8),
                    io::stdout().lock(),
                )
            }
        }
        _ => return Err(usage.into()),
    };
    result
}

pub(super) fn movimiento_contable_bancario(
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
    contabilidad::conciliacion::ctconr02::emitir(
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

fn ejecutar_ctconp04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    match (args.get(2).and_then(|verb| verb.to_str()), args.len()) {
        (Some("comparar"), 10..=14) => contabilidad::conciliacion::ctconp04::comparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &text(8),
            &text(9),
            optional_path(args, 10),
            optional_path(args, 11),
            optional_path(args, 12),
            &date_match_mode(args, 13),
            io::stdout().lock(),
        ),
        (Some("definitivo"), 11..=14) => contabilidad::conciliacion::ctconp04::definitivo(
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
            &date_match_mode(args, 13),
            io::stdout().lock(),
        ),
        _ => Err(CTCONP04_USAGE.into()),
    }
}

pub(super) fn matches(args: &[OsString]) -> bool {
    args.len() >= 3
        && args
            .get(1)
            .and_then(|command| command.to_str())
            .is_some_and(|command| {
                matches!(
                    command,
                    "ctcone01"
                        | "ctcone02"
                        | "ctcone03"
                        | "ctcone04"
                        | "ctcone05"
                        | "ctcone12"
                        | "ctcone13"
                        | "ctconp01"
                        | "ctconp02"
                        | "ctconp03"
                        | "ctconp04"
                        | "ctconp05"
                        | "ctconp06"
                        | "ctconp07"
                        | "ctconp08"
                        | "ctconp09"
                        | "ctconp10"
                        | "ctconr01"
                        | "ctconr02"
                        | "ctconr03"
                        | "ctconr04"
                        | "ctconr05"
                        | "ctconc01"
                        | "ctconc02"
                        | "ctconm01"
                )
            })
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match args.get(1).and_then(|command| command.to_str()) {
        Some("ctcone01") => ejecutar_ctcone01(args),
        Some("ctcone02") => ejecutar_ctcone02(args),
        Some("ctcone03") => ejecutar_ctcone03(args),
        Some("ctcone04") => ejecutar_ctcone04(args),
        Some("ctcone05") => ejecutar_ctcone05(args),
        Some("ctcone12") => ejecutar_ctcone12(args),
        Some("ctcone13") => ejecutar_ctcone13(args),
        Some("ctconp01") => ejecutar_ctconp01(args),
        Some("ctconp02") => ejecutar_ctconp02(args),
        Some("ctconp03") => ejecutar_ctconp03(args),
        Some("ctconp04") => ejecutar_ctconp04(args),
        Some("ctconp05") => ejecutar_ctconp05(args),
        Some("ctconp06") => ejecutar_ctconp06(args),
        Some("ctconp07") => ejecutar_ctconp07(args),
        Some("ctconp08") => ejecutar_ctconp08(args),
        Some("ctconp09") => ejecutar_ctconp09(args),
        Some("ctconp10") => ejecutar_ctconp10(args),
        Some("ctconr01") => ejecutar_ctconr01(args),
        Some("ctconr02") => ejecutar_ctconr02(args),
        Some("ctconr03") => ejecutar_ctconr03(args),
        Some("ctconr04") => ejecutar_ctconr04(args),
        Some("ctconr05") => ejecutar_ctconr05(args),
        Some("ctconc01") => ejecutar_ctconc01(args),
        Some("ctconc02") => ejecutar_ctconc02(args),
        Some("ctconm01") => ejecutar_ctconm01(args),
        _ => Err("unknown reconciliation command".into()),
    }
}
