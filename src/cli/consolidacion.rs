use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable consolidacion ejecutar previo|definitivo PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM OUTPUT_DIR [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [--transfers TRANSFERS.csv [--general-tables GENERAL_TABLES.csv]]";

pub(super) fn ejecutar(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|value| value != "consolidacion") {
        return None;
    }

    match args.get(2).and_then(|value| value.to_str()) {
        Some("ejecutar")
            if (11..=14).contains(&args.len())
                || (args.len() == 16 && args[14] == "--transfers")
                || (args.len() == 18
                    && args[14] == "--transfers"
                    && args[16] == "--general-tables") =>
        {
            Some(ejecutar_lote(args))
        }
        Some("verificar") if (8..=11).contains(&args.len()) => {
            Some(contabilidad::consolidacion::verificar_con_referencias(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                &args[7].to_string_lossy(),
                super::optional_path(args, 8),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                io::stdout().lock(),
            ))
        }
        Some("previo" | "definitivo") if (9..=12).contains(&args.len()) => {
            let command = if args[2] == "previo" {
                contabilidad::consolidacion::previo
            } else {
                contabilidad::consolidacion::definitivo
            };
            Some(command(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                &args[8].to_string_lossy(),
                super::optional_path(args, 9),
                super::optional_path(args, 10),
                super::optional_path(args, 11),
                io::stdout().lock(),
            ))
        }
        Some("consultar") if args.len() == 5 => Some(contabilidad::periodos::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )),
        Some("reabrir") if args.len() == 5 => Some(contabilidad::consolidacion::reabrir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )),
        _ => None,
    }
}

fn ejecutar_lote(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let periods = Path::new(&args[4]);
    let states = Path::new(&args[5]);
    let journal = Path::new(&args[6]);
    let accounts = Path::new(&args[7]);
    let rates = Path::new(&args[8]);
    let month = &args[9].to_string_lossy();
    let kind = &args[3].to_string_lossy();
    let output = Path::new(&args[10]);
    let centers = super::optional_path(args, 11);
    let annexes = super::optional_path(args, 12);
    let document_types = super::optional_path(args, 13);
    if args.len() == 18 {
        let distribution_enabled =
            contabilidad::parametros_generales::habilitado(Path::new(&args[17]), "PUDISCOS")?;
        contabilidad::consolidacion::ejecutar_con_transferencias_distribucion(
            periods,
            states,
            journal,
            accounts,
            rates,
            month,
            kind,
            output,
            centers,
            annexes,
            document_types,
            Some(Path::new(&args[15])),
            distribution_enabled,
            io::stdout().lock(),
        )
    } else if args.len() == 16 {
        contabilidad::consolidacion::ejecutar_con_transferencias(
            periods,
            states,
            journal,
            accounts,
            rates,
            month,
            kind,
            output,
            centers,
            annexes,
            document_types,
            Some(Path::new(&args[15])),
            io::stdout().lock(),
        )
    } else {
        contabilidad::consolidacion::ejecutar(
            periods,
            states,
            journal,
            accounts,
            rates,
            month,
            kind,
            output,
            centers,
            annexes,
            document_types,
            io::stdout().lock(),
        )
    }
}
