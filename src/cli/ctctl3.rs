use crate::contabilidad;
use std::{error::Error, io, path::Path};

pub(super) fn ejecutar(args: &[std::ffi::OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.get(1).is_none_or(|command| command != "ctctl3") {
        return None;
    }

    let result = match (args.get(2).and_then(|value| value.to_str()), args.len()) {
        (Some("listar"), 4) => {
            contabilidad::ctctl3::listar(Path::new(&args[3]), io::stdout().lock())
        }
        (Some("consultar"), 5) => contabilidad::ctctl3::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(super::usage_error(USAGE)),
    };
    Some(result)
}

const USAGE: &str = "usage: contable ctctl3 listar PERIODS.csv | consultar PERIODS.csv YYYY-MM";
