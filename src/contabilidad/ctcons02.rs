use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctcons02")
        || args.get(2).is_none_or(|operation| operation != "reabrir")
    {
        return false;
    }
    args[1] = OsString::from("consolidacion");
    true
}
