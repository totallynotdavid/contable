use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if !matches!(args.len(), 15 | 16) || args.get(1).is_none_or(|command| command != "ctdocu08") {
        return false;
    }

    args[1] = OsString::from("documentos");
    args.insert(2, OsString::from("por-vencimiento"));
    true
}
