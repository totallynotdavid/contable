use std::ffi::OsString;

pub fn route(args: &mut Vec<OsString>) -> bool {
    if !(8..=15).contains(&args.len()) || args.get(1).is_none_or(|command| command != "ctbala09") {
        return false;
    }

    args.splice(
        1..2,
        [
            OsString::from("balance-comprobacion"),
            OsString::from("monedas"),
        ],
    );
    true
}
