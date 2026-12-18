use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctdocu11") {
        return false;
    }

    args[1] = OsString::from("ctbala08");
    true
}
