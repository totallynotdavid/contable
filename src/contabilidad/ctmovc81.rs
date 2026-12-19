use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    let Some(command) = args.get_mut(1) else {
        return false;
    };
    if command != "ctmovc81" {
        return false;
    }

    *command = OsString::from("ctmovi38");
    true
}
