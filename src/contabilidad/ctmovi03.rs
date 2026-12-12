use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    super::comprobantes::route_legacy_entry(args, "ctmovi03", "convertir-detalle")
}
