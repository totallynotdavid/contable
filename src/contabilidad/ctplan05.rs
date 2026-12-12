use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctplan05") {
        return false;
    }

    args[1] = OsString::from("plan-cuentas");
    args.insert(2, OsString::from("consultar"));
    true
}
