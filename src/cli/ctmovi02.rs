use crate::contabilidad;
use std::{io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi02 STATES JOURNAL YYYY MM [SUBJOURNAL VOUCHER] | contable ctmovi02 estado STATES JOURNAL YYYY MM todos|pendiente|finalizado | documentos STATES JOURNAL CPCARX.csv YYYY MM todos|pendiente|finalizado TYPE|- NUMBER_CONTAINS|- [--utfrec UTFREC.csv] | consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv YYYY|0000 MM todos|pendiente|finalizado TYPE|- NUMBER_CONTAINS|- | adjuntos nombre-archivo CPCARX.csv CTTABL.csv SUBJOURNAL VOUCHER | importar-archivo XML|PDF CTCOMC.csv CTCOMD.csv CTTABL.csv CPCARX.csv UTFREC.csv UTIMAV.csv SUBJOURNAL VOUCHER YYYY USER CREATED_AT SOURCE_FILE CPCARX_OUT.csv UTFREC_OUT.csv UTIMAV_OUT.csv | agregar-utfrec CPCARX.csv UTFREC.csv UTIMAV.csv XML|PDF SUBJOURNAL VOUCHER YYYY USER NAME SOURCE_FILE CREATED_AT UTFREC_OUT.csv UTIMAV_OUT.csv | extraer UTFREC.csv XML|PDF SUBJOURNAL VOUCHER ATTACHMENT_NO OUT_FILE | eliminar UTFREC.csv XML|PDF SUBJOURNAL VOUCHER ATTACHMENT_NO UTFREC_OUT.csv | listar ATTACHMENT_CATALOG.csv ATTACHMENTS_DIR SUBJOURNAL VOUCHER | agregar-pdf JOURNAL ATTACHMENT_CATALOG.csv ATTACHMENTS_DIR SUBJOURNAL VOUCHER INPUT.pdf CATALOG_OUT.csv | eliminar-pdf JOURNAL ATTACHMENT_CATALOG.csv ATTACHMENTS_DIR SUBJOURNAL VOUCHER CATALOG_OUT.csv | detalle STATES JOURNAL YYYY MM SUBJOURNAL VOUCHER";

pub(super) fn dispatch(
    args: &[std::ffi::OsString],
) -> Option<Result<(), Box<dyn std::error::Error>>> {
    let result = if args.len() == 12 && args[1] == "ctmovi02" && args[2] == "consulta-sql" {
        let document_type = args[10].to_string_lossy().into_owned();
        let document_number = args[11].to_string_lossy().into_owned();
        contabilidad::ctmovi02::consultar_sql(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            (document_type != "-" && document_type != "XX").then_some(document_type.as_str()),
            (document_number != "-").then_some(document_number.as_str()),
            io::stdout().lock(),
        )
    } else if (args.len() == 11 || (args.len() == 13 && args[11] == "--utfrec"))
        && args[1] == "ctmovi02"
        && args[2] == "documentos"
    {
        let document_type = args[9].to_string_lossy().into_owned();
        let document_number = args[10].to_string_lossy().into_owned();
        contabilidad::ctmovi02::consultar_documentos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            (document_type != "-").then_some(document_type.as_str()),
            (document_number != "-").then_some(document_number.as_str()),
            args.get(12).map(|path| Path::new(path)),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "nombre-archivo"
    {
        contabilidad::ctmovi02::adjuntos_utfrec_nombre_archivo(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 20
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "importar-archivo"
    {
        contabilidad::ctmovi02::adjuntos_importar_archivo(
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            &args[4].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            &args[15].to_string_lossy(),
            Path::new(&args[16]),
            Path::new(&args[17]),
            Path::new(&args[18]),
            Path::new(&args[19]),
            io::stdout().lock(),
        )
    } else if args.len() == 17
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "agregar-utfrec"
    {
        contabilidad::ctmovi02::adjuntos_utfrec_agregar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            Path::new(&args[13]),
            &args[14].to_string_lossy(),
            Path::new(&args[15]),
            Path::new(&args[16]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "extraer"
    {
        contabilidad::ctmovi02::adjuntos_utfrec_extraer(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "eliminar"
    {
        contabilidad::ctmovi02::adjuntos_utfrec_eliminar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "listar"
    {
        contabilidad::ctmovi02::adjuntos_listar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "agregar-pdf"
    {
        contabilidad::ctmovi02::adjuntos_agregar_pdf(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "ctmovi02"
        && args[2] == "adjuntos"
        && args[3] == "eliminar-pdf"
    {
        contabilidad::ctmovi02::adjuntos_eliminar_pdf(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctmovi02" && args[2] == "estado" {
        contabilidad::ctmovi02::filtrar_estado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctmovi02" && args[2] == "detalle" {
        contabilidad::ctmovi02::detalle(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 6 || args.len() == 8) && args[1] == "ctmovi02" {
        let search = (args.len() == 8).then(|| {
            (
                args[6].to_string_lossy().into_owned(),
                args[7].to_string_lossy().into_owned(),
            )
        });
        contabilidad::ctmovi02::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            search
                .as_ref()
                .map(|(subjournal, voucher)| (subjournal.as_str(), voucher.as_str())),
            io::stdout().lock(),
        )
    } else {
        return None;
    };
    Some(result)
}
