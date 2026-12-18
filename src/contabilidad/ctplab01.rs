use std::ffi::OsString;

pub const USAGE: &str = "contable ctplab01 inicializar|importar|listar|ordenar|buscar|consultar|agregar|modificar|eliminar ...";

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctplab01") {
        return false;
    }

    args[1] = OsString::from("plan-cuentas-sunat");
    true
}
