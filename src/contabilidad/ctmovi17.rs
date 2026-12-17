use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.len() != 12
        || args.get(1).is_none_or(|command| command != "ctmovi17")
        || args.get(2).is_none_or(|operation| operation != "generar")
    {
        return false;
    }

    args[1] = OsString::from("ctmovi57");
    true
}
