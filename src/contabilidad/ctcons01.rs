use std::ffi::OsString;

const OPERATIONS: &[&str] = &["ejecutar", "previo", "definitivo"];

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctcons01") {
        return false;
    }
    let Some(operation) = args.get(2).and_then(|value| value.to_str()) else {
        return false;
    };
    if !OPERATIONS.contains(&operation) {
        return false;
    }
    args[1] = OsString::from("consolidacion");
    true
}
