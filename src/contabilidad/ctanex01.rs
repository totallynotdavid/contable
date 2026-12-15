use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctanex01") {
        return false;
    }
    args[1] = OsString::from("anexos");
    true
}
