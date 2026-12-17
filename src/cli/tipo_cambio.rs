use crate::contabilidad;
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn ejecutar(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    if args.len() == 6
        && args[1] == "comprobantes"
        && args[2] == "convertir-detalle"
        && matches!(args[3].to_str(), Some("MN" | "US"))
    {
        Some(
            contabilidad::comprobantes::conversion::convertir_detalle_con_moneda(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &args[3].to_string_lossy(),
                io::stdout().lock(),
            ),
        )
    } else if args.len() == 5 && args[1] == "comprobantes" && args[2] == "convertir-detalle" {
        Some(contabilidad::comprobantes::conversion::convertir_detalle(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ))
    } else if args.len() == 7
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && matches!(args[5].to_str(), Some("M" | "V"))
    {
        Some(
            match contabilidad::comprobantes::conversion::TipoConversionDiaria::from_code(
                &args[5].to_string_lossy(),
            ) {
                Some(tipo) => contabilidad::comprobantes::conversion::convertir(
                    Path::new(&args[6]),
                    &args[4].to_string_lossy(),
                    contabilidad::comprobantes::conversion::TipoConversion::Diaria {
                        tasas: Path::new(&args[3]),
                        tipo,
                    },
                    io::stdout().lock(),
                ),
                None => Err("conversion_type must be M, V, F, or C".into()),
            },
        )
    } else if args.len() == 7
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && args[4] == "C"
    {
        Some(contabilidad::comprobantes::conversion::convertir(
            Path::new(&args[6]),
            &args[3].to_string_lossy(),
            contabilidad::comprobantes::conversion::TipoConversion::Especial {
                tasa: &args[5].to_string_lossy(),
            },
            io::stdout().lock(),
        ))
    } else if args.len() == 9
        && args[1] == "comprobantes"
        && args[2] == "convertir"
        && args[5] == "F"
    {
        Some(
            match contabilidad::comprobantes::conversion::SeleccionTasa::from_code(
                &args[7].to_string_lossy(),
            ) {
                Some(seleccion) => contabilidad::comprobantes::conversion::convertir(
                    Path::new(&args[8]),
                    &args[4].to_string_lossy(),
                    contabilidad::comprobantes::conversion::TipoConversion::Fecha {
                        tasas: Path::new(&args[3]),
                        fecha: &args[6].to_string_lossy(),
                        seleccion,
                    },
                    io::stdout().lock(),
                ),
                None => Err("rate selection must be buy or sell".into()),
            },
        )
    } else if args.len() == 7
        && args[1] == "ctcamb01"
        && args[2] == "importar"
        && args[5] == "--legacy-out"
    {
        Some(if Path::new(&args[6]) == Path::new("-") {
            Err("--legacy-out needs a new file path".into())
        } else {
            contabilidad::ctcamb01::importar_con_legado(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                Path::new(&args[6]),
                io::stdout().lock(),
            )
        })
    } else if args.len() == 5 && args[1] == "ctcamb01" && args[2] == "importar" {
        Some(contabilidad::ctcamb01::importar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 3 && args[1] == "ctcamb01" && args[2] == "crear" {
        Some(contabilidad::ctcamb01::crear(io::stdout().lock()))
    } else if args.len() == 8 && args[1] == "ctcamb01" && args[2] == "agregar" {
        Some(contabilidad::ctcamb01::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 8 && args[1] == "ctcamb01" && args[2] == "modificar" {
        Some(contabilidad::ctcamb01::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 6 && args[1] == "ctcamb01" && args[2] == "eliminar" {
        Some(contabilidad::ctcamb01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 6 && args[1] == "ctcamb01" && args[2] == "consultar" {
        Some(contabilidad::ctcamb01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 5 && args[1] == "ctcamb01" && args[2] == "emitir" {
        Some(contabilidad::ctcamb01::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 7 && args[1] == "ctcamb02" && args[2] == "aplicar" {
        Some(contabilidad::ctcamb02::aplicar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "ctcamb03" {
        let currency = args.get(4).map(|value| value.to_string_lossy());
        Some(contabilidad::ctcamb03::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            currency.as_deref(),
            io::stdout().lock(),
        ))
    } else if args.len() == 3 && args[1] == "tipo-cambio" && args[2] == "crear" {
        Some(contabilidad::tipo_cambio::crear(io::stdout().lock()))
    } else if args.len() == 7
        && args[1] == "tipo-cambio"
        && args[2] == "resolver"
        && (args[3] == "M" || args[3] == "V")
    {
        Some(contabilidad::tipo_cambio::resolver_diario(
            Path::new(&args[4]),
            &args[3].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 9 && args[1] == "tipo-cambio" && args[2] == "resolver" && args[3] == "F"
    {
        Some(contabilidad::tipo_cambio::resolver_fecha(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 7 && args[1] == "tipo-cambio" && args[2] == "resolver" && args[3] == "C"
    {
        Some(contabilidad::tipo_cambio::resolver_especial(
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 8 && args[1] == "tipo-cambio" && args[2] == "agregar" {
        Some(contabilidad::tipo_cambio::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 8 && args[1] == "tipo-cambio" && args[2] == "modificar" {
        Some(contabilidad::tipo_cambio::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 6 && args[1] == "tipo-cambio" && args[2] == "eliminar" {
        Some(contabilidad::tipo_cambio::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 6 && args[1] == "tipo-cambio" && args[2] == "consultar" {
        Some(contabilidad::tipo_cambio::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else if args.len() == 5 && args[1] == "tipo-cambio" && args[2] == "emitir" {
        Some(contabilidad::tipo_cambio::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ))
    } else {
        None
    }
}
