use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.len() != 13 || args.get(1).is_none_or(|command| command != "ctdocu05") {
        return false;
    }

    args[1] = OsString::from("estado-cuenta");
    args.insert(2, OsString::from("anexo"));
    true
}
