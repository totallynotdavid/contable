use std::ffi::OsString;

pub const USAGE: &str = "contable ctbala34 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [10|20] [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctbala34") {
        return false;
    }

    args[1] = OsString::from("balance-general");
    args.insert(2, OsString::from("analitico"));
    if args.len() == 11 || args.get(11).is_some_and(|arg| arg == "--references") {
        args.insert(11, OsString::from("10"));
    }
    true
}
