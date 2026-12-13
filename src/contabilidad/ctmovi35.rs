use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    route_as(args, "ctmovi35")
}

pub(crate) fn route_as(args: &mut [OsString], command: &str) -> bool {
    if args.get(1).is_none_or(|value| value != command)
        || args.get(2).is_none_or(|operation| operation != "carga-csv")
    {
        return false;
    }
    args[1] = OsString::from("comprobantes");
    true
}
