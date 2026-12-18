use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

macro_rules! sales_additional_handler {
    ($handler:ident, $module:ident, $command:literal) => {
        pub(super) fn $handler(args: &[OsString]) -> Result<(), Box<dyn Error>> {
            let text = |index: usize| args[index].to_string_lossy();
            match args[2].to_string_lossy().as_ref() {
                "crear" if args.len() == 3 => {
                    contabilidad::$module::crear(io::stdout().lock())
                }
                "listar" if matches!(args.len(), 4 | 5) => {
                    let period = args.get(4).map(|value| value.to_string_lossy());
                    contabilidad::$module::listar(
                        Path::new(&args[3]),
                        period.as_deref(),
                        io::stdout().lock(),
                    )
                }
                "buscar" if args.len() == 5 => contabilidad::$module::buscar(
                    Path::new(&args[3]),
                    &text(4),
                    io::stdout().lock(),
                ),
                "consultar" if args.len() == 9 => contabilidad::$module::consultar(
                    Path::new(&args[3]),
                    contabilidad::$module::Selection {
                        declaration_period: &text(4),
                        voucher_subjournal: &text(5),
                        voucher: &text(6),
                        sequence_type: &text(7),
                        sequence: &text(8),
                    },
                    io::stdout().lock(),
                ),
                "agregar" if args.len() == 5 => contabilidad::$module::agregar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    io::stdout().lock(),
                ),
                "modificar" if args.len() == 5 => contabilidad::$module::modificar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    io::stdout().lock(),
                ),
                "eliminar" if args.len() == 9 => contabilidad::$module::eliminar(
                    Path::new(&args[3]),
                    contabilidad::$module::Selection {
                        declaration_period: &text(4),
                        voucher_subjournal: &text(5),
                        voucher: &text(6),
                        sequence_type: &text(7),
                        sequence: &text(8),
                    },
                    io::stdout().lock(),
                ),
                _ => Err(format!(
                    "usage: contable {} crear|listar|buscar|consultar|agregar|modificar|eliminar ...",
                    $command
                )
                .into()),
            }
        }
    };
}

macro_rules! purchase_additional_handler {
    ($handler:ident, $module:ident, $command:literal) => {
        pub(super) fn $handler(args: &[OsString]) -> Result<(), Box<dyn Error>> {
            let text = |index: usize| args[index].to_string_lossy();
            match args[2].to_string_lossy().as_ref() {
                "crear" if args.len() == 3 => {
                    contabilidad::$module::crear(io::stdout().lock())
                }
                "listar" if matches!(args.len(), 4 | 5) => {
                    let period = args.get(4).map(|value| value.to_string_lossy());
                    contabilidad::$module::listar(
                        Path::new(&args[3]),
                        period.as_deref(),
                        io::stdout().lock(),
                    )
                }
                "buscar" if args.len() == 5 => contabilidad::$module::buscar(
                    Path::new(&args[3]),
                    &text(4),
                    io::stdout().lock(),
                ),
                "consultar" if args.len() == 9 => contabilidad::$module::consultar(
                    Path::new(&args[3]),
                    contabilidad::$module::Selection {
                        rectified_period: &text(4),
                        original_subjournal: &text(5),
                        original_voucher: &text(6),
                        sequence_type: &text(7),
                        sequence: &text(8),
                    },
                    io::stdout().lock(),
                ),
                "agregar" if args.len() == 5 => contabilidad::$module::agregar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    io::stdout().lock(),
                ),
                "modificar" if args.len() == 5 => contabilidad::$module::modificar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    io::stdout().lock(),
                ),
                "eliminar" if args.len() == 9 => contabilidad::$module::eliminar(
                    Path::new(&args[3]),
                    contabilidad::$module::Selection {
                        rectified_period: &text(4),
                        original_subjournal: &text(5),
                        original_voucher: &text(6),
                        sequence_type: &text(7),
                        sequence: &text(8),
                    },
                    io::stdout().lock(),
                ),
                _ => Err(format!(
                    "usage: contable {} crear|listar|buscar|consultar|agregar|modificar|eliminar ...",
                    $command
                )
                .into()),
            }
        }
    };
}

sales_additional_handler!(emitir_ctplec01, ctplec01, "ctplec01");
sales_additional_handler!(emitir_ctple501, ctple501, "ctple501");
purchase_additional_handler!(emitir_ctplec03, ctplec03, "ctplec03");
purchase_additional_handler!(emitir_ctple503, ctple503, "ctple503");
