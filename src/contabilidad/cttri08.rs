use std::ffi::OsString;

pub const USAGE: &str = "contable cttri08 regimenes listar CTTABL.csv | regimenes guardar ID TASA CTTABL.csv | otros listar CTTABL.csv | otros guardar TCLAVE VALOR CTTABL.csv";

pub fn route(args: &mut Vec<OsString>) -> bool {
    if args.get(1).is_none_or(|command| command != "cttri08") {
        return false;
    }

    args.splice(1..2, [OsString::from("cttri01"), OsString::from("cttri08")]);
    true
}
