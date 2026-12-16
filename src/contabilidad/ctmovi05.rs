use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if !args.get(1).is_some_and(|command| command == "ctmovi05") {
        return false;
    }
    args.splice(
        1..2,
        [OsString::from("comprobantes"), OsString::from("eliminar")],
    );
    true
}
