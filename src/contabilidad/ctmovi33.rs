use std::ffi::OsString;

pub const USAGE: &str = "contable ctmovi33 transferir mes STATES JOURNAL YYYY-MM JOURNAL_OUT STATES_OUT | \
     contable ctmovi33 transferir subdiario STATES JOURNAL YYYY SUBJOURNAL \
     VOUCHER_START VOUCHER_END JOURNAL_OUT STATES_OUT";

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctmovi33")
        || args
            .get(2)
            .is_none_or(|operation| operation != "transferir")
    {
        return false;
    }

    args[1] = OsString::from("ctmovi37");
    args[2] = OsString::from("transferir-csv");
    true
}
