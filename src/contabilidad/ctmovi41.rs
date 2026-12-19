use std::ffi::OsString;

pub fn route(args: &mut [OsString]) -> bool {
    let Some(command) = args.get_mut(1) else {
        return false;
    };
    if command != "ctmovi41" {
        return false;
    }

    *command = OsString::from("ctmovi07");
    true
}
