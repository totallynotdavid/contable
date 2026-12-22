use std::ffi::OsString;

pub const USAGE: &str = "contable ctbala40 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 [S|M] 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctbala40") {
        return false;
    }

    args[1] = OsString::from("balance-general");
    args.insert(2, OsString::from("doce-meses"));
    if args.get(12).is_some_and(|arg| arg == "80" || arg == "132") {
        args.insert(12, OsString::from("S"));
    }
    true
}
