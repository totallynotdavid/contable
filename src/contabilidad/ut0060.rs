use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if !args.get(1).is_some_and(|command| command == "ut0060") {
        return false;
    }

    args.splice(
        1..2,
        [OsString::from("usuarios"), OsString::from("companias")],
    );
    true
}
