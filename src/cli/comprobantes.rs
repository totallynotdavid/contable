use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn ejecutar(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|command| command != "comprobantes") {
        return None;
    }

    match args.get(2).and_then(|command| command.to_str()) {
        Some("finalizar") if (9..=13).contains(&args.len()) => {
            Some(contabilidad::comprobantes::finalizar_con_areas(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                &args[7].to_string_lossy(),
                &args[8].to_string_lossy(),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                io::stdout().lock(),
            ))
        }
        Some("modificar") if (9..=13).contains(&args.len()) => {
            Some(contabilidad::comprobantes::modificar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                None,
                io::stdout().lock(),
            ))
        }
        Some("modificar") if args.len() == 18 && args[12] == "--payment-program" => {
            Some(contabilidad::comprobantes::modificar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                None,
                Some(super::payment_program_context(args, 12)),
                io::stdout().lock(),
            ))
        }
        Some("modificar") if args.len() == 19 && args[13] == "--payment-program" => {
            Some(contabilidad::comprobantes::modificar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                Some(super::payment_program_context(args, 13)),
                io::stdout().lock(),
            ))
        }
        Some("consultar") if args.len() == 6 => Some(contabilidad::comprobantes::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )),
        Some("reabrir") if args.len() == 7 => Some(contabilidad::comprobantes::reabrir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )),
        Some("eliminar") if args.len() == 10 => Some(contabilidad::comprobantes::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            Path::new(&args[8]),
            Path::new(&args[9]),
        )),
        Some("registrar") if (11..=15).contains(&args.len()) => {
            Some(contabilidad::comprobantes::registrar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                None,
                io::stdout().lock(),
            ))
        }
        Some("registrar") if args.len() == 20 && args[14] == "--payment-program" => {
            Some(contabilidad::comprobantes::registrar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                None,
                Some(super::payment_program_context(args, 14)),
                io::stdout().lock(),
            ))
        }
        Some("registrar") if args.len() == 21 && args[15] == "--payment-program" => {
            Some(contabilidad::comprobantes::registrar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                Some(super::payment_program_context(args, 15)),
                io::stdout().lock(),
            ))
        }
        Some("registrar-auto") if (13..=17).contains(&args.len()) => {
            Some(contabilidad::comprobantes::registrar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                Path::new(&args[11]),
                Path::new(&args[12]),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                super::optional_path(args, 15),
                super::optional_path(args, 16),
                None,
                io::stdout().lock(),
            ))
        }
        Some("registrar-auto") if args.len() == 22 && args[16] == "--payment-program" => {
            Some(contabilidad::comprobantes::registrar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                Path::new(&args[11]),
                Path::new(&args[12]),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                super::optional_path(args, 15),
                None,
                Some(super::payment_program_context(args, 16)),
                io::stdout().lock(),
            ))
        }
        Some("registrar-auto") if args.len() == 23 && args[17] == "--payment-program" => {
            Some(contabilidad::comprobantes::registrar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                Path::new(&args[11]),
                Path::new(&args[12]),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                super::optional_path(args, 15),
                super::optional_path(args, 16),
                Some(super::payment_program_context(args, 17)),
                io::stdout().lock(),
            ))
        }
        Some("agregar") if (8..=12).contains(&args.len()) => {
            Some(contabilidad::comprobantes::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                super::optional_path(args, 8),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                None,
                io::stdout().lock(),
            ))
        }
        Some("agregar") if args.len() == 17 && args[11] == "--payment-program" => {
            Some(contabilidad::comprobantes::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                super::optional_path(args, 8),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                None,
                Some(super::payment_program_context(args, 11)),
                io::stdout().lock(),
            ))
        }
        Some("agregar") if args.len() == 18 && args[12] == "--payment-program" => {
            Some(contabilidad::comprobantes::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                super::optional_path(args, 8),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                Some(super::payment_program_context(args, 12)),
                io::stdout().lock(),
            ))
        }
        Some("agregar-auto") if (11..=15).contains(&args.len()) => {
            Some(contabilidad::comprobantes::agregar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                None,
                io::stdout().lock(),
            ))
        }
        Some("agregar-auto") if args.len() == 20 && args[14] == "--payment-program" => {
            Some(contabilidad::comprobantes::agregar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                None,
                Some(super::payment_program_context(args, 14)),
                io::stdout().lock(),
            ))
        }
        Some("agregar-auto") if args.len() == 21 && args[15] == "--payment-program" => {
            Some(contabilidad::comprobantes::agregar_automatico(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                super::optional_path(args, 11),
                super::optional_path(args, 12),
                super::optional_path(args, 13),
                super::optional_path(args, 14),
                Some(super::payment_program_context(args, 15)),
                io::stdout().lock(),
            ))
        }
        _ => None,
    }
}
