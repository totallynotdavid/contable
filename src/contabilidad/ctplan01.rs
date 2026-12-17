use std::ffi::OsString;

const MAINTENANCE_OPERATIONS: &[&str] = &[
    "agregar",
    "configurar",
    "configurar-control",
    "configurar-externa",
    "configurar-estado",
    "eliminar",
    "formatos",
    "modificar",
];

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctplan01") {
        return false;
    }
    let Some(operation) = args.get(2).and_then(|value| value.to_str()) else {
        return false;
    };
    if !MAINTENANCE_OPERATIONS.contains(&operation) {
        return false;
    }

    args[1] = OsString::from("plan-cuentas");
    true
}
