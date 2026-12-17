use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    if args.len() != 8
        || args.get(1).is_none_or(|command| command != "ctdetra01")
        || args.get(2).is_none_or(|operation| operation != "migrar")
    {
        return false;
    }

    args[1] = OsString::from("ctdetr01");
    true
}
