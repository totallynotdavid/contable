use std::ffi::OsString;

pub const USAGE: &str = "contable ctbala18 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "ctbala18") {
        return false;
    }

    args[1] = OsString::from("balance-comprobacion");
    args.insert(2, OsString::from("ocho"));
    true
}
