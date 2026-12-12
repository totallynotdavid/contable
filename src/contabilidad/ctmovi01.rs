use std::ffi::OsString;

const ENTRY_OPERATIONS: &[&str] = &[
    "agregar",
    "agregar-auto",
    "consultar",
    "eliminar",
    "finalizar",
    "modificar",
    "registrar",
    "registrar-auto",
    "reabrir",
];

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctmovi01") {
        return false;
    }
    let Some(operation) = args.get(2).and_then(|value| value.to_str()) else {
        return false;
    };
    if !ENTRY_OPERATIONS.contains(&operation) {
        return false;
    }
    args[1] = OsString::from("comprobantes");
    true
}
