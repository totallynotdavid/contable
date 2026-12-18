use std::ffi::OsString;

pub const USAGE: &str = concat!(
    "contable ctmovi37 transferir-csv mes STATES JOURNAL YYYY-MM JOURNAL_OUT STATES_OUT | ",
    "contable ctmovi37 transferir-csv subdiario STATES JOURNAL YYYY SUBJOURNAL ",
    "VOUCHER_START VOUCHER_END JOURNAL_OUT STATES_OUT"
);

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctmovi37")
        || args
            .get(2)
            .is_none_or(|operation| operation != "transferir-csv")
    {
        return false;
    }

    args[1] = OsString::from("comprobantes");
    true
}
