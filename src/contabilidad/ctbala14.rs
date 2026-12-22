use std::ffi::OsString;

pub const USAGE: &str = "contable ctbala14 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [10|20] S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctbala14") {
        return false;
    }

    args[1] = OsString::from("balance-general");
    args.insert(2, OsString::from("analisis"));
    if args.get(11).is_some_and(|arg| arg == "S" || arg == "N") {
        args.insert(11, OsString::from("10"));
    }
    true
}
